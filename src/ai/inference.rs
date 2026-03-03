//! Core inference engine for autoregressive text generation.
//!
//! This module ties together model loading, tokenization, and sampling
//! into a high-level API for generating text from prompts.

use anyhow::{bail, Context, Result};
use candle_core::{DType, Device, IndexOp, Tensor};
use std::time::{Duration, Instant};
use tracing::{debug, info};

use crate::ai::model_loader::{self, ModelBackend};
use crate::ai::sampler::LogitsProcessor;
use crate::ai::tokenizer::TokenizerWrapper;

// ─── Generation Configuration ────────────────────────────────────────────────

/// Configuration for text generation.
#[derive(Debug, Clone)]
pub struct GenerationConfig {
    /// Maximum number of tokens to generate.
    pub max_tokens: usize,
    /// Temperature for sampling (0 = greedy, >0 = stochastic).
    pub temperature: f64,
    /// Top-P (nucleus) sampling threshold.
    pub top_p: Option<f64>,
    /// Top-K sampling: only consider the K most likely tokens.
    pub top_k: Option<usize>,
    /// Repetition penalty (1.0 = none, >1.0 = penalize repeated tokens).
    pub repeat_penalty: f32,
    /// Number of recent tokens to consider for repetition penalty.
    pub repeat_last_n: usize,
    /// Random seed for reproducible generation.
    pub seed: u64,
    /// Stop sequences: generation stops when any of these are produced.
    pub stop_sequences: Vec<String>,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            max_tokens: 2048,
            temperature: 0.7,
            top_p: Some(0.9),
            top_k: Some(40),
            repeat_penalty: 1.1,
            repeat_last_n: 64,
            seed: 42,
            stop_sequences: Vec::new(),
        }
    }
}

impl GenerationConfig {
    /// Create a fast greedy config (temperature=0, no sampling tricks).
    pub fn greedy(max_tokens: usize) -> Self {
        Self {
            max_tokens,
            temperature: 0.0,
            top_p: None,
            top_k: None,
            repeat_penalty: 1.0,
            repeat_last_n: 0,
            seed: 0,
            stop_sequences: Vec::new(),
        }
    }

    /// Build a config from typical API parameters.
    pub fn from_api(
        max_tokens: usize,
        temperature: f64,
        top_p: Option<f64>,
        stop: Option<Vec<String>>,
    ) -> Self {
        Self {
            max_tokens,
            temperature,
            top_p,
            stop_sequences: stop.unwrap_or_default(),
            ..Default::default()
        }
    }
}

// ─── Generation Output ──────────────────────────────────────────────────────

/// Output from a generation call.
#[derive(Debug, Clone)]
pub struct GenerationOutput {
    /// Generated text.
    pub text: String,
    /// Number of tokens generated.
    pub tokens_generated: usize,
    /// Number of tokens in the prompt.
    pub prompt_tokens: usize,
    /// Time spent generating.
    pub generation_time: Duration,
    /// Tokens per second.
    pub tokens_per_second: f64,
    /// Finish reason: "stop" (EOS/stop sequence), "length" (max_tokens), or "error".
    pub finish_reason: String,
}

// ─── Inference Engine ────────────────────────────────────────────────────────

/// The core inference engine.
///
/// Manages the model backend, tokenizer, and sampling to provide
/// a simple interface for text generation.
pub struct InferenceEngine {
    backend: ModelBackend,
    tokenizer: TokenizerWrapper,
    device: Device,
    dtype: DType,
    model_name: String,
    context_length: usize,
    eos_token_ids: Vec<u32>,
}

impl InferenceEngine {
    /// Create a new inference engine by loading a model.
    ///
    /// # Arguments
    /// - `model_id`: Model identifier (path, HF ID, or name in models dir)
    /// - `context_length`: Maximum context window size
    /// - `_batch_size`: Batch size (reserved for future batched inference)
    /// - `_memory_limit`: Memory limit string (e.g., "8GB", reserved)
    pub fn new(
        model_id: &str,
        context_length: usize,
        _batch_size: usize,
        _memory_limit: Option<&str>,
    ) -> Result<Self> {
        info!("Initializing inference engine for model: {}", model_id);

        // Select device
        let (device, dtype) = model_loader::select_device_and_dtype()?;
        info!("Device: {:?}, DType: {:?}", device, dtype);

        // Resolve model path
        let format = model_loader::resolve_model_path(model_id)
            .with_context(|| format!("Could not find model '{}'", model_id))?;

        info!("Loading model weights...");
        let load_start = Instant::now();

        // Load model + tokenizer
        let (backend, tokenizer) = model_loader::load_model(&format, &device, dtype)
            .with_context(|| format!("Failed to load model '{}'", model_id))?;

        let load_time = load_start.elapsed();
        info!(
            "Model loaded in {:.2}s — backend: {}",
            load_time.as_secs_f64(),
            backend.architecture_name()
        );

        // Determine EOS token IDs
        let eos_token_ids = tokenizer.eos_token_ids();
        debug!("EOS token IDs: {:?}", eos_token_ids);

        Ok(Self {
            backend,
            tokenizer,
            device,
            dtype,
            model_name: model_id.to_string(),
            context_length,
            eos_token_ids,
        })
    }

    /// Generate text from a prompt (non-streaming).
    ///
    /// Returns the complete generated text and metadata.
    pub fn generate(&mut self, prompt: &str, config: &GenerationConfig) -> Result<GenerationOutput> {
        let mut output_text = String::new();
        let result = self.generate_with_callback(prompt, config, |token_str| {
            output_text.push_str(token_str);
        })?;
        Ok(GenerationOutput {
            text: output_text,
            ..result
        })
    }

    /// Generate text with a per-token callback (for streaming).
    ///
    /// Calls `callback` with each decoded token string as it's generated.
    /// Returns metadata about the generation.
    pub fn generate_with_callback<F: FnMut(&str)>(
        &mut self,
        prompt: &str,
        config: &GenerationConfig,
        mut callback: F,
    ) -> Result<GenerationOutput> {
        let gen_start = Instant::now();

        // 1. Tokenize the prompt
        let prompt_tokens = self.tokenizer.encode(prompt)?;
        let prompt_len = prompt_tokens.len();

        if prompt_len == 0 {
            bail!("Prompt tokenized to 0 tokens");
        }
        if prompt_len >= self.context_length {
            bail!(
                "Prompt ({} tokens) exceeds context length ({})",
                prompt_len,
                self.context_length
            );
        }

        debug!(
            "Prompt: {} tokens, generating up to {} tokens",
            prompt_len, config.max_tokens
        );

        // 2. Clear KV cache for fresh generation
        self.backend.clear_cache(&self.device, self.dtype);

        // 3. Initialize sampler
        let mut sampler = LogitsProcessor::new(
            config.seed,
            config.temperature,
            config.top_p,
            config.top_k,
        )
        .with_repeat_penalty(config.repeat_penalty, config.repeat_last_n);

        // 4. Prefill: process the entire prompt at once
        let prompt_tensor = Tensor::new(prompt_tokens.as_slice(), &self.device)?
            .unsqueeze(0)?; // [1, seq_len]

        let logits = self
            .backend
            .forward(&prompt_tensor, 0)
            .context("Forward pass failed during prefill")?;

        // Get logits for the last prompt token
        let last_logits = extract_last_logits(&logits)?;

        // Sample first generated token
        let mut all_tokens = prompt_tokens.clone();
        let first_token = sampler.sample(&last_logits, &all_tokens)?;
        all_tokens.push(first_token);

        let mut generated_tokens = vec![first_token];
        let mut finish_reason = "length".to_string();

        // Decode and emit first token
        let first_text = self.tokenizer.decode(&[first_token])?;
        callback(&first_text);

        // Check first token EOS
        if self.is_eos(first_token) {
            finish_reason = "stop".to_string();
        } else {
            // 5. Autoregressive decode loop
            let max_new = config
                .max_tokens
                .min(self.context_length - prompt_len)
                .saturating_sub(1); // Already generated one

            for i in 0..max_new {
                let pos = prompt_len + i + 1;
                let input = Tensor::new(&[*all_tokens.last().unwrap()], &self.device)?
                    .unsqueeze(0)?;

                let logits = self
                    .backend
                    .forward(&input, pos)
                    .context("Forward pass failed during generation")?;

                let last_logits = extract_last_logits(&logits)?;
                let next_token = sampler.sample(&last_logits, &all_tokens)?;

                all_tokens.push(next_token);
                generated_tokens.push(next_token);

                // Decode this token
                let token_text = self.tokenizer.decode(&[next_token])?;
                callback(&token_text);

                // Check EOS
                if self.is_eos(next_token) {
                    finish_reason = "stop".to_string();
                    break;
                }

                // Check stop sequences
                if !config.stop_sequences.is_empty() {
                    let generated_so_far = self.tokenizer.decode(&generated_tokens)?;
                    if config
                        .stop_sequences
                        .iter()
                        .any(|s| generated_so_far.contains(s))
                    {
                        finish_reason = "stop".to_string();
                        break;
                    }
                }
            }
        }

        let gen_time = gen_start.elapsed();
        let tps = if gen_time.as_secs_f64() > 0.0 {
            generated_tokens.len() as f64 / gen_time.as_secs_f64()
        } else {
            0.0
        };

        let full_text = self.tokenizer.decode(&generated_tokens)?;

        // Trim any stop sequence from the output
        let trimmed_text = trim_stop_sequences(&full_text, &config.stop_sequences);

        info!(
            "Generated {} tokens in {:.2}s ({:.1} tok/s)",
            generated_tokens.len(),
            gen_time.as_secs_f64(),
            tps
        );

        Ok(GenerationOutput {
            text: trimmed_text,
            tokens_generated: generated_tokens.len(),
            prompt_tokens: prompt_len,
            generation_time: gen_time,
            tokens_per_second: tps,
            finish_reason,
        })
    }

    /// Generate as a stream of token strings.
    ///
    /// Returns a Vec of individual token strings for server streaming.
    /// For true real-time streaming, use `generate_with_callback`.
    pub fn generate_stream(
        &mut self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
    ) -> Result<Vec<String>> {
        let config = GenerationConfig {
            max_tokens,
            temperature,
            ..Default::default()
        };

        let mut tokens = Vec::new();
        self.generate_with_callback(prompt, &config, |tok| {
            tokens.push(tok.to_string());
        })?;
        Ok(tokens)
    }

    /// Simple generate for backward compatibility with handlers.
    pub fn generate_simple(
        &mut self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_p: Option<f64>,
    ) -> Result<String> {
        let config = GenerationConfig {
            max_tokens,
            temperature,
            top_p,
            ..Default::default()
        };
        let output = self.generate(prompt, &config)?;
        Ok(output.text)
    }

    /// Check if a token is an end-of-sequence token.
    fn is_eos(&self, token_id: u32) -> bool {
        self.eos_token_ids.contains(&token_id)
    }

    /// Get the model name.
    pub fn model_name(&self) -> &str {
        &self.model_name
    }

    /// Get the device being used.
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Get the context length.
    pub fn context_length(&self) -> usize {
        self.context_length
    }

    /// Get the architecture name.
    pub fn architecture(&self) -> &'static str {
        self.backend.architecture_name()
    }

    /// Get the tokenizer reference.
    pub fn tokenizer(&self) -> &TokenizerWrapper {
        &self.tokenizer
    }

    /// Clear the KV cache (for starting a new conversation).
    pub fn clear_cache(&mut self) {
        self.backend.clear_cache(&self.device, self.dtype);
    }

    /// Encode text to token IDs.
    pub fn encode(&self, text: &str) -> Result<Vec<u32>> {
        self.tokenizer.encode(text)
    }

    /// Decode token IDs to text.
    pub fn decode(&self, ids: &[u32]) -> Result<String> {
        self.tokenizer.decode(ids)
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Extract logits for the last token from model output.
///
/// Handles various output shapes:
/// - `[vocab_size]` → return as-is
/// - `[1, vocab_size]` or `[seq_len, vocab_size]` → take last row
/// - `[batch, seq_len, vocab_size]` → take last seq position
fn extract_last_logits(logits: &Tensor) -> Result<Tensor> {
    let result = match logits.dims().len() {
        1 => logits.clone(),
        2 => {
            let seq_len = logits.dim(0)?;
            if seq_len == 1 {
                logits.squeeze(0)?
            } else {
                logits.i((seq_len - 1, ..))?
            }
        }
        3 => {
            let seq_len = logits.dim(1)?;
            logits.i((0, seq_len - 1, ..))?
        }
        n => bail!("Unexpected logits shape with {} dimensions", n),
    };
    Ok(result)
}

/// Trim stop sequences from generated text.
fn trim_stop_sequences(text: &str, stop_sequences: &[String]) -> String {
    let mut result = text.to_string();
    for stop in stop_sequences {
        if let Some(pos) = result.find(stop) {
            result.truncate(pos);
        }
    }
    result
}
