//! Agent REPL — the conversational interface.
//!
//! Launch with bare `koompi` (no subcommand). Provides a readline-style
//! loop where users type naturally and the agent responds with text
//! and/or actions.
//!
//! Supports both local (candle) and cloud (API) backends. Switch at
//! runtime with `/local` and `/cloud`, or launch with `--cloud`.

use anyhow::Result;
use colored::Colorize;
use std::io::{self, BufRead, Write};

use crate::agent::action;
use crate::agent::context::ConversationContext;
use crate::agent::executor;
use crate::agent::prompt;
use crate::agent::skills::{SkillRegistry, ValidationResult};
use crate::ai::backend::{Backend, BackendPreference};
use crate::ai::cloud::CloudProvider;
use crate::ai::inference::GenerationConfig;
use crate::ai::model_manager::ModelManager;
use crate::config::settings;
use crate::utils::output;

/// Configuration for the REPL session.
pub struct ReplConfig {
    /// Maximum context length for the model.
    pub context_length: usize,
    /// Maximum tokens to generate per response.
    pub max_tokens: usize,
    /// Temperature for generation.
    pub temperature: f64,
    /// Model to use (auto-detect if None).
    pub model: Option<String>,
    /// Backend preference (local or cloud).
    pub backend: BackendPreference,
    /// Override cloud model name.
    pub cloud_model: Option<String>,
}

impl Default for ReplConfig {
    fn default() -> Self {
        Self {
            context_length: 4096,
            max_tokens: 2048,
            temperature: 0.7,
            model: None,
            backend: BackendPreference::default(),
            cloud_model: None,
        }
    }
}

/// Start the agent REPL (main entry point for bare `koompi`).
pub async fn start(config: ReplConfig) -> Result<()> {
    output::banner();
    println!(
        "  {} {}\n",
        "KOOMPI Assistant".cyan().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );

    // Initialize backend based on preference
    let mut backend = init_backend(&config)?;

    println!(
        "  Backend: {}  |  Model: {}",
        backend.name().green(),
        backend.model_name().green(),
    );
    println!("  Type {} to exit\n", "/quit".dimmed());
    output::separator();

    // Initialize skill registry (model-agnostic knowledge injection)
    let skill_registry = SkillRegistry::new();
    println!(
        "  Skills: {}\n",
        skill_registry
            .list_ids()
            .join(", ")
            .dimmed()
    );

    // Build conversation context
    let sys_context = prompt::gather_context();
    let system_prompt = prompt::build_system_prompt(&sys_context, &[]);
    let mut ctx = ConversationContext::new(system_prompt, 20);

    let gen_config = GenerationConfig {
        max_tokens: config.max_tokens,
        temperature: config.temperature,
        ..Default::default()
    };

    // REPL loop
    let stdin = io::stdin();
    let mut reader = stdin.lock().lines();

    loop {
        // Prompt
        print!("{} ", "›".cyan().bold());
        io::stdout().flush()?;

        // Read input
        let line = match reader.next() {
            Some(Ok(line)) => line,
            Some(Err(e)) => {
                output::error(&format!("Read error: {}", e));
                continue;
            }
            None => break, // EOF
        };

        let input = line.trim().to_string();
        if input.is_empty() {
            continue;
        }

        // Limit input length to prevent context overflow
        if input.len() > 10_000 {
            output::warning("Input too long (>10KB). Please shorten the message.");
            continue;
        }

        // Handle REPL commands
        match input.as_str() {
            "/quit" | "/exit" | "/q" => {
                println!("\n{}", "Goodbye!".dimmed());
                break;
            }
            "/clear" => {
                ctx.clear();
                output::info("Conversation cleared.");
                continue;
            }
            "/model" => {
                output::info(&format!(
                    "Current model: {} ({})",
                    backend.model_name().green(),
                    backend.name().dimmed(),
                ));
                continue;
            }
            "/help" => {
                print_help();
                continue;
            }
            "/skills" => {
                println!();
                println!("  {}", "Active Skills".bold().underline());
                for id in skill_registry.list_ids() {
                    println!("  {} {}", "•".cyan(), id);
                }
                println!();
                println!(
                    "  {}",
                    "Skills provide domain knowledge to any model.".dimmed()
                );
                println!(
                    "  {}",
                    "Relevant skills are auto-selected per query.".dimmed()
                );
                println!();
                continue;
            }
            "/backend" => {
                output::info(&format!(
                    "Backend: {} | Model: {}",
                    backend.name().green(),
                    backend.model_name().green(),
                ));
                continue;
            }
            "/cloud" => {
                match switch_to_cloud(&config) {
                    Ok(new_backend) => {
                        backend = new_backend;
                        output::success(&format!(
                            "Switched to cloud: {} ({})",
                            backend.model_name().green(),
                            backend.name()
                        ));
                    }
                    Err(e) => output::error(&format!("Failed to switch to cloud: {}", e)),
                }
                continue;
            }
            "/local" => {
                match switch_to_local(&config) {
                    Ok(new_backend) => {
                        backend = new_backend;
                        output::success(&format!(
                            "Switched to local: {}",
                            backend.model_name().green()
                        ));
                    }
                    Err(e) => output::error(&format!("Failed to switch to local: {}", e)),
                }
                continue;
            }
            _ if input.starts_with("/swap ") => {
                let new_model = input.trim_start_matches("/swap ").trim();
                if let Some(mgr) = backend.manager_mut() {
                    match mgr.swap(new_model, config.context_length) {
                        Ok(()) => output::success(&format!(
                            "Switched to: {}",
                            mgr.active_model_name().unwrap_or("unknown").green()
                        )),
                        Err(e) => output::error(&format!("Swap failed: {}", e)),
                    }
                } else {
                    output::warning("Model swap is only available in local mode. Use /local first.");
                }
                continue;
            }
            _ => {}
        }

        // Add user input to context
        ctx.add_user(&input);

        // ── Skill Orchestration ──────────────────────────────────────
        let skill_context = skill_registry.build_context(&input);

        // ── Generate response ────────────────────────────────────────
        let response = if backend.is_cloud() {
            // Cloud: use structured messages
            let mut messages = ctx.build_messages();
            // Inject skill context into the last user message
            if !skill_context.is_empty() {
                if let Some(last_user) = messages.iter_mut().rev().find(|m| {
                    matches!(m.role, crate::agent::context::Role::User)
                }) {
                    last_user.content = format!(
                        "{}\n\n[Relevant system knowledge]\n{}",
                        last_user.content, skill_context
                    );
                }
            }
            match backend.generate_chat(&messages, &gen_config) {
                Ok(out) => out.text,
                Err(e) => {
                    output::error(&format!("Cloud API error: {}", e));
                    ctx.add_assistant("[error generating response]");
                    continue;
                }
            }
        } else {
            // Local: use raw prompt
            let mut augmented_prompt = ctx.build_prompt();
            if !skill_context.is_empty() {
                if let Some(pos) = augmented_prompt.rfind("<|assistant|>") {
                    augmented_prompt.insert_str(pos, &skill_context);
                } else {
                    augmented_prompt.push_str(&skill_context);
                }
            }

            match backend.generate(&augmented_prompt, &gen_config) {
                Ok(out) => out.text,
                Err(e) => {
                    output::error(&format!("Generation error: {}", e));
                    ctx.add_assistant("[error generating response]");
                    continue;
                }
            }
        };

        // Parse actions from response
        let actions = action::parse_actions(&response);
        let text_part = action::extract_text(&response);

        // Show text response
        if !text_part.is_empty() {
            println!();
            println!("{}", text_part);
        }

        // Execute actions with skill validation
        for act in &actions {
            // Validate action against skills first
            match skill_registry.validate(&input, act) {
                ValidationResult::Ok => {}
                ValidationResult::Warn(msg) => {
                    output::warning(&msg);
                }
                ValidationResult::Suggest(msg) => {
                    output::info(&format!("Suggestion: {}", msg));
                }
                ValidationResult::Reject(msg) => {
                    output::error(&format!("Blocked: {}", msg));
                    continue;
                }
            }

            if executor::confirm_action(act) {
                match executor::execute(act).await {
                    Ok(result) => {
                        if !result.output.is_empty() {
                            println!();
                            println!("{}", result.output.dimmed());
                        }
                        if !result.success {
                            output::warning("Action completed with errors.");
                        }
                        // Post-action hints from skills
                        let hints =
                            skill_registry.post_action_hints(&input, act, &result.output);
                        for hint in hints {
                            output::info(&format!("Tip: {}", hint));
                        }
                    }
                    Err(e) => {
                        output::error(&format!("Execution failed: {}", e));
                    }
                }
            } else {
                output::info("Action skipped.");
            }
        }

        // Add assistant response to context
        ctx.add_assistant(&response);
        println!();
    }

    // Cleanup
    backend.unload();
    Ok(())
}

// ─── Backend initialization helpers ──────────────────────────────────────────

/// Initialize the appropriate backend from ReplConfig.
fn init_backend(config: &ReplConfig) -> Result<Backend> {
    match config.backend {
        BackendPreference::Cloud => switch_to_cloud(config),
        BackendPreference::Local => switch_to_local(config),
    }
}

/// Create a cloud backend from config.
fn switch_to_cloud(config: &ReplConfig) -> Result<Backend> {
    let cfg = settings::load_config()?;

    let model = config
        .cloud_model
        .as_deref()
        .unwrap_or(&cfg.cloud.model);

    let provider = CloudProvider::from_config(
        &cfg.cloud.provider,
        &cfg.cloud.base_url,
        &cfg.cloud.api_key,
        model,
    )?;

    Ok(Backend::cloud(provider))
}

/// Create a local backend by loading a model.
fn switch_to_local(config: &ReplConfig) -> Result<Backend> {
    let mut mgr = ModelManager::new()?;

    // First-run: download a model if none exist
    if !mgr.has_models()? {
        // Can't do async first-run from a sync helper — just report the error
        output::error("No local models available.");
        output::info("Download a model first: koompi models download <model>");
        output::info("Or use cloud mode: /cloud");
        anyhow::bail!("No local models available");
    }

    match &config.model {
        Some(m) => mgr.load(m, config.context_length)?,
        None => mgr.auto_load(config.context_length)?,
    }

    Ok(Backend::local(mgr))
}

fn print_help() {
    println!();
    println!("  {}",  "REPL Commands".bold().underline());
    println!("  {}  — Exit the session", "/quit".cyan());
    println!("  {}  — Clear conversation history", "/clear".cyan());
    println!("  {}  — Show current model & backend", "/model".cyan());
    println!("  {} — Show backend info", "/backend".cyan());
    println!("  {} — Switch to a different local model", "/swap <model>".cyan());
    println!("  {} — List active skills", "/skills".cyan());
    println!("  {} — Switch to cloud API", "/cloud".cyan());
    println!("  {} — Switch to local model", "/local".cyan());
    println!("  {}  — Show this help", "/help".cyan());
    println!();
    println!("  {}", "Just type naturally — ask questions, give commands.".dimmed());
    println!("  {}", "Skills auto-inject domain knowledge (Arch, systemd, etc.)".dimmed());
    println!("  {}", "so any model gives correct, OS-specific answers.".dimmed());
    println!();
    println!("  {}", "Cloud config: koompi config set cloud.provider openai".dimmed());
    println!("  {}", "              koompi config set cloud.api_key sk-...".dimmed());
    println!();
}
