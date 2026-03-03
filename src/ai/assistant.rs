//! Built-in AI assistant that knows Arch Linux.
//!
//! Provides natural language help for Arch Linux users by combining
//! a local LLM with optional live system context (disk, memory, packages).

use anyhow::{Context, Result};
use colored::Colorize;
use std::io::{self, BufRead, Write};

use crate::ai::inference::{GenerationConfig, InferenceEngine};
use crate::ai::tokenizer::{self, ChatTemplate};
use crate::utils::output;

/// The system prompt that makes the assistant an Arch Linux expert.
const ARCH_SYSTEM_PROMPT: &str = r#"You are koompi, a knowledgeable AI assistant built into an Arch Linux system tool. You are an expert in:

- Arch Linux administration and troubleshooting
- pacman package management (installation, removal, updates, keyring fixes)
- AUR helpers (paru, yay) and building packages from source
- systemd services, timers, and journal
- Linux kernel, boot process, mkinitcpio, GRUB
- Filesystem management (ext4, btrfs, mount, fstab)
- Networking (NetworkManager, systemd-networkd, firewall)
- GPU drivers (NVIDIA, AMD, Intel) and Xorg/Wayland configuration
- Performance tuning and optimization for Arch Linux
- Security best practices

Guidelines:
- Give concise, actionable answers with exact commands
- Always use pacman/paru syntax appropriate for Arch Linux
- Warn about dangerous operations (rm -rf, dd, pacman -Rdd)
- When showing commands, prefer the koompi equivalent when available
- If unsure, say so rather than guessing
- Format commands in code blocks for clarity"#;

/// Ask the AI assistant a single question.
pub async fn ask(
    question: &str,
    model_name: Option<&str>,
    max_tokens: usize,
    with_context: bool,
) -> Result<()> {
    if question.trim().is_empty() {
        anyhow::bail!("Please provide a question. Example: koompi ask \"how to update my system\"");
    }

    // Resolve model
    let model_id = resolve_model(model_name)?;

    output::info(&format!(
        "Loading model: {}",
        model_id.cyan()
    ));

    // Build messages
    let mut system = ARCH_SYSTEM_PROMPT.to_string();
    if with_context {
        let ctx = gather_system_context().await;
        system.push_str("\n\n## Current System Context\n");
        system.push_str(&ctx);
    }

    let messages = vec![
        tokenizer::ChatMessage {
            role: "system".to_string(),
            content: system,
        },
        tokenizer::ChatMessage {
            role: "user".to_string(),
            content: question.to_string(),
        },
    ];

    // Load engine
    let mut engine = InferenceEngine::new(&model_id, 4096, 1, None)
        .with_context(|| format!("Failed to load model '{}'. Download one with: koompi download <model>", model_id))?;

    // Detect chat template and format prompt
    let template = ChatTemplate::detect(engine.tokenizer());
    let prompt = tokenizer::apply_chat_template(&messages, template);

    let config = GenerationConfig {
        max_tokens,
        temperature: 0.7,
        top_p: Some(0.9),
        ..Default::default()
    };

    // Generate with streaming output
    println!();
    println!("{}", "─".repeat(60).dimmed());

    let output_result = engine.generate_with_callback(&prompt, &config, |token| {
        print!("{}", token);
        let _ = io::stdout().flush();
    });

    println!();
    println!("{}", "─".repeat(60).dimmed());

    match output_result {
        Ok(gen_output) => {
            println!(
                "\n{}",
                format!(
                    "({} tokens, {:.1} tok/s)",
                    gen_output.tokens_generated,
                    gen_output.tokens_per_second
                ).dimmed()
            );
        }
        Err(e) => {
            output::error(&format!("Generation failed: {}", e));
        }
    }

    Ok(())
}

/// Start an interactive chat session.
pub async fn chat(
    model_name: Option<&str>,
    system_prompt: Option<&str>,
) -> Result<()> {
    let model_id = resolve_model(model_name)?;

    output::banner();
    println!(
        "  {} {}",
        "koompi AI Assistant".cyan().bold(),
        "- Arch Linux Expert".dimmed(),
    );
    println!("  Loading model: {}...", model_id.green());

    let mut engine = InferenceEngine::new(&model_id, 4096, 1, None)
        .with_context(|| format!("Failed to load model '{}'. Download one with: koompi download <model>", model_id))?;

    let template = ChatTemplate::detect(engine.tokenizer());

    println!(
        "  {} ({})",
        "Model loaded!".green().bold(),
        engine.architecture().dimmed()
    );
    println!("  Type your questions. Use {} to exit.\n", "quit".yellow());
    output::separator();

    let system = system_prompt.unwrap_or(ARCH_SYSTEM_PROMPT);

    let stdin = io::stdin();
    let mut history: Vec<tokenizer::ChatMessage> = vec![
        tokenizer::ChatMessage {
            role: "system".to_string(),
            content: system.to_string(),
        }
    ];

    loop {
        // Prompt
        print!("{} ", "you>".green().bold());
        io::stdout().flush()?;

        let mut input = String::new();
        stdin.lock().read_line(&mut input)?;
        let input = input.trim();

        if input.is_empty() {
            continue;
        }

        // Exit commands
        if matches!(input.to_lowercase().as_str(), "quit" | "exit" | "q" | ":q") {
            output::info("Goodbye!");
            break;
        }

        // Special commands within chat
        if input == "/clear" {
            history.truncate(1); // Keep system prompt
            engine.clear_cache();
            output::info("Chat history cleared.");
            continue;
        }
        if input == "/context" {
            let ctx = gather_system_context().await;
            println!("{}", ctx.dimmed());
            continue;
        }
        if input == "/help" {
            print_chat_help();
            continue;
        }

        // Add user message to history
        history.push(tokenizer::ChatMessage {
            role: "user".to_string(),
            content: input.to_string(),
        });

        // Format prompt with full history
        let prompt = tokenizer::apply_chat_template(&history, template);

        let config = GenerationConfig {
            max_tokens: 1024,
            temperature: 0.7,
            top_p: Some(0.9),
            ..Default::default()
        };

        // Generate response with streaming
        print!("{} ", "koompi>".cyan().bold());
        io::stdout().flush()?;

        let mut response_text = String::new();
        match engine.generate_with_callback(&prompt, &config, |token| {
            print!("{}", token);
            response_text.push_str(token);
            let _ = io::stdout().flush();
        }) {
            Ok(gen_output) => {
                println!();
                println!(
                    "{}",
                    format!(
                        "  ({} tokens, {:.1} tok/s)",
                        gen_output.tokens_generated,
                        gen_output.tokens_per_second
                    ).dimmed()
                );
                println!();

                // Add assistant response to history
                history.push(tokenizer::ChatMessage {
                    role: "assistant".to_string(),
                    content: response_text,
                });

                // Keep history manageable (system + last 20 messages)
                if history.len() > 21 {
                    let system_msg = history[0].clone();
                    history.drain(1..3); // Remove oldest user+assistant pair
                    history[0] = system_msg;
                }
            }
            Err(e) => {
                println!();
                output::error(&format!("Generation failed: {}", e));
            }
        }
    }

    Ok(())
}

/// Resolve the model to use — pick best available or use user's choice.
fn resolve_model(model_name: Option<&str>) -> Result<String> {
    if let Some(name) = model_name {
        return Ok(name.to_string());
    }

    // Check for downloaded models
    let models_dir = crate::config::settings::models_dir();
    if models_dir.exists() {
        // Find any GGUF file (preferred for assistant use)
        if let Ok(entries) = std::fs::read_dir(&models_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(ext) = path.extension() {
                    if ext == "gguf" {
                        return Ok(path.to_string_lossy().to_string());
                    }
                }
                if path.is_dir() && path.join("config.json").exists() {
                    return Ok(path.to_string_lossy().to_string());
                }
            }
        }
    }

    anyhow::bail!(
        "No model found. Download one first:\n  \
         koompi download <model-id>\n\n\
         Example GGUF models (efficient for CPU):\n  \
         koompi download TheBloke/Llama-2-7B-Chat-GGUF\n  \
         koompi download TheBloke/Mistral-7B-Instruct-v0.2-GGUF\n\n\
         Or specify a model path:\n  \
         koompi ask --model /path/to/model.gguf \"your question\""
    )
}

/// Gather live system context for context-aware answers.
async fn gather_system_context() -> String {
    let mut ctx = String::new();

    // Memory info
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();
    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    ctx.push_str(&format!(
        "Memory: {} used / {} total\n",
        crate::utils::output::format_bytes(used_mem),
        crate::utils::output::format_bytes(total_mem),
    ));

    // Disk usage of /
    if let Ok(out) = std::process::Command::new("df")
        .args(["-h", "/"])
        .output()
    {
        if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().nth(1) {
            ctx.push_str(&format!("Root disk: {}\n", line.trim()));
        }
    }

    // Kernel version
    if let Some(kernel) = sysinfo::System::kernel_version() {
        ctx.push_str(&format!("Kernel: {}\n", kernel));
    }

    // Package count
    if let Ok(out) = std::process::Command::new("pacman")
        .args(["-Q"])
        .output()
    {
        let count = String::from_utf8_lossy(&out.stdout).lines().count();
        ctx.push_str(&format!("Installed packages: {}\n", count));
    }

    // Orphan count
    if let Ok(orphans) = crate::pkg::pacman::list_orphans() {
        if !orphans.is_empty() {
            ctx.push_str(&format!("Orphan packages: {}\n", orphans.len()));
        }
    }

    // Failed systemd services
    if let Ok(out) = std::process::Command::new("systemctl")
        .args(["--failed", "--no-legend"])
        .output()
    {
        let failed = String::from_utf8_lossy(&out.stdout);
        let count = failed.lines().count();
        if count > 0 {
            ctx.push_str(&format!("Failed systemd services: {}\n", count));
            for line in failed.lines().take(5) {
                ctx.push_str(&format!("  - {}\n", line.split_whitespace().next().unwrap_or(line)));
            }
        }
    }

    ctx
}

/// Print help for interactive chat commands.
fn print_chat_help() {
    println!();
    println!("{}", "Chat Commands:".bold());
    println!("  {}    - Clear conversation history", "/clear".cyan());
    println!("  {}  - Show current system context", "/context".cyan());
    println!("  {}     - Show this help", "/help".cyan());
    println!("  {}     - Exit chat", "quit".yellow());
    println!();
    println!("{}", "Tips:".bold());
    println!("  - Ask anything about Arch Linux");
    println!("  - The assistant remembers conversation context");
    println!("  - Use /context to see what system info is available");
    println!();
}
