//! Agent REPL — the conversational interface.
//!
//! Launch with bare `koompi` (no subcommand). Provides a readline-style
//! loop where users type naturally and the agent responds with text
//! and/or actions.

use anyhow::Result;
use colored::Colorize;
use std::io::{self, BufRead, Write};
use tracing::info;

use crate::agent::action::{self, Action};
use crate::agent::context::ConversationContext;
use crate::agent::executor;
use crate::agent::prompt;
use crate::agent::skills::{SkillRegistry, ValidationResult};
use crate::ai::inference::{GenerationConfig, InferenceEngine};
use crate::ai::model_manager::ModelManager;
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
}

impl Default for ReplConfig {
    fn default() -> Self {
        Self {
            context_length: 4096,
            max_tokens: 2048,
            temperature: 0.7,
            model: None,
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

    // Initialize model manager & load a model
    let mut mgr = ModelManager::new()?;

    // First-run: download a model if none exist
    if !mgr.has_models()? {
        crate::ai::first_run::first_run_if_needed(&mgr).await?;
        // Re-check after first-run
        if !mgr.has_models()? {
            output::error("No models available. Cannot start agent.");
            output::info("Download a model: koompi models download <model>");
            return Ok(());
        }
    }

    // Load model
    match &config.model {
        Some(m) => mgr.load(m, config.context_length)?,
        None => mgr.auto_load(config.context_length)?,
    }

    let model_name = mgr.active_model_name().unwrap_or("unknown").to_string();
    println!(
        "  Model: {}  |  Type {} to exit\n",
        model_name.green(),
        "/quit".dimmed()
    );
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
                    "Current model: {}",
                    mgr.active_model_name().unwrap_or("none").green()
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
            _ if input.starts_with("/swap ") => {
                let new_model = input.trim_start_matches("/swap ").trim();
                match mgr.swap(new_model, config.context_length) {
                    Ok(()) => output::success(&format!(
                        "Switched to: {}",
                        mgr.active_model_name().unwrap_or("unknown").green()
                    )),
                    Err(e) => output::error(&format!("Swap failed: {}", e)),
                }
                continue;
            }
            _ => {}
        }

        // Add user input to context
        ctx.add_user(&input);

        // ── Skill Orchestration ──────────────────────────────────────
        // Select relevant skills and inject their knowledge into this
        // specific turn. This is what makes it model-agnostic: the LLM
        // gets domain expertise regardless of its training data.
        let skill_context = skill_registry.build_context(&input);
        let mut augmented_prompt = ctx.build_prompt();
        if !skill_context.is_empty() {
            // Insert skill knowledge right before the assistant tag
            // so the LLM has it fresh in context for this response.
            if let Some(pos) = augmented_prompt.rfind("<|assistant|>") {
                augmented_prompt.insert_str(pos, &skill_context);
            } else {
                augmented_prompt.push_str(&skill_context);
            }
        }

        // Generate response
        let engine = match mgr.engine_mut() {
            Some(e) => e,
            None => {
                output::error("No model loaded.");
                continue;
            }
        };

        let response = match engine.generate(&augmented_prompt, &gen_config) {
            Ok(out) => out.text,
            Err(e) => {
                output::error(&format!("Generation error: {}", e));
                ctx.add_assistant("[error generating response]");
                continue;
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
    mgr.unload();
    Ok(())
}

fn print_help() {
    println!();
    println!("  {}",  "REPL Commands".bold().underline());
    println!("  {}  — Exit the session", "/quit".cyan());
    println!("  {}  — Clear conversation history", "/clear".cyan());
    println!("  {}  — Show current model", "/model".cyan());
    println!("  {} — Switch to a different model", "/swap <model>".cyan());
    println!("  {} — List active skills", "/skills".cyan());
    println!("  {}  — Show this help", "/help".cyan());
    println!();
    println!("  {}", "Just type naturally — ask questions, give commands.".dimmed());
    println!("  {}", "Skills auto-inject domain knowledge (Arch, systemd, etc.)".dimmed());
    println!("  {}", "so any model gives correct, OS-specific answers.".dimmed());
    println!();
}
