//! Model loading and architecture dispatch.
//!
//! Supports loading models from:
//! - GGUF files (quantized inference, most popular for consumer hardware)
//! - SafeTensors directories (full-precision / HuggingFace format)
//! - HuggingFace Hub (auto-download and cache)
//!
//! Architectures supported:
//! - Llama family (Llama 2, Llama 3, CodeLlama, etc.)
//! - Mistral
//! - Phi-3

use anyhow::{bail, Context, Result};
use candle_core::{DType, Device, Tensor};
use candle_core::quantized::gguf_file;
use candle_nn::VarBuilder;
use candle_transformers::models::{
    llama as llama_model,
    mistral as mistral_model,
    quantized_llama,
    quantized_phi3,
};
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

use crate::ai::tokenizer::TokenizerWrapper;

// ─── Model Format Detection ──────────────────────────────────────────────────

/// Detected model format on disk.
#[derive(Debug, Clone)]
pub enum ModelFormat {
    /// GGUF quantized file (single file)
    Gguf(PathBuf),
    /// SafeTensors directory (config.json + *.safetensors)
    SafeTensors {
        dir: PathBuf,
        files: Vec<PathBuf>,
    },
}

/// Detected architecture from config or GGUF metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelArchitecture {
    Llama,
    Mistral,
    Phi3,
}

impl std::fmt::Display for ModelArchitecture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Llama => write!(f, "Llama"),
            Self::Mistral => write!(f, "Mistral"),
            Self::Phi3 => write!(f, "Phi-3"),
        }
    }
}

// ─── Model Backend (unified interface over multiple architectures) ───────────

/// Unified model backend that wraps different candle model implementations.
///
/// Each variant handles its own KV cache management internally.
pub enum ModelBackend {
    /// Full-precision Llama (safetensors)
    Llama {
        model: llama_model::Llama,
        cache: llama_model::Cache,
        config: llama_model::Config,
    },
    /// Full-precision Mistral (safetensors)
    Mistral {
        model: mistral_model::Model,
    },
    /// Quantized Llama/Mistral (GGUF) — handles most GGUF model files
    QuantizedLlama {
        model: quantized_llama::ModelWeights,
    },
    /// Quantized Phi-3 (GGUF)
    QuantizedPhi3 {
        model: quantized_phi3::ModelWeights,
    },
}

impl ModelBackend {
    /// Run model forward pass: `tokens` → logits.
    ///
    /// - `tokens`: Tensor of token IDs, shape `[1, seq_len]` or `[seq_len]`
    /// - `pos`: Starting position in the sequence (for KV cache)
    ///
    /// Returns logits tensor of shape `[1, vocab_size]` or `[seq_len, vocab_size]`.
    pub fn forward(&mut self, tokens: &Tensor, pos: usize) -> Result<Tensor> {
        let logits = match self {
            Self::Llama { model, cache, .. } => {
                model.forward(tokens, pos, cache)?
            }
            Self::Mistral { model } => {
                model.forward(tokens, pos)?
            }
            Self::QuantizedLlama { model } => {
                model.forward(tokens, pos)?
            }
            Self::QuantizedPhi3 { model } => {
                model.forward(tokens, pos)?
            }
        };
        Ok(logits)
    }

    /// Clear internal KV cache (for new conversations / requests).
    pub fn clear_cache(&mut self, device: &Device, dtype: DType) {
        match self {
            Self::Llama { cache, config, .. } => {
                // Recreate cache (cheap — just allocates empty tensors)
                if let Ok(new_cache) = llama_model::Cache::new(true, dtype, config, device) {
                    *cache = new_cache;
                }
            }
            Self::Mistral { model } => {
                model.clear_kv_cache();
            }
            Self::QuantizedLlama { .. } => {
                // QuantizedLlama doesn't expose a cache clear method.
                // Position tracking in forward() handles this — new requests
                // start from pos=0, overwriting previous cache entries.
                debug!("QuantizedLlama cache: relying on position reset");
            }
            Self::QuantizedPhi3 { .. } => {
                debug!("QuantizedPhi3 cache: relying on position reset");
            }
        }
    }

    /// Get the architecture name for display.
    pub fn architecture_name(&self) -> &'static str {
        match self {
            Self::Llama { .. } => "Llama (safetensors)",
            Self::Mistral { .. } => "Mistral (safetensors)",
            Self::QuantizedLlama { .. } => "Quantized Llama (GGUF)",
            Self::QuantizedPhi3 { .. } => "Quantized Phi-3 (GGUF)",
        }
    }
}

// ─── Model Path Resolution ──────────────────────────────────────────────────

/// Resolve a user-supplied model identifier to a concrete model format on disk.
///
/// Checks (in order):
/// 1. Direct file path (e.g., `/path/to/model.gguf`)
/// 2. Direct directory path (e.g., `/path/to/model/`)
/// 3. Name in koompi models directory (e.g., `llama-3.2-3b`)
/// 4. HuggingFace model ID (e.g., `meta-llama/Llama-3.2-3B-Instruct`)
pub fn resolve_model_path(model_id: &str) -> Result<ModelFormat> {
    let path = Path::new(model_id);

    // 1. Direct GGUF file
    if path.exists() && path.extension().map_or(false, |e| e == "gguf") {
        info!("Model resolved: GGUF file at {}", path.display());
        return Ok(ModelFormat::Gguf(path.to_path_buf()));
    }

    // 2. Direct directory with model files
    if path.is_dir() {
        return resolve_model_dir(path);
    }

    // 3. Check koompi models directory
    let models_dir = crate::config::settings::models_dir();
    let local_path = models_dir.join(model_id);
    if local_path.exists() {
        if local_path.is_dir() {
            return resolve_model_dir(&local_path);
        }
        if local_path.extension().map_or(false, |e| e == "gguf") {
            info!("Model resolved: GGUF in models dir");
            return Ok(ModelFormat::Gguf(local_path));
        }
    }

    // Also scan for GGUF files matching the model name
    if models_dir.exists() {
        if let Some(gguf) = find_gguf_by_name(&models_dir, model_id) {
            info!("Model resolved: GGUF file {} in models dir", gguf.display());
            return Ok(ModelFormat::Gguf(gguf));
        }
    }

    // 4. HuggingFace Hub (download or use cache)
    info!("Attempting to resolve '{}' from HuggingFace Hub...", model_id);
    resolve_from_huggingface(model_id)
}

/// Resolve a local directory to a ModelFormat.
fn resolve_model_dir(dir: &Path) -> Result<ModelFormat> {
    // Check for GGUF files first (preferred for consumer hardware)
    if let Some(gguf) = find_first_gguf(dir) {
        info!("Model resolved: GGUF file in directory {}", dir.display());
        return Ok(ModelFormat::Gguf(gguf));
    }

    // Check for safetensors
    if dir.join("config.json").exists() {
        let files = find_safetensors_files(dir)?;
        if !files.is_empty() {
            info!(
                "Model resolved: SafeTensors directory ({} files)",
                files.len()
            );
            return Ok(ModelFormat::SafeTensors {
                dir: dir.to_path_buf(),
                files,
            });
        }
    }

    bail!(
        "Directory '{}' does not contain recognized model files.\n\
         Expected: *.gguf file, or config.json + *.safetensors files.",
        dir.display()
    )
}

/// Find the first GGUF file in a directory.
fn find_first_gguf(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.extension().map_or(false, |e| e == "gguf") {
            Some(path)
        } else {
            None
        }
    })
}

/// Find a GGUF file by partial name match in a directory.
fn find_gguf_by_name(dir: &Path, name: &str) -> Option<PathBuf> {
    let name_lower = name.to_lowercase();
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.extension().map_or(false, |e| e == "gguf") {
            let fname = path.file_stem()?.to_string_lossy().to_lowercase();
            if fname.contains(&name_lower) {
                return Some(path);
            }
        }
        None
    })
}

/// Find all safetensors weight files in a directory.
/// Handles both single-file and sharded models.
fn find_safetensors_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    // Check for index file (sharded model)
    let index_path = dir.join("model.safetensors.index.json");
    if index_path.exists() {
        let index_str = std::fs::read_to_string(&index_path)
            .context("Failed to read safetensors index")?;
        let index: serde_json::Value = serde_json::from_str(&index_str)?;
        if let Some(weight_map) = index.get("weight_map").and_then(|v| v.as_object()) {
            let mut seen = std::collections::HashSet::new();
            for filename in weight_map.values() {
                if let Some(fname) = filename.as_str() {
                    if seen.insert(fname.to_string()) {
                        let fpath = dir.join(fname);
                        if fpath.exists() {
                            files.push(fpath);
                        }
                    }
                }
            }
        }
        if !files.is_empty() {
            files.sort();
            return Ok(files);
        }
    }

    // Single file
    let single = dir.join("model.safetensors");
    if single.exists() {
        return Ok(vec![single]);
    }

    // Glob for any *.safetensors files
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().map_or(false, |e| e == "safetensors") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Resolve a HuggingFace model ID by downloading/caching needed files.
fn resolve_from_huggingface(model_id: &str) -> Result<ModelFormat> {
    let api = hf_hub::api::sync::Api::new()
        .context("Failed to initialize HuggingFace API")?;
    let repo = api.model(model_id.to_string());

    // Try to get config.json first to verify the model exists
    let config_path = repo
        .get("config.json")
        .with_context(|| format!("Model '{}' not found on HuggingFace Hub", model_id))?;

    let model_dir = config_path
        .parent()
        .context("Invalid model path from HuggingFace")?;

    // Try to download tokenizer
    let _ = repo.get("tokenizer.json");
    let _ = repo.get("tokenizer_config.json");

    // Try to find weight files
    // First check for single safetensors
    if let Ok(path) = repo.get("model.safetensors") {
        return Ok(ModelFormat::SafeTensors {
            dir: model_dir.to_path_buf(),
            files: vec![path],
        });
    }

    // Check for safetensors index (sharded)
    if let Ok(_index_path) = repo.get("model.safetensors.index.json") {
        let files = find_safetensors_files(model_dir)?;
        if !files.is_empty() {
            return Ok(ModelFormat::SafeTensors {
                dir: model_dir.to_path_buf(),
                files,
            });
        }
    }

    bail!(
        "Could not find model weights for '{}' on HuggingFace.\n\
         Try downloading a GGUF model instead:\n  \
         koompi download {}\n\n\
         Or specify a direct path to a .gguf file.",
        model_id,
        model_id,
    )
}

// ─── Model Loading ──────────────────────────────────────────────────────────

/// Load a model from the resolved format.
///
/// Returns the model backend and tokenizer.
pub fn load_model(
    format: &ModelFormat,
    device: &Device,
    dtype: DType,
) -> Result<(ModelBackend, TokenizerWrapper)> {
    match format {
        ModelFormat::Gguf(path) => load_gguf_model(path, device),
        ModelFormat::SafeTensors { dir, files } => {
            load_safetensors_model(dir, files, device, dtype)
        }
    }
}

/// Load a GGUF quantized model.
fn load_gguf_model(path: &Path, device: &Device) -> Result<(ModelBackend, TokenizerWrapper)> {
    info!("Loading GGUF model from {}", path.display());

    let mut file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open GGUF file: {}", path.display()))?;

    let content = gguf_file::Content::read(&mut file)
        .map_err(|e| anyhow::anyhow!("Failed to read GGUF content: {}", e))?;

    // Detect architecture from GGUF metadata
    let arch = content
        .metadata
        .get("general.architecture")
        .and_then(|v| v.to_string().ok().map(|s| s.to_lowercase()))
        .unwrap_or_else(|| "llama".to_string());

    let model_name = content
        .metadata
        .get("general.name")
        .and_then(|v| v.to_string().ok().cloned())
        .unwrap_or_else(|| "unknown".to_string());

    info!("GGUF architecture: {}, name: {}", arch, model_name);

    let backend = match arch.as_str() {
        "phi3" | "phi-3" => {
            let model = quantized_phi3::ModelWeights::from_gguf(false, content, &mut file, device)
                .map_err(|e| anyhow::anyhow!("Failed to load Phi-3 GGUF: {}", e))?;
            ModelBackend::QuantizedPhi3 { model }
        }
        // Llama, Mistral, and most other architectures use quantized_llama
        _ => {
            let model = quantized_llama::ModelWeights::from_gguf(content, &mut file, device)
                .map_err(|e| anyhow::anyhow!("Failed to load GGUF model: {}", e))?;
            ModelBackend::QuantizedLlama { model }
        }
    };

    // Load tokenizer: check adjacent directory first, then try HF
    let tokenizer = load_tokenizer_for_gguf(path, &model_name)?;

    Ok((backend, tokenizer))
}

/// Load tokenizer for a GGUF model.
///
/// Strategy:
/// 1. Check for tokenizer.json alongside the GGUF file
/// 2. Try to load from the model's HF repo name (from GGUF metadata)
fn load_tokenizer_for_gguf(gguf_path: &Path, model_name: &str) -> Result<TokenizerWrapper> {
    // 1. Check same directory
    if let Some(dir) = gguf_path.parent() {
        let tokenizer_path = dir.join("tokenizer.json");
        if tokenizer_path.exists() {
            info!("Found tokenizer.json alongside GGUF file");
            return TokenizerWrapper::from_file(&tokenizer_path);
        }
    }

    // 2. Try loading from HF using model name
    if !model_name.is_empty() && model_name != "unknown" {
        info!(
            "Attempting to load tokenizer from HuggingFace for '{}'",
            model_name
        );
        if let Ok(tok) = TokenizerWrapper::from_pretrained(model_name) {
            return Ok(tok);
        }
    }

    // 3. Try common base models
    let base_models = [
        "meta-llama/Llama-2-7b-hf",
        "mistralai/Mistral-7B-v0.1",
    ];
    for base in &base_models {
        if let Ok(tok) = TokenizerWrapper::from_pretrained(base) {
            warn!(
                "Using fallback tokenizer from '{}'. For best results, \
                 place tokenizer.json alongside your GGUF file.",
                base
            );
            return Ok(tok);
        }
    }

    bail!(
        "Could not find tokenizer for GGUF model.\n\
         Please place a tokenizer.json file in the same directory as the GGUF file:\n  \
         {}",
        gguf_path.parent().unwrap_or(Path::new(".")).display()
    )
}

/// Load a SafeTensors model from a directory.
fn load_safetensors_model(
    dir: &Path,
    files: &[PathBuf],
    device: &Device,
    dtype: DType,
) -> Result<(ModelBackend, TokenizerWrapper)> {
    info!("Loading SafeTensors model from {}", dir.display());

    // Read config.json
    let config_path = dir.join("config.json");
    let config_str = std::fs::read_to_string(&config_path)
        .with_context(|| format!("Missing config.json in {}", dir.display()))?;
    let config_json: serde_json::Value = serde_json::from_str(&config_str)
        .context("Failed to parse config.json")?;

    // Detect architecture
    let arch = detect_architecture(&config_json)?;
    info!("Detected architecture: {}", arch);

    // Load weights
    let vb = unsafe {
        VarBuilder::from_mmaped_safetensors(files, dtype, device)
            .context("Failed to memory-map SafeTensors weights")?
    };

    // Load tokenizer
    let tokenizer = TokenizerWrapper::from_model_dir(&dir.to_path_buf())
        .context("Failed to load tokenizer from model directory")?;

    let backend = match arch {
        ModelArchitecture::Llama => {
            let llama_config: llama_model::LlamaConfig = serde_json::from_str(&config_str)
                .context("Failed to parse LlamaConfig from config.json")?;
            let config = llama_config.into_config(false); // no flash attn
            let cache = llama_model::Cache::new(true, dtype, &config, device)
                .map_err(|e| anyhow::anyhow!("Failed to create Llama cache: {}", e))?;
            let model = llama_model::Llama::load(vb, &config)
                .map_err(|e| anyhow::anyhow!("Failed to load Llama weights: {}", e))?;
            ModelBackend::Llama {
                model,
                cache,
                config,
            }
        }
        ModelArchitecture::Mistral => {
            let config: mistral_model::Config = serde_json::from_str(&config_str)
                .context("Failed to parse Mistral config from config.json")?;
            let model = mistral_model::Model::new(&config, vb)
                .map_err(|e| anyhow::anyhow!("Failed to load Mistral weights: {}", e))?;
            ModelBackend::Mistral { model }
        }
        ModelArchitecture::Phi3 => {
            // Phi-3 safetensors can use the Mistral-like architecture
            // For now, map to Mistral backend since they share similar structure
            let config: mistral_model::Config = serde_json::from_str(&config_str)
                .context("Failed to parse Phi-3 config")?;
            let model = mistral_model::Model::new(&config, vb)
                .map_err(|e| anyhow::anyhow!("Failed to load Phi-3 weights: {}", e))?;
            ModelBackend::Mistral { model }
        }
    };

    Ok((backend, tokenizer))
}

/// Detect model architecture from config.json.
fn detect_architecture(config: &serde_json::Value) -> Result<ModelArchitecture> {
    // Check "model_type" field
    if let Some(model_type) = config.get("model_type").and_then(|v| v.as_str()) {
        let mt = model_type.to_lowercase();
        return match mt.as_str() {
            "llama" => Ok(ModelArchitecture::Llama),
            "mistral" => Ok(ModelArchitecture::Mistral),
            "phi3" | "phi-3" => Ok(ModelArchitecture::Phi3),
            other => {
                warn!(
                    "Unknown model_type '{}', defaulting to Llama architecture",
                    other
                );
                Ok(ModelArchitecture::Llama)
            }
        };
    }

    // Check "architectures" field
    if let Some(archs) = config.get("architectures").and_then(|v| v.as_array()) {
        for arch in archs {
            if let Some(name) = arch.as_str() {
                let name_lower = name.to_lowercase();
                if name_lower.contains("llama") {
                    return Ok(ModelArchitecture::Llama);
                }
                if name_lower.contains("mistral") {
                    return Ok(ModelArchitecture::Mistral);
                }
                if name_lower.contains("phi3") || name_lower.contains("phi-3") {
                    return Ok(ModelArchitecture::Phi3);
                }
            }
        }
    }

    warn!("Could not detect architecture from config.json, defaulting to Llama");
    Ok(ModelArchitecture::Llama)
}

// ─── Device and Dtype Selection ──────────────────────────────────────────────

/// Select the best available compute device and appropriate dtype.
pub fn select_device_and_dtype() -> Result<(Device, DType)> {
    crate::ai::gpu::select_device()
}
