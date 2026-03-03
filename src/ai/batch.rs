//! Continuous batching scheduler for concurrent server requests.
//!
//! Implements a request queue that serialises access to the inference engine
//! while allowing the HTTP layer to accept many concurrent connections.
//! Requests are drained from the queue one-at-a-time (FIFO) and executed
//! against the shared `InferenceEngine`.
//!
//! This is intentionally a *serialised* scheduler (batch-size 1) because:
//! - The underlying candle models use an internal KV cache that is not yet
//!   multi-sequence aware.
//! - A single-threaded decode loop is the safest default for correctness.
//!
//! The architecture is designed so that a true batched/paged-attention
//! backend can be dropped in later without changing the API surface.

use anyhow::{Context, Result};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, info, warn};

use crate::ai::inference::{GenerationConfig, GenerationOutput, InferenceEngine};

// ─── Request / Response types ────────────────────────────────────────────────

/// A single inference request submitted to the scheduler.
pub struct InferenceRequest {
    /// Unique request id (for logging / metrics).
    pub id: String,
    /// The fully-formatted prompt string (chat template already applied).
    pub prompt: String,
    /// Generation parameters.
    pub config: GenerationConfig,
    /// Whether the caller wants per-token streaming.
    pub stream: bool,
    /// Channel to send the result back to the caller.
    pub response_tx: oneshot::Sender<Result<InferenceResponse>>,
}

/// The result returned to the caller.
pub struct InferenceResponse {
    /// Generated text (complete).
    pub text: String,
    /// Individual token strings (populated only when `stream == true`).
    pub tokens: Vec<String>,
    /// Number of prompt tokens.
    pub prompt_tokens: usize,
    /// Number of generated tokens.
    pub completion_tokens: usize,
    /// Generation time.
    pub generation_time: Duration,
    /// Tokens per second.
    pub tokens_per_second: f64,
    /// Finish reason.
    pub finish_reason: String,
}

// ─── Scheduler metrics ──────────────────────────────────────────────────────

/// Runtime statistics exposed via the health endpoint.
#[derive(Debug, Clone, Default)]
pub struct SchedulerMetrics {
    /// Total requests processed since server start.
    pub total_requests: u64,
    /// Total tokens generated.
    pub total_tokens_generated: u64,
    /// Total prompt tokens processed.
    pub total_prompt_tokens: u64,
    /// Number of requests currently waiting in queue.
    pub queue_depth: usize,
    /// Average tokens-per-second across all requests.
    pub avg_tokens_per_second: f64,
    /// Whether the engine is currently generating.
    pub busy: bool,
}

// ─── Batch Scheduler ────────────────────────────────────────────────────────

/// The batch scheduler owns the inference engine and processes requests
/// from a bounded channel in FIFO order.
pub struct BatchScheduler {
    /// Send-half for submitting requests.  Cloned into `AppState`.
    request_tx: mpsc::Sender<InferenceRequest>,
    /// Shared metrics (read by health endpoint, written by worker).
    metrics: Arc<Mutex<SchedulerMetrics>>,
}

impl BatchScheduler {
    /// Create a new scheduler that wraps `engine`.
    ///
    /// * `engine`     – the loaded inference engine (moved into the worker task)
    /// * `queue_size` – max number of pending requests before back-pressure
    ///
    /// Returns `(scheduler_handle, join_handle)`.  The join handle must be
    /// held to keep the background worker alive.
    pub fn new(
        engine: InferenceEngine,
        queue_size: usize,
    ) -> (Self, tokio::task::JoinHandle<()>) {
        let (tx, rx) = mpsc::channel::<InferenceRequest>(queue_size);
        let metrics = Arc::new(Mutex::new(SchedulerMetrics::default()));

        let worker_metrics = Arc::clone(&metrics);
        let handle = tokio::task::spawn_blocking(move || {
            Self::worker_loop(engine, rx, worker_metrics);
        });

        (
            Self {
                request_tx: tx,
                metrics,
            },
            handle,
        )
    }

    /// Submit a request.  Returns a oneshot receiver for the result.
    ///
    /// Errors if the queue is full (back-pressure).
    pub async fn submit(
        &self,
        id: String,
        prompt: String,
        config: GenerationConfig,
        stream: bool,
    ) -> Result<oneshot::Receiver<Result<InferenceResponse>>> {
        let (resp_tx, resp_rx) = oneshot::channel();

        let req = InferenceRequest {
            id,
            prompt,
            config,
            stream,
            response_tx: resp_tx,
        };

        // Update queue depth
        {
            let mut m = self.metrics.lock();
            m.queue_depth = self.request_tx.max_capacity() - self.request_tx.capacity();
        }

        self.request_tx
            .send(req)
            .await
            .map_err(|_| anyhow::anyhow!("Scheduler worker has shut down"))?;

        Ok(resp_rx)
    }

    /// Get a snapshot of the current metrics.
    pub fn metrics(&self) -> SchedulerMetrics {
        self.metrics.lock().clone()
    }

    /// Get a clonable sender for submitting requests.
    pub fn sender(&self) -> mpsc::Sender<InferenceRequest> {
        self.request_tx.clone()
    }

    /// Get a clonable metrics handle.
    pub fn metrics_handle(&self) -> Arc<Mutex<SchedulerMetrics>> {
        Arc::clone(&self.metrics)
    }

    // ── Worker loop (runs on a blocking thread) ──────────────────────────

    fn worker_loop(
        mut engine: InferenceEngine,
        rx: mpsc::Receiver<InferenceRequest>,
        metrics: Arc<Mutex<SchedulerMetrics>>,
    ) {
        // We need a blocking receiver.  `mpsc::Receiver` is async, so we
        // wrap it in a small runtime-free blocking adapter.
        let mut rx = rx;
        let rt = tokio::runtime::Handle::current();

        loop {
            // Block until a request arrives (or channel closes).
            let req = match rt.block_on(rx.recv()) {
                Some(r) => r,
                None => {
                    info!("Scheduler: request channel closed, shutting down worker");
                    return;
                }
            };

            {
                let mut m = metrics.lock();
                m.busy = true;
                m.queue_depth = m.queue_depth.saturating_sub(1);
            }

            debug!("Scheduler: processing request {}", req.id);
            let result = Self::process_request(&mut engine, &req);

            // Update metrics
            if let Ok(ref resp) = result {
                let mut m = metrics.lock();
                m.total_requests += 1;
                m.total_tokens_generated += resp.completion_tokens as u64;
                m.total_prompt_tokens += resp.prompt_tokens as u64;
                // Running average
                if m.total_requests == 1 {
                    m.avg_tokens_per_second = resp.tokens_per_second;
                } else {
                    m.avg_tokens_per_second = m.avg_tokens_per_second * 0.9
                        + resp.tokens_per_second * 0.1;
                }
                m.busy = false;
            } else {
                let mut m = metrics.lock();
                m.total_requests += 1;
                m.busy = false;
            }

            // Send response (ignore error if caller dropped receiver)
            let _ = req.response_tx.send(result);
        }
    }

    fn process_request(
        engine: &mut InferenceEngine,
        req: &InferenceRequest,
    ) -> Result<InferenceResponse> {
        engine.clear_cache();

        if req.stream {
            // Collect individual token strings
            let mut tokens: Vec<String> = Vec::new();
            let mut full_text = String::new();
            let output = engine.generate_with_callback(&req.prompt, &req.config, |tok| {
                tokens.push(tok.to_string());
                full_text.push_str(tok);
            })?;

            Ok(InferenceResponse {
                text: full_text,
                tokens,
                prompt_tokens: output.prompt_tokens,
                completion_tokens: output.tokens_generated,
                generation_time: output.generation_time,
                tokens_per_second: output.tokens_per_second,
                finish_reason: output.finish_reason,
            })
        } else {
            let output = engine.generate(&req.prompt, &req.config)?;
            Ok(InferenceResponse {
                text: output.text.clone(),
                tokens: Vec::new(),
                prompt_tokens: output.prompt_tokens,
                completion_tokens: output.tokens_generated,
                generation_time: output.generation_time,
                tokens_per_second: output.tokens_per_second,
                finish_reason: output.finish_reason,
            })
        }
    }
}
