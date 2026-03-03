//! Model lifecycle manager — download, load, unload, swap, remove.
//!
//! Central controller for model state. Both CLI and (future) GUI use
//! this module to manage models. Only one model is loaded at a time
//! to avoid exhausting system RAM.

use anyhow::{bail, Context, Result};
use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{debug, info};

use crate::ai::hardware::{self, HardwareProfile};
use crate::ai::inference::InferenceEngine;
use crate::ai::registry::{CatalogEntry, ModelRegistry};
use crate::config::settings;
use crate::utils::output;

// ─── Downloaded Model Info ───────────────────────────────────────────────────

/// Metadata about a model on disk.
#[derive(Debug, Clone)]
pub struct DownloadedModel {
    /// Display name derived from filename.
    pub name: String,
    /// Absolute path to the model file or directory.
    pub path: PathBuf,
    /// Size on disk in bytes.
    pub size_bytes: u64,
    /// Format string ("GGUF", "SafeTensors", etc.).
    pub format: String,
}

// ─── Active Model ────────────────────────────────────────────────────────────

/// A loaded model with its inference engine.
pub struct ActiveModel {
    /// The inference engine (holds model weights in memory).
    pub engine: InferenceEngine,
    /// Which path the model was loaded from.
    pub path: PathBuf,
    /// Display name.
    pub name: String,
}

// ─── Model Manager ───────────────────────────────────────────────────────────

/// Manages model lifecycle: discover, download, load, unload, swap, remove.
pub struct ModelManager {
    /// Where models are stored.
    models_dir: PathBuf,
    /// Curated model registry.
    registry: ModelRegistry,
    /// Hardware profile (detected once).
    hardware: HardwareProfile,
    /// Currently loaded model (if any).
    active: Option<ActiveModel>,
}

impl ModelManager {
    /// Create a new model manager.
    ///
    /// Detects hardware and sets up the models directory.
    pub fn new() -> Result<Self> {
        let config = settings::load_config().unwrap_or_default();
        let models_dir = if config.ai.model_dir.is_empty() {
            settings::models_dir()
        } else {
            PathBuf::from(&config.ai.model_dir)
        };

        // Ensure models directory exists
        if !models_dir.exists() {
            fs::create_dir_all(&models_dir)
                .with_context(|| format!("Failed to create models directory: {}", models_dir.display()))?;
        }

        let hardware = hardware::detect();
        debug!(
            "ModelManager initialized: models_dir={}, RAM={:.1} GiB, tier={}",
            models_dir.display(),
            hardware.ram_total_gib(),
            hardware.tier()
        );

        Ok(Self {
            models_dir,
            registry: ModelRegistry::new(),
            hardware,
            active: None,
        })
    }

    // ── Accessors ────────────────────────────────────────────────────────

    /// Get the hardware profile.
    pub fn hardware(&self) -> &HardwareProfile {
        &self.hardware
    }

    /// Get the model registry.
    pub fn registry(&self) -> &ModelRegistry {
        &self.registry
    }

    /// Get models directory.
    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    /// Check if a model is currently loaded.
    pub fn has_active_model(&self) -> bool {
        self.active.is_some()
    }

    /// Get the active model name.
    pub fn active_model_name(&self) -> Option<&str> {
        self.active.as_ref().map(|m| m.name.as_str())
    }

    /// Get a mutable reference to the active engine.
    pub fn engine_mut(&mut self) -> Option<&mut InferenceEngine> {
        self.active.as_mut().map(|m| &mut m.engine)
    }

    /// Get a reference to the active engine.
    pub fn engine(&self) -> Option<&InferenceEngine> {
        self.active.as_ref().map(|m| &m.engine)
    }

    // ── List Downloaded Models ───────────────────────────────────────────

    /// Scan the models directory for downloaded models.
    pub fn list_downloaded(&self) -> Result<Vec<DownloadedModel>> {
        let mut models = Vec::new();

        if !self.models_dir.exists() {
            return Ok(models);
        }

        let entries = fs::read_dir(&self.models_dir)
            .with_context(|| format!("Failed to read models directory: {}", self.models_dir.display()))?;

        for entry in entries.flatten() {
            let path = entry.path();

            if path.is_dir() {
                // Check for SafeTensors model directory
                if path.join("config.json").exists() {
                    let size = dir_size(&path);
                    models.push(DownloadedModel {
                        name: path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                        path,
                        size_bytes: size,
                        format: "SafeTensors".into(),
                    });
                }
            } else if let Some(ext) = path.extension() {
                if ext == "gguf" {
                    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    models.push(DownloadedModel {
                        name: path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                        path,
                        size_bytes: size,
                        format: "GGUF".into(),
                    });
                }
            }
        }

        // Sort by name
        models.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(models)
    }

    /// Check if any models are downloaded.
    pub fn has_models(&self) -> Result<bool> {
        Ok(!self.list_downloaded()?.is_empty())
    }

    /// Find a downloaded model by name (case-insensitive partial match).
    pub fn find_downloaded(&self, query: &str) -> Result<Option<DownloadedModel>> {
        let q = query.to_lowercase();
        let models = self.list_downloaded()?;
        Ok(models.into_iter().find(|m| m.name.to_lowercase().contains(&q)))
    }

    // ── Model Recommendations ────────────────────────────────────────────

    /// Get recommended models for the current hardware.
    pub fn recommend(&self) -> Vec<&CatalogEntry> {
        self.registry.recommend(&self.hardware)
    }

    // ── Download ─────────────────────────────────────────────────────────

    /// Download a model from HuggingFace.
    ///
    /// `model_id` can be:
    /// - A short name matching the curated catalog (e.g., "qwen2.5-7b")
    /// - A full HuggingFace repo ID (e.g., "Qwen/Qwen2.5-7B-Instruct-GGUF")
    pub async fn download(&self, model_id: &str) -> Result<PathBuf> {
        // Check if it matches a catalog entry
        if let Some(entry) = self.registry.find_by_name(model_id) {
            output::info(&format!(
                "Matched catalog entry: {} ({})",
                entry.name.cyan(),
                entry.size_display().dimmed()
            ));
            return self.download_from_repo(&entry.repo_id, &entry.filename).await;
        }

        // Check if it's a full repo ID
        if model_id.contains('/') {
            return self.download_hf_repo(model_id).await;
        }

        bail!(
            "Model '{}' not found.\n\
             \n  Use a model name from the catalog:\n    koompi models\n\
             \n  Or a HuggingFace repo ID:\n    koompi models download Qwen/Qwen2.5-7B-Instruct-GGUF",
            model_id
        );
    }

    /// Download a specific file from a HuggingFace repo.
    async fn download_from_repo(&self, repo_id: &str, filename: &str) -> Result<PathBuf> {
        output::info(&format!("Downloading {} from {}...", filename.cyan(), repo_id));

        let api = hf_hub::api::tokio::Api::new()
            .context("Failed to create HuggingFace API client")?;

        let repo = api.model(repo_id.to_string());

        let spinner = crate::utils::progress::spinner(&format!("Downloading {}...", filename));

        let path = repo.get(filename).await
            .with_context(|| format!("Failed to download {} from {}", filename, repo_id))?;

        spinner.finish_and_clear();

        // If the file is in HF cache, symlink/copy to our models dir
        let dest = self.models_dir.join(filename);
        if path != dest && !dest.exists() {
            // Try symlink first, fall back to copy
            #[cfg(unix)]
            {
                if std::os::unix::fs::symlink(&path, &dest).is_err() {
                    fs::copy(&path, &dest)
                        .with_context(|| format!("Failed to copy model to {}", dest.display()))?;
                }
            }
            #[cfg(not(unix))]
            {
                fs::copy(&path, &dest)
                    .with_context(|| format!("Failed to copy model to {}", dest.display()))?;
            }
        }

        let size = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        output::success(&format!(
            "Downloaded {} ({})",
            filename.green(),
            output::format_bytes(size).dimmed()
        ));

        Ok(dest)
    }

    /// Download model files from a HuggingFace repo (generic).
    async fn download_hf_repo(&self, repo_id: &str) -> Result<PathBuf> {
        output::info(&format!("Downloading from {}...", repo_id.cyan()));

        let api = hf_hub::api::tokio::Api::new()
            .context("Failed to create HuggingFace API client")?;

        let repo = api.model(repo_id.to_string());

        let spinner = crate::utils::progress::spinner("Fetching model files...");

        // Try common model file names
        let gguf_names = [
            "model.gguf",
            // Try to find any GGUF by downloading the config first
        ];

        for name in &gguf_names {
            if let Ok(path) = repo.get(name).await {
                spinner.finish_and_clear();
                let dest = self.models_dir.join(name);
                if path != dest && !dest.exists() {
                    #[cfg(unix)]
                    { let _ = std::os::unix::fs::symlink(&path, &dest); }
                }
                output::success(&format!("Downloaded {}", name.green()));
                return Ok(if dest.exists() { dest } else { path });
            }
        }

        // Try tokenizer + config + safetensors
        let meta_files = ["config.json", "tokenizer.json", "tokenizer_config.json"];
        let model_dir = self.models_dir.join(
            repo_id.split('/').last().unwrap_or(repo_id),
        );
        fs::create_dir_all(&model_dir)?;

        for file in &meta_files {
            spinner.set_message(format!("Downloading {}...", file));
            if let Ok(path) = repo.get(file).await {
                let dest = model_dir.join(file);
                if path != dest && !dest.exists() {
                    let _ = fs::copy(&path, &dest);
                }
            }
        }

        // Try safetensors
        spinner.set_message("Downloading model weights...");
        let weight_files = ["model.safetensors", "pytorch_model.bin"];
        for file in &weight_files {
            if let Ok(path) = repo.get(file).await {
                let dest = model_dir.join(file);
                if path != dest && !dest.exists() {
                    let _ = fs::copy(&path, &dest);
                }
                spinner.finish_and_clear();
                output::success(&format!("Downloaded {}", repo_id.green()));
                return Ok(model_dir);
            }
        }

        spinner.finish_and_clear();
        output::warning("Could not find standard model files. Check the repo for specific filenames.");
        Ok(model_dir)
    }

    // ── Load / Unload / Swap ─────────────────────────────────────────────

    /// Load a model into memory.
    ///
    /// `model_id` can be a path, a name of a downloaded model, or a catalog name.
    pub fn load(&mut self, model_id: &str, context_length: usize) -> Result<()> {
        // Unload current model if any
        if self.active.is_some() {
            self.unload();
        }

        // Resolve model path
        let (path, name) = self.resolve_model_path(model_id)?;

        info!("Loading model: {} from {}", name, path.display());
        output::info(&format!("Loading model: {}...", name.cyan()));

        let engine = InferenceEngine::new(
            &path.to_string_lossy(),
            context_length,
            1,
            None,
        )
        .with_context(|| format!("Failed to load model '{}'", name))?;

        output::success(&format!(
            "Model '{}' loaded ({})",
            name.green(),
            engine.architecture().dimmed()
        ));

        // Save as last-used model
        self.save_last_model(&path);

        self.active = Some(ActiveModel {
            engine,
            path,
            name,
        });

        Ok(())
    }

    /// Unload the current model (free RAM).
    pub fn unload(&mut self) {
        if let Some(model) = self.active.take() {
            info!("Unloading model: {}", model.name);
            output::info(&format!("Unloaded model: {}", model.name));
            // Model is dropped here, freeing memory
        }
    }

    /// Swap to a different model (unload current + load new).
    pub fn swap(&mut self, model_id: &str, context_length: usize) -> Result<()> {
        let current_name = self.active_model_name().map(|s| s.to_string());
        self.unload();

        match self.load(model_id, context_length) {
            Ok(()) => Ok(()),
            Err(e) => {
                output::error(&format!("Failed to load '{}': {}", model_id, e));
                // Try to reload the previous model
                if let Some(prev) = current_name {
                    output::info(&format!("Reloading previous model: {}", prev));
                    let _ = self.load(&prev, context_length);
                }
                Err(e)
            }
        }
    }

    // ── Remove ───────────────────────────────────────────────────────────

    /// Remove a downloaded model from disk.
    pub fn remove(&mut self, model_id: &str) -> Result<()> {
        let model = self.find_downloaded(model_id)?
            .with_context(|| format!("Model '{}' not found in downloaded models", model_id))?;

        // Check if it's the active model
        if let Some(active) = &self.active {
            if active.path == model.path {
                self.unload();
            }
        }

        if model.path.is_dir() {
            fs::remove_dir_all(&model.path)
                .with_context(|| format!("Failed to remove directory: {}", model.path.display()))?;
        } else {
            fs::remove_file(&model.path)
                .with_context(|| format!("Failed to remove file: {}", model.path.display()))?;
        }

        output::success(&format!(
            "Removed model '{}' (freed {})",
            model.name.green(),
            output::format_bytes(model.size_bytes)
        ));

        Ok(())
    }

    // ── Auto-load ────────────────────────────────────────────────────────

    /// Try to auto-load the last-used model.
    pub fn auto_load(&mut self, context_length: usize) -> Result<()> {
        if let Some(path) = self.last_model_path() {
            if path.exists() {
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                info!("Auto-loading last-used model: {}", name);
                return self.load(&path.to_string_lossy(), context_length);
            }
        }

        // Fall back to first available model
        let models = self.list_downloaded()?;
        if let Some(first) = models.first() {
            return self.load(&first.path.to_string_lossy(), context_length);
        }

        bail!("No models available. Download one with: koompi models download <model>")
    }

    // ── Internal Helpers ─────────────────────────────────────────────────

    /// Resolve a model identifier to a filesystem path and display name.
    fn resolve_model_path(&self, model_id: &str) -> Result<(PathBuf, String)> {
        let p = PathBuf::from(model_id);

        // Direct path
        if p.exists() {
            let name = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            return Ok((p, name));
        }

        // Check models directory
        let in_dir = self.models_dir.join(model_id);
        if in_dir.exists() {
            return Ok((in_dir.clone(), model_id.to_string()));
        }

        // Search downloaded models by name
        if let Some(model) = self.find_downloaded(model_id)? {
            return Ok((model.path, model.name));
        }

        // Check if it matches a GGUF file by adding extension
        let with_ext = self.models_dir.join(format!("{}.gguf", model_id));
        if with_ext.exists() {
            return Ok((with_ext, model_id.to_string()));
        }

        bail!(
            "Model '{}' not found.\n\
             \n  Check downloaded models:\n    koompi models\n\
             \n  Or provide a full path:\n    koompi models run /path/to/model.gguf",
            model_id
        )
    }

    /// Path to the file storing the last-used model.
    fn last_model_file(&self) -> PathBuf {
        settings::config_dir().join("last_model")
    }

    /// Save the path of the last-used model.
    fn save_last_model(&self, path: &Path) {
        let file = self.last_model_file();
        let _ = fs::create_dir_all(file.parent().unwrap_or(Path::new(".")));
        let _ = fs::write(&file, path.to_string_lossy().as_bytes());
    }

    /// Read the path of the last-used model.
    fn last_model_path(&self) -> Option<PathBuf> {
        let file = self.last_model_file();
        fs::read_to_string(&file).ok().map(|s| PathBuf::from(s.trim()))
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Calculate total size of a directory recursively.
fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total += meta.len();
                } else if meta.is_dir() {
                    total += dir_size(&entry.path());
                }
            }
        }
    }
    total
}
