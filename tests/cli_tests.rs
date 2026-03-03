use clap::Parser;
use koompi::cli::commands::{Cli, Commands};

/// Helper to parse CLI args
fn parse(args: &[&str]) -> Cli {
    let mut full = vec!["koompi"];
    full.extend(args);
    Cli::parse_from(full)
}

#[test]
fn test_flat_install() {
    let cli = parse(&["install", "firefox"]);
    match cli.command {
        Some(Commands::Install { packages, aur, .. }) => {
            assert_eq!(packages, vec!["firefox"]);
            assert!(!aur);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_install_multiple_packages() {
    let cli = parse(&["install", "vim", "git", "htop"]);
    match cli.command {
        Some(Commands::Install { packages, .. }) => {
            assert_eq!(packages, vec!["vim", "git", "htop"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_install_aur_flag() {
    let cli = parse(&["install", "--aur", "paru-bin"]);
    match cli.command {
        Some(Commands::Install { packages, aur, .. }) => {
            assert_eq!(packages, vec!["paru-bin"]);
            assert!(aur);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_flat_remove() {
    let cli = parse(&["remove", "firefox"]);
    match cli.command {
        Some(Commands::Remove { packages, with_deps, purge }) => {
            assert_eq!(packages, vec!["firefox"]);
            assert!(!with_deps);
            assert!(!purge);
        }
        _ => panic!("Expected Remove command"),
    }
}

#[test]
fn test_flat_update_no_args() {
    let cli = parse(&["update"]);
    match cli.command {
        Some(Commands::Update { packages, aur, dry_run }) => {
            assert!(packages.is_none());
            assert!(!aur);
            assert!(!dry_run);
        }
        _ => panic!("Expected Update command"),
    }
}

#[test]
fn test_search_packages() {
    let cli = parse(&["search", "firefox"]);
    match cli.command {
        Some(Commands::Search { query, models, .. }) => {
            assert_eq!(query, "firefox");
            assert!(!models);
        }
        _ => panic!("Expected Search command"),
    }
}

#[test]
fn test_search_models_flag() {
    let cli = parse(&["search", "--models", "llama"]);
    match cli.command {
        Some(Commands::Search { query, models, .. }) => {
            assert_eq!(query, "llama");
            assert!(models);
        }
        _ => panic!("Expected Search command"),
    }
}

#[test]
fn test_flat_server() {
    let cli = parse(&["server", "llama-3.2-3b"]);
    match cli.command {
        Some(Commands::Server { model, port, host, .. }) => {
            assert_eq!(model, "llama-3.2-3b");
            assert_eq!(port, 8000);
            assert_eq!(host, "127.0.0.1");
        }
        _ => panic!("Expected Server command"),
    }
}

#[test]
fn test_flat_download() {
    let cli = parse(&["download", "mistralai/Mistral-7B"]);
    match cli.command {
        Some(Commands::Download { model }) => {
            assert_eq!(model, "mistralai/Mistral-7B");
        }
        _ => panic!("Expected Download command"),
    }
}

#[test]
fn test_ask_command() {
    let cli = parse(&["ask", "how", "to", "fix", "pacman"]);
    match cli.command {
        Some(Commands::Ask { question, model, max_tokens, with_context }) => {
            assert_eq!(question, vec!["how", "to", "fix", "pacman"]);
            assert!(model.is_none());
            assert_eq!(max_tokens, 1024);
            assert!(!with_context);
        }
        _ => panic!("Expected Ask command"),
    }
}

#[test]
fn test_ask_with_context_flag() {
    let cli = parse(&["ask", "--with-context", "why", "is", "my", "disk", "full"]);
    match cli.command {
        Some(Commands::Ask { with_context, .. }) => {
            assert!(with_context);
        }
        _ => panic!("Expected Ask command"),
    }
}

#[test]
fn test_chat_command() {
    let cli = parse(&["chat"]);
    match cli.command {
        Some(Commands::Chat { model, system_prompt }) => {
            assert!(model.is_none());
            assert!(system_prompt.is_none());
        }
        _ => panic!("Expected Chat command"),
    }
}

#[test]
fn test_sys_subcommand() {
    let cli = parse(&["sys", "info"]);
    match cli.command {
        Some(Commands::Sys { .. }) => {}
        _ => panic!("Expected Sys command"),
    }
}

#[test]
fn test_config_set() {
    let cli = parse(&["config", "set", "ai.port", "9000"]);
    match cli.command {
        Some(Commands::Config { .. }) => {}
        _ => panic!("Expected Config command"),
    }
}

#[test]
fn test_install_alias_i() {
    let cli = parse(&["i", "firefox"]);
    match cli.command {
        Some(Commands::Install { packages, .. }) => {
            assert_eq!(packages, vec!["firefox"]);
        }
        _ => panic!("Expected Install command via alias 'i'"),
    }
}

#[test]
fn test_list_models_flag() {
    let cli = parse(&["list", "--models"]);
    match cli.command {
        Some(Commands::List { models, .. }) => {
            assert!(models);
        }
        _ => panic!("Expected List command"),
    }
}

#[test]
fn test_info_ai_flag() {
    let cli = parse(&["info", "--ai"]);
    match cli.command {
        Some(Commands::Info { ai, name, .. }) => {
            assert!(ai);
            assert!(name.is_none());
        }
        _ => panic!("Expected Info command"),
    }
}
