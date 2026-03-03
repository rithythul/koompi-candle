use anyhow::{Context, Result};
use colored::Colorize;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tower_http::cors::CorsLayer;
use parking_lot::Mutex;
use tokio::sync::mpsc;

use crate::ai::api::routes;
use crate::ai::batch::{BatchScheduler, InferenceRequest, SchedulerMetrics};
use crate::ai::inference::InferenceEngine;
use crate::utils::output;

/// Shared application state for the server.
///
/// The inference engine is now owned by a [`BatchScheduler`] worker task.
/// Handlers submit requests via `request_tx` and await a oneshot response,
/// which naturally serialises engine access and enables back-pressure.
#[derive(Clone)]
pub struct AppState {
    /// Send-half of the request queue.
    pub request_tx: mpsc::Sender<InferenceRequest>,
    /// Shared scheduler metrics (queue depth, throughput, etc.).
    pub metrics: Arc<Mutex<SchedulerMetrics>>,
    pub model_name: String,
    pub start_time: Instant,
    pub api_key: Option<String>,
    pub max_tokens: usize,
    pub temperature: f64,
}

/// Start the AI inference server
#[allow(clippy::too_many_arguments)]
pub async fn start_server(
    model: &str,
    host: &str,
    port: u16,
    context_length: usize,
    max_tokens: usize,
    temperature: f64,
    batch_size: usize,
    memory: Option<&str>,
    api_key: Option<&str>,
    _gpu: f64,
) -> Result<()> {
    output::banner();
    output::header("koompi AI Inference Server");

    output::kv("Model", model);
    output::kv("Host", host);
    output::kv("Port", &port.to_string());
    output::kv("Context Length", &context_length.to_string());
    output::kv("Max Tokens", &max_tokens.to_string());
    output::kv("Temperature", &temperature.to_string());
    output::kv("Batch Size", &batch_size.to_string());
    output::kv("Queue Capacity", &batch_size.to_string());
    if let Some(mem) = memory {
        output::kv("Memory Limit", mem);
    }
    if api_key.is_some() {
        output::kv("API Key", "configured");
    }

    output::separator();
    output::info("Loading model...");

    // Initialize inference engine
    let engine = InferenceEngine::new(model, context_length, batch_size, memory)
        .with_context(|| format!("Failed to load model: {model}"))?;

    output::success(&format!("Model '{}' loaded successfully", model.cyan()));

    // Start the batch scheduler (moves engine into background worker)
    let (scheduler, _worker_handle) = BatchScheduler::new(engine, batch_size.max(8));

    let state = AppState {
        request_tx: scheduler.sender(),
        metrics: scheduler.metrics_handle(),
        model_name: model.to_string(),
        start_time: Instant::now(),
        api_key: api_key.map(|s| s.to_string()),
        max_tokens,
        temperature,
    };

    // Build router
    let app = routes::build_router(state).layer(CorsLayer::permissive());

    // Bind and serve
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("Invalid address: {host}:{port}"))?;

    output::separator();
    println!(
        "{}",
        format!("Server listening on http://{addr}").green().bold()
    );
    println!();
    println!("  Endpoints:");
    println!("    POST /v1/chat/completions  - Chat completions (OpenAI-compatible)");
    println!("    GET  /v1/models            - List models");
    println!("    GET  /health               - Health check");
    println!("    GET  /metrics              - Scheduler metrics");
    println!();
    output::info("Press Ctrl+C to stop the server");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
