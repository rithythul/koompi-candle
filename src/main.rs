use anyhow::Result;
use clap::Parser;
use tracing_subscriber::EnvFilter;

use koompi::cli::commands::{
    BackupCommands, Cli, Commands, ConfigCommands, DevCommands, ModelCommands, MonitorCommands,
    NetCommands, SysCommands,
};
use koompi::ai::backend::BackendPreference;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let log_level = cli.log_level.as_deref().unwrap_or("info");
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new(log_level)),
        )
        .init();

    // Determine backend preference from flags
    let backend_pref = if cli.cloud {
        BackendPreference::Cloud
    } else {
        BackendPreference::Local
    };

    match cli.command {
        // ── No subcommand → start agent REPL ─────────────────────────
        None => {
            let mut repl_config = koompi::agent::repl::ReplConfig::default();
            repl_config.backend = backend_pref;
            repl_config.cloud_model = cli.cloud_model.clone();
            koompi::agent::repl::start(repl_config).await?;
        }

        Some(command) => match command {
        // ── Package commands ─────────────────────────────────────────
        Commands::Install {
            packages,
            aur,
            verbose,
        } => {
            koompi::pkg::commands::install(&packages, aur, verbose).await?;
        }
        Commands::Remove {
            packages,
            with_deps,
            purge,
        } => {
            koompi::pkg::commands::remove(&packages, with_deps, purge).await?;
        }
        Commands::Update {
            packages,
            aur,
            dry_run,
        } => {
            koompi::pkg::commands::update(packages.as_deref(), aur, dry_run).await?;
        }
        Commands::Search {
            query,
            aur,
            all,
            models,
            verbose,
        } => {
            if models {
                // AI model search (future: search HuggingFace)
                koompi::ai::model::list_models(verbose).await?;
            } else {
                koompi::pkg::commands::search(&query, aur, all, verbose).await?;
            }
        }
        Commands::Info {
            name,
            installed,
            deps,
            ai,
        } => {
            if ai || name.is_none() {
                // No name given or --ai flag → show system/AI info
                if ai {
                    koompi::ai::model::show_ai_info().await?;
                } else {
                    koompi::sys::info::show_system_info().await?;
                }
            } else {
                let pkg = name.unwrap();
                koompi::pkg::commands::info(&pkg, installed, deps).await?;
            }
        }
        Commands::List {
            models,
            verbose,
            explicit,
            size,
            export,
        } => {
            if models {
                koompi::ai::model::list_models(verbose).await?;
            } else {
                koompi::pkg::commands::list(verbose, explicit, size, export.as_deref())
                    .await?;
            }
        }
        Commands::Clean {
            aggressive,
            dry_run,
        } => {
            koompi::pkg::commands::clean(aggressive, dry_run).await?;
        }
        Commands::Orphan { remove, confirm } => {
            koompi::pkg::commands::orphan(remove, confirm).await?;
        }

        // ── AI commands ──────────────────────────────────────────────
        Commands::Server {
            model,
            host,
            port,
            context_length,
            max_tokens,
            temperature,
            batch_size,
            memory,
            api_key,
            gpu,
        } => {
            koompi::ai::server::start_server(
                &model,
                &host,
                port,
                context_length,
                max_tokens,
                temperature,
                batch_size,
                memory.as_deref(),
                api_key.as_deref(),
                gpu,
            )
            .await?;
        }
        Commands::Download { model } => {
            koompi::ai::model::download_model(&model).await?;
        }
        Commands::Bench { model, prompts } => {
            koompi::ai::model::benchmark_model(&model, prompts).await?;
        }

        // ── AI Assistant ─────────────────────────────────────────────
        Commands::Ask {
            question,
            model,
            max_tokens,
            with_context,
        } => {
            koompi::ai::assistant::ask(&question.join(" "), model.as_deref(), max_tokens, with_context)
                .await?;
        }
        Commands::Chat {
            model,
            system_prompt,
        } => {
            koompi::ai::assistant::chat(model.as_deref(), system_prompt.as_deref())
                .await?;
        }

        // ── Grouped subcommands ──────────────────────────────────────
        Commands::Sys { command } => match command {
            SysCommands::Info => koompi::sys::info::show_system_info().await?,
            SysCommands::Health => koompi::sys::health::check_health().await?,
            SysCommands::Optimize => koompi::sys::info::show_optimization_tips().await?,
            SysCommands::Disk => koompi::sys::disk::analyze_disk().await?,
            SysCommands::Memory => koompi::sys::memory::analyze_memory().await?,
        },
        Commands::Config { command } => match command {
            ConfigCommands::Set { key, value } => {
                koompi::config::settings::set_config(&key, &value)?;
            }
            ConfigCommands::Get { key } => {
                koompi::config::settings::get_config(&key)?;
            }
            ConfigCommands::Init => {
                koompi::config::settings::init_config()?;
            }
        },

        // ── Extensions ───────────────────────────────────────────────
        Commands::Backup { command } => match command {
            BackupCommands::Create {
                name,
                dots,
                verbose,
            } => {
                koompi::backup::backup::create_backup(name.as_deref(), dots, verbose)
                    .await?;
            }
            BackupCommands::Restore {
                name,
                packages,
                config,
                dots,
                dry_run,
            } => {
                koompi::backup::backup::restore_backup(&name, packages, config, dots, dry_run)
                    .await?;
            }
            BackupCommands::List { verbose } => {
                koompi::backup::backup::list_backups(verbose).await?;
            }
            BackupCommands::Diff { name } => {
                koompi::backup::backup::diff_backup(&name).await?;
            }
        },
        Commands::Monitor { command } => match command {
            MonitorCommands::Dashboard { interval, count } => {
                koompi::monitor::monitor::dashboard(Some(interval), count).await?;
            }
            MonitorCommands::Cpu { interval, count } => {
                koompi::monitor::monitor::cpu_monitor(Some(interval), count).await?;
            }
            MonitorCommands::Mem { interval, count } => {
                koompi::monitor::monitor::memory_monitor(Some(interval), count).await?;
            }
            MonitorCommands::Proc {
                mem,
                limit,
                interval,
                count,
            } => {
                koompi::monitor::monitor::process_monitor(mem, limit, Some(interval), count)
                    .await?;
            }
            MonitorCommands::Io { interval, count } => {
                koompi::monitor::monitor::io_monitor(Some(interval), count).await?;
            }
        },
        Commands::Net { command } => match command {
            NetCommands::Status => {
                koompi::net::net::show_status().await?;
            }
            NetCommands::Ping { host, count } => {
                koompi::net::net::ping_host(&host, count).await?;
            }
            NetCommands::Dns { host, verbose } => {
                koompi::net::net::dns_lookup(&host, verbose).await?;
            }
            NetCommands::Ports { all } => {
                koompi::net::net::show_ports(all).await?;
            }
            NetCommands::Speed => {
                koompi::net::net::speed_test().await?;
            }
            NetCommands::Trace { host, max_hops } => {
                koompi::net::net::traceroute(&host, max_hops).await?;
            }
        },
        Commands::Dev { command } => match command {
            DevCommands::Env => {
                koompi::dev::dev::show_env().await?;
            }
            DevCommands::Clean {
                path,
                dry_run,
                verbose,
            } => {
                koompi::dev::dev::clean_artifacts(path.as_deref(), dry_run, verbose)
                    .await?;
            }
            DevCommands::Deps { install } => {
                koompi::dev::dev::check_deps(install).await?;
            }
            DevCommands::Init { template, name } => {
                koompi::dev::dev::init_project(&template, &name).await?;
            }
        },

        // ── Model management ─────────────────────────────────────────
        Commands::Models { command } => {
            handle_models_command(command).await?;
        }
        } // end Some(command)
    }

    Ok(())
}

// ─── Model Management Handler ────────────────────────────────────────────────

async fn handle_models_command(command: ModelCommands) -> Result<()> {
    use colored::Colorize;
    use koompi::ai::model_manager::ModelManager;
    use koompi::utils::output;

    let mgr = ModelManager::new()?;

    match command {
        ModelCommands::List { verbose } => {
            let models = mgr.list_downloaded()?;
            if models.is_empty() {
                output::info("No models downloaded yet.");
                output::info("  Download one: koompi models download <model>");
                output::info("  See options:  koompi models recommend");
                return Ok(());
            }
            output::header("Downloaded Models");
            for m in &models {
                if verbose {
                    println!(
                        "  {} [{}] {} — {}",
                        m.name.green(),
                        m.format.cyan(),
                        output::format_bytes(m.size_bytes).dimmed(),
                        m.path.display().to_string().dimmed()
                    );
                } else {
                    println!(
                        "  {} [{}] {}",
                        m.name.green(),
                        m.format.cyan(),
                        output::format_bytes(m.size_bytes).dimmed()
                    );
                }
            }
            println!();
            println!("  {} model(s)", models.len().to_string().cyan());
        }

        ModelCommands::Recommend => {
            let hw = mgr.hardware();
            output::header("Hardware Profile");
            output::kv("CPU", &hw.cpu_name);
            output::kv("Cores", &hw.cpu_cores.to_string());
            output::kv("RAM", &format!("{:.1} GiB", hw.ram_total_gib()));
            if let Some(ref gpu) = hw.gpu_name {
                output::kv("GPU", gpu);
            }
            output::kv("Tier", &format!("{}", hw.tier()));
            println!();

            let recs = mgr.recommend();
            if recs.is_empty() {
                output::warning("No catalog models match the current hardware tier.");
                return Ok(());
            }
            output::header("Recommended Models");
            for e in &recs {
                println!(
                    "  {:<30} {:>6}  {}",
                    e.name.green(),
                    e.size_display().dimmed(),
                    e.description.dimmed()
                );
            }
            println!();
            output::info("Download: koompi models download <name>");
        }

        ModelCommands::Download { model } => {
            mgr.download(&model).await?;
        }

        ModelCommands::Run {
            model,
            context_length,
        } => {
            let mut mgr = mgr;
            mgr.load(&model, context_length)?;
            output::success(&format!(
                "Model '{}' is loaded. Use koompi ask/chat/server to interact.",
                mgr.active_model_name().unwrap_or("unknown").green()
            ));
        }

        ModelCommands::Status => {
            if let Some(name) = mgr.active_model_name() {
                output::success(&format!("Active model: {}", name.green()));
            } else {
                output::info("No model currently loaded.");
                output::info("  Load one: koompi models run <model>");
            }
        }

        ModelCommands::Remove { model, yes } => {
            if !yes {
                use dialoguer::Confirm;
                let confirmed = Confirm::new()
                    .with_prompt(format!("Remove model '{}'?", model))
                    .default(false)
                    .interact()?;
                if !confirmed {
                    output::info("Cancelled.");
                    return Ok(());
                }
            }
            let mut mgr = mgr;
            mgr.remove(&model)?;
        }

        ModelCommands::Hardware => {
            let hw = mgr.hardware();
            output::header("Hardware Profile");
            output::kv("CPU", &hw.cpu_name);
            output::kv("Cores", &hw.cpu_cores.to_string());
            output::kv("RAM total", &format!("{:.1} GiB", hw.ram_total_gib()));
            output::kv("RAM available", &format!("{:.1} GiB", hw.ram_available_gib()));
            output::kv("GPU", hw.gpu_name.as_deref().unwrap_or("none"));
            if let Some(vram) = hw.vram_bytes {
                output::kv("VRAM", &output::format_bytes(vram));
            }
            output::kv("CUDA compiled", &hw.cuda_compiled.to_string());
            output::kv("Metal compiled", &hw.metal_compiled.to_string());
            output::kv("Tier", &format!("{}", hw.tier()));
            output::kv("Max model size", &format!("{:.0} GiB", hw.max_model_gib()));
        }

        ModelCommands::Search { query } => {
            let q = query.to_lowercase();
            let entries = mgr.registry().catalog();
            let matches: Vec<_> = entries
                .iter()
                .filter(|e| {
                    e.name.to_lowercase().contains(&q)
                        || e.description.to_lowercase().contains(&q)
                        || e.tags.iter().any(|t| t.to_lowercase().contains(&q))
                })
                .collect();

            if matches.is_empty() {
                output::info(&format!("No models matching '{}'", query));
                return Ok(());
            }

            output::header(&format!("Models matching '{}'", query));
            for e in &matches {
                println!(
                    "  {:<30} {:>6}  {}",
                    e.name.green(),
                    e.size_display().dimmed(),
                    e.description.dimmed()
                );
            }
            println!();
            output::info("Download: koompi models download <name>");
        }
    }

    Ok(())
}
