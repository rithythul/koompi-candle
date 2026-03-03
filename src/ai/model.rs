use anyhow::{Context, Result};
use colored::Colorize;
use std::fs;
use std::path::PathBuf;

use crate::config::settings;
use crate::utils::output;

/// Model metadata
#[derive(Debug)]
pub struct ModelMetadata {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub format: String,
}

/// Get the models directory
fn get_models_dir() -> PathBuf {
    let config = settings::load_config().unwrap_or_default();
    if config.ai.model_dir.is_empty() {
        settings::models_dir()
    } else {
        PathBuf::from(&config.ai.model_dir)
    }
}

/// Download a model from HuggingFace
pub async fn download_model(model_id: &str) -> Result<()> {
    let models_dir = get_models_dir();
    if !models_dir.exists() {
        fs::create_dir_all(&models_dir)
            .with_context(|| format!("Failed to create models directory: {}", models_dir.display()))?;
    }

    output::info(&format!("Downloading model: {}", model_id.cyan()));
    output::kv("Repository", model_id);
    output::kv("Destination", &models_dir.display().to_string());

    let spinner = crate::utils::progress::spinner("Connecting to HuggingFace...");

    // Use hf-hub to download
    let api = hf_hub::api::tokio::Api::new()
        .with_context(|| "Failed to create HuggingFace API client")?;

    let repo = api.model(model_id.to_string());

    spinner.set_message("Fetching model info...");

    // Try to download common model files
    let model_files = vec![
        "config.json",
        "tokenizer.json",
        "tokenizer_config.json",
        "special_tokens_map.json",
    ];

    for file in &model_files {
        spinner.set_message(format!("Downloading {}...", file));
        match repo.get(file).await {
            Ok(path) => {
                tracing::debug!("Downloaded {} -> {}", file, path.display());
            }
            Err(e) => {
                tracing::debug!("Skipping {} ({})", file, e);
            }
        }
    }

    // Try to download model weights
    spinner.set_message("Downloading model weights (this may take a while)...");

    // Look for GGUF files first, then safetensors
    let weight_files = vec![
        "model.safetensors",
        "pytorch_model.bin",
        "model.gguf",
    ];

    let mut downloaded_weights = false;
    for file in &weight_files {
        match repo.get(file).await {
            Ok(path) => {
                spinner.finish_and_clear();
                output::success(&format!("Downloaded weights: {}", path.display()));
                downloaded_weights = true;
                break;
            }
            Err(_) => continue,
        }
    }

    if !downloaded_weights {
        spinner.finish_and_clear();
        output::warning("Could not find standard weight files. The model may use sharded weights.");
        output::info("Try downloading specific files from the model repository.");
    }

    output::success(&format!("Model '{}' download complete", model_id.green()));
    Ok(())
}

/// List downloaded models
pub async fn list_models(verbose: bool) -> Result<()> {
    let models_dir = get_models_dir();

    output::header("Downloaded Models");
    output::kv("Models directory", &models_dir.display().to_string());
    output::separator();

    if !models_dir.exists() {
        output::info("No models directory found. Use 'koompi ai download <model>' to get started.");
        return Ok(());
    }

    let models = scan_models(&models_dir)?;

    if models.is_empty() {
        output::info("No models found. Use 'koompi ai download <model>' to download one.");
        return Ok(());
    }

    for model in &models {
        if verbose {
            println!(
                "  {} {} [{}]",
                "●".green(),
                model.name.cyan().bold(),
                output::format_bytes(model.size_bytes).dimmed()
            );
            println!("    Path: {}", model.path.display().to_string().dimmed());
            println!("    Format: {}", model.format.dimmed());
            println!();
        } else {
            println!(
                "  {} {} ({})",
                "●".green(),
                model.name.cyan(),
                output::format_bytes(model.size_bytes).dimmed()
            );
        }
    }

    output::info(&format!("Total: {} model(s)", models.len()));
    Ok(())
}

/// Scan directory for downloaded models
fn scan_models(dir: &PathBuf) -> Result<Vec<ModelMetadata>> {
    let mut models = Vec::new();

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // Check if it looks like a model directory
                let config_path = path.join("config.json");
                if config_path.exists() {
                    let size = dir_size(&path);
                    models.push(ModelMetadata {
                        name: path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                        path: path.clone(),
                        size_bytes: size,
                        format: detect_format(&path),
                    });
                }
            } else if let Some(ext) = path.extension() {
                if ext == "gguf" {
                    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    models.push(ModelMetadata {
                        name: path.file_stem().unwrap_or_default().to_string_lossy().to_string(),
                        path: path.clone(),
                        size_bytes: size,
                        format: "GGUF".to_string(),
                    });
                }
            }
        }
    }

    Ok(models)
}

/// Detect model format from directory contents
fn detect_format(dir: &PathBuf) -> String {
    if dir.join("model.safetensors").exists() {
        "SafeTensors".to_string()
    } else if dir.join("pytorch_model.bin").exists() {
        "PyTorch".to_string()
    } else if dir.join("model.gguf").exists() {
        "GGUF".to_string()
    } else {
        "Unknown".to_string()
    }
}

/// Calculate total directory size
fn dir_size(path: &PathBuf) -> u64 {
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let meta = entry.metadata();
            if let Ok(m) = meta {
                if m.is_file() {
                    total += m.len();
                } else if m.is_dir() {
                    total += dir_size(&entry.path());
                }
            }
        }
    }
    total
}

/// Show AI system information
pub async fn show_ai_info() -> Result<()> {
    output::header("AI System Information");

    // CPU info
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    let cpus = sys.cpus();
    if let Some(cpu) = cpus.first() {
        output::kv("CPU", cpu.brand());
        output::kv("Cores", &cpus.len().to_string());
    }

    // Memory
    let total_mem = sys.total_memory();
    let free_mem = total_mem - sys.used_memory();
    output::kv("Total RAM", &output::format_bytes(total_mem));
    output::kv("Available RAM", &output::format_bytes(free_mem));

    // SIMD support detection
    output::header("CPU Features");
    #[cfg(target_arch = "x86_64")]
    {
        output::kv_colored("AVX2", if is_x86_feature_detected!("avx2") { "Supported" } else { "Not supported" }, is_x86_feature_detected!("avx2"));
        output::kv_colored("AVX-512", if is_x86_feature_detected!("avx512f") { "Supported" } else { "Not supported" }, is_x86_feature_detected!("avx512f"));
        output::kv_colored("FMA", if is_x86_feature_detected!("fma") { "Supported" } else { "Not supported" }, is_x86_feature_detected!("fma"));
    }
    #[cfg(target_arch = "aarch64")]
    {
        output::kv_colored("NEON", "Supported (aarch64)", true);
    }

    // GPU detection
    output::header("GPU");
    match detect_gpu_for_ai() {
        Some(info) => {
            output::kv("GPU", &info);
            #[cfg(feature = "cuda")]
            output::kv_colored("CUDA", "Enabled", true);
            #[cfg(not(feature = "cuda"))]
            output::kv_colored("CUDA", "Not compiled (use --features cuda)", false);

            #[cfg(feature = "metal")]
            output::kv_colored("Metal", "Enabled", true);
        }
        None => {
            output::kv("GPU", "Not detected");
        }
    }

    // Models directory
    let models_dir = get_models_dir();
    output::header("Storage");
    output::kv("Models directory", &models_dir.display().to_string());
    if models_dir.exists() {
        let models = scan_models(&models_dir)?;
        output::kv("Downloaded models", &models.len().to_string());
    }

    // Capability assessment
    output::header("Inference Capability");
    let avail_gb = free_mem as f64 / (1024.0 * 1024.0 * 1024.0);
    if avail_gb > 32.0 {
        println!("  {} Can run 70B quantized (Q4) models", "●".green());
    }
    if avail_gb > 16.0 {
        println!("  {} Can run 13B quantized models", "●".green());
    }
    if avail_gb > 8.0 {
        println!("  {} Can run 7B quantized models", "●".green());
    }
    if avail_gb > 4.0 {
        println!("  {} Can run 3B quantized models", "●".green());
    }
    if avail_gb <= 4.0 {
        println!("  {} Limited: close other apps for AI inference", "●".red());
    }

    Ok(())
}

/// Detect GPU for AI inference
fn detect_gpu_for_ai() -> Option<String> {
    let output = std::process::Command::new("lspci")
        .output()
        .ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if line.contains("VGA") || line.contains("3D") || line.contains("Display") {
            if let Some(idx) = line.find(": ") {
                return Some(line[idx + 2..].to_string());
            }
        }
    }
    None
}

/// Benchmark a model
pub async fn benchmark_model(model: &str, num_prompts: usize) -> Result<()> {
    use crate::ai::inference::{GenerationConfig, InferenceEngine};

    output::header("Model Benchmark");
    output::kv("Model", model);
    output::kv("Prompts", &num_prompts.to_string());
    output::separator();

    output::info("Loading model for benchmark...");

    let mut engine = InferenceEngine::new(model, 4096, 32, None)
        .with_context(|| format!("Failed to load model: {model}"))?;

    output::kv("Architecture", engine.architecture());
    output::kv("Device", &format!("{:?}", engine.device()));
    output::separator();

    let prompts = vec![
        "What is the capital of France?",
        "Explain quantum computing in simple terms.",
        "Write a haiku about programming.",
        "What are the benefits of Rust?",
        "Describe the color blue to someone who has never seen it.",
    ];

    let config = GenerationConfig {
        max_tokens: 128,
        temperature: 0.7,
        ..Default::default()
    };

    let pb = crate::utils::progress::count_bar(num_prompts as u64, "Running benchmark...");

    let mut total_tokens = 0usize;
    let mut total_tps = 0.0f64;
    let start = std::time::Instant::now();

    for i in 0..num_prompts {
        let prompt = prompts[i % prompts.len()];
        engine.clear_cache();
        match engine.generate(prompt, &config) {
            Ok(gen_output) => {
                total_tokens += gen_output.tokens_generated;
                total_tps += gen_output.tokens_per_second;
            }
            Err(e) => {
                tracing::warn!("Benchmark prompt {} failed: {}", i, e);
            }
        }
        pb.inc(1);
    }

    let duration = start.elapsed();
    pb.finish_and_clear();

    output::header("Results");
    output::kv("Total time", &format!("{:.2}s", duration.as_secs_f64()));
    output::kv("Total tokens generated", &total_tokens.to_string());
    output::kv(
        "Overall tok/s",
        &format!("{:.2}", total_tokens as f64 / duration.as_secs_f64()),
    );
    output::kv(
        "Avg tok/s per prompt",
        &format!("{:.2}", total_tps / num_prompts as f64),
    );
    output::kv(
        "Avg latency",
        &format!("{:.2}ms", duration.as_millis() as f64 / num_prompts as f64),
    );

    Ok(())
}
