//! System backup and restore module for koompi.
//!
//! Supports backing up:
//! - Explicitly installed package lists (pacman + AUR)
//! - User configuration files (dotfiles)
//! - koompi configuration
//! - Systemd user services
//!
//! Backups are stored as compressed tar archives in `~/.local/share/koompi/backups/`.

use anyhow::{Context, Result};
use chrono::Local;
use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::utils::output;

// ─── Paths ───────────────────────────────────────────────────────────────────

/// Get the backups directory
fn backups_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("~/.local/share"))
        .join("koompi")
        .join("backups")
}

/// Ensure the backups directory exists
fn ensure_backups_dir() -> Result<PathBuf> {
    let dir = backups_dir();
    if !dir.exists() {
        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create backups directory: {}", dir.display()))?;
    }
    Ok(dir)
}

// ─── Create Backup ──────────────────────────────────────────────────────────

/// Create a full system backup snapshot
pub async fn create_backup(name: Option<&str>, include_dots: bool, verbose: bool) -> Result<()> {
    let dir = ensure_backups_dir()?;
    let timestamp = Local::now().format("%Y%m%d_%H%M%S");
    let backup_name = match name {
        Some(n) => format!("{}_{}", n, timestamp),
        None => format!("backup_{}", timestamp),
    };
    let backup_dir = dir.join(&backup_name);
    fs::create_dir_all(&backup_dir)?;

    output::header("Creating System Backup");
    output::kv("Name", &backup_name);
    output::kv("Location", &backup_dir.display().to_string());
    println!();

    let mut file_count = 0u32;

    // 1. Save explicitly installed packages (official repos)
    print!("  {} Saving package list (official)...", "●".cyan());
    let official = capture_command("pacman", &["-Qqen"])?;
    let official_path = backup_dir.join("packages-official.txt");
    fs::write(&official_path, &official)?;
    let pkg_count = official.lines().count();
    println!(" {} ({} packages)", "done".green(), pkg_count);
    file_count += 1;

    // 2. Save AUR / foreign packages
    print!("  {} Saving package list (AUR/foreign)...", "●".cyan());
    let foreign = capture_command("pacman", &["-Qqem"])?;
    let foreign_path = backup_dir.join("packages-aur.txt");
    fs::write(&foreign_path, &foreign)?;
    let aur_count = foreign.lines().count();
    println!(" {} ({} packages)", "done".green(), aur_count);
    file_count += 1;

    // 3. Save pacman configuration
    print!("  {} Saving pacman configuration...", "●".cyan());
    if Path::new("/etc/pacman.conf").exists() {
        fs::copy("/etc/pacman.conf", backup_dir.join("pacman.conf"))?;
        file_count += 1;
        println!(" {}", "done".green());
    } else {
        println!(" {}", "skipped (not found)".dimmed());
    }

    // 4. Save koompi configuration
    print!("  {} Saving koompi configuration...", "●".cyan());
    let koompi_config = crate::config::settings::config_file();
    if koompi_config.exists() {
        let koompi_dir = backup_dir.join("koompi");
        fs::create_dir_all(&koompi_dir)?;
        fs::copy(&koompi_config, koompi_dir.join("config.toml"))?;
        file_count += 1;
        println!(" {}", "done".green());
    } else {
        println!(" {}", "skipped (no config)".dimmed());
    }

    // 5. Save systemd user units
    print!("  {} Saving systemd user units...", "●".cyan());
    let user_units_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("systemd/user");
    if user_units_dir.exists() {
        let dest = backup_dir.join("systemd-user");
        copy_dir_recursive(&user_units_dir, &dest)?;
        let unit_count = count_files(&dest);
        file_count += unit_count;
        println!(" {} ({} files)", "done".green(), unit_count);
    } else {
        println!(" {}", "skipped (none)".dimmed());
    }

    // 6. Save dotfiles (optional)
    if include_dots {
        print!("  {} Saving dotfiles...", "●".cyan());
        let home = dirs::home_dir().unwrap_or_default();
        let dots_dir = backup_dir.join("dotfiles");
        fs::create_dir_all(&dots_dir)?;

        let dotfile_patterns = [
            ".bashrc",
            ".bash_profile",
            ".zshrc",
            ".zsh_history",
            ".profile",
            ".gitconfig",
            ".gitignore_global",
            ".tmux.conf",
            ".vimrc",
            ".inputrc",
            ".xinitrc",
            ".Xresources",
            ".nanorc",
        ];

        let mut dot_count = 0u32;
        for pattern in &dotfile_patterns {
            let src = home.join(pattern);
            if src.exists() && src.is_file() {
                fs::copy(&src, dots_dir.join(pattern))?;
                dot_count += 1;
                if verbose {
                    println!("\n    {} {}", "→".dimmed(), pattern);
                }
            }
        }

        // Config directories worth backing up
        let config_dirs = [
            "alacritty",
            "kitty",
            "hypr",
            "sway",
            "waybar",
            "rofi",
            "dunst",
            "i3",
            "polybar",
            "picom",
            "nvim",
            "helix",
            "fish",
            "starship.toml",
        ];

        let xdg_config = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
        let config_backup_dir = dots_dir.join("config");
        for dir_name in &config_dirs {
            let src = xdg_config.join(dir_name);
            if src.exists() {
                let dest = config_backup_dir.join(dir_name);
                if src.is_file() {
                    fs::create_dir_all(&config_backup_dir)?;
                    fs::copy(&src, &dest)?;
                    dot_count += 1;
                } else if src.is_dir() {
                    copy_dir_recursive(&src, &dest)?;
                    dot_count += count_files(&dest);
                }
                if verbose {
                    println!("    {} .config/{}", "→".dimmed(), dir_name);
                }
            }
        }

        file_count += dot_count;
        if !verbose {
            println!(" {} ({} files)", "done".green(), dot_count);
        } else {
            println!("    {} dotfiles total: {}", "✓".green(), dot_count);
        }
    }

    // 7. Save system metadata
    let meta = SystemMeta::gather()?;
    let meta_json = serde_json::to_string_pretty(&meta)?;
    fs::write(backup_dir.join("system-meta.json"), &meta_json)?;
    file_count += 1;

    output::separator();
    output::success(&format!(
        "Backup created: {} ({} files)",
        backup_name.cyan(),
        file_count
    ));
    output::kv("Path", &backup_dir.display().to_string());

    Ok(())
}

// ─── Restore Backup ─────────────────────────────────────────────────────────

/// Restore from a backup
pub async fn restore_backup(name: &str, packages: bool, config: bool, dots: bool, dry_run: bool) -> Result<()> {
    let dir = backups_dir();
    let backup_dir = find_backup(&dir, name)?;

    output::header("Restore from Backup");
    output::kv("Backup", name);
    output::kv("Path", &backup_dir.display().to_string());
    if dry_run {
        output::warning("DRY RUN — no changes will be made");
    }
    println!();

    // Load system metadata
    let meta_path = backup_dir.join("system-meta.json");
    if meta_path.exists() {
        let meta: SystemMeta = serde_json::from_str(&fs::read_to_string(&meta_path)?)?;
        output::kv("Backup date", &meta.timestamp);
        output::kv("Kernel", &meta.kernel);
        output::kv("Hostname", &meta.hostname);
        println!();
    }

    // Restore packages
    if packages {
        // Official packages
        let official_path = backup_dir.join("packages-official.txt");
        if official_path.exists() {
            let pkg_list = fs::read_to_string(&official_path)?;
            let pkgs: Vec<&str> = pkg_list.lines().filter(|l| !l.is_empty()).collect();
            println!(
                "  {} Official packages to restore: {}",
                "●".cyan(),
                pkgs.len()
            );

            if !dry_run {
                // Find which packages are not currently installed
                let installed = capture_command("pacman", &["-Qq"])?;
                let installed_set: std::collections::HashSet<&str> =
                    installed.lines().collect();
                let missing: Vec<&&str> = pkgs
                    .iter()
                    .filter(|p| !installed_set.contains(**p))
                    .collect();

                if missing.is_empty() {
                    println!("    {} All official packages already installed", "✓".green());
                } else {
                    println!("    {} {} packages to install", "→".cyan(), missing.len());
                    let pkg_str: Vec<&str> = missing.iter().map(|p| **p).collect();
                    let status = std::process::Command::new("sudo")
                        .args(["pacman", "-S", "--needed", "--noconfirm"])
                        .args(&pkg_str)
                        .status()?;
                    if status.success() {
                        println!("    {} Official packages restored", "✓".green());
                    } else {
                        output::warning("Some packages may have failed to install");
                    }
                }
            } else {
                // Find missing in dry run
                let installed = capture_command("pacman", &["-Qq"])?;
                let installed_set: std::collections::HashSet<&str> =
                    installed.lines().collect();
                let missing: Vec<&&str> = pkgs
                    .iter()
                    .filter(|p| !installed_set.contains(**p))
                    .collect();
                println!(
                    "    {} Would install {} packages",
                    "→".dimmed(),
                    missing.len()
                );
            }
        }

        // AUR packages
        let aur_path = backup_dir.join("packages-aur.txt");
        if aur_path.exists() {
            let aur_list = fs::read_to_string(&aur_path)?;
            let aur_pkgs: Vec<&str> = aur_list.lines().filter(|l| !l.is_empty()).collect();
            if !aur_pkgs.is_empty() {
                println!(
                    "  {} AUR/foreign packages: {}",
                    "●".cyan(),
                    aur_pkgs.len()
                );
                if dry_run {
                    for pkg in aur_pkgs.iter().take(20) {
                        println!("    {}", pkg.dimmed());
                    }
                    if aur_pkgs.len() > 20 {
                        println!("    {} ... and {} more", "".dimmed(), aur_pkgs.len() - 20);
                    }
                } else {
                    // Detect AUR helper
                    let helper = detect_aur_helper();
                    if let Some(h) = helper {
                        let installed = capture_command("pacman", &["-Qq"])?;
                        let installed_set: std::collections::HashSet<&str> =
                            installed.lines().collect();
                        let missing: Vec<&&str> = aur_pkgs
                            .iter()
                            .filter(|p| !installed_set.contains(**p))
                            .collect();
                        if !missing.is_empty() {
                            println!("    {} Installing {} AUR packages via {}...", "→".cyan(), missing.len(), h);
                            let pkg_str: Vec<&str> = missing.iter().map(|p| **p).collect();
                            let _ = std::process::Command::new(&h)
                                .args(["-S", "--needed", "--noconfirm"])
                                .args(&pkg_str)
                                .status();
                        }
                    } else {
                        output::warning("No AUR helper found (paru/yay). AUR packages not restored.");
                    }
                }
            }
        }
    }

    // Restore koompi config
    if config {
        let koompi_conf = backup_dir.join("koompi/config.toml");
        if koompi_conf.exists() {
            let dest = crate::config::settings::config_file();
            if dry_run {
                println!(
                    "  {} Would restore koompi config to {}",
                    "→".dimmed(),
                    dest.display()
                );
            } else {
                let dest_dir = dest.parent().unwrap();
                fs::create_dir_all(dest_dir)?;
                fs::copy(&koompi_conf, &dest)?;
                println!("  {} Restored koompi configuration", "✓".green());
            }
        }
    }

    // Restore dotfiles
    if dots {
        let dots_dir = backup_dir.join("dotfiles");
        if dots_dir.exists() {
            let home = dirs::home_dir().unwrap_or_default();
            let xdg_config = dirs::config_dir().unwrap_or_else(|| home.join(".config"));

            // Restore root dotfiles
            for entry in fs::read_dir(&dots_dir)? {
                let entry = entry?;
                let name = entry.file_name();
                let name_str = name.to_string_lossy();

                if name_str == "config" {
                    continue; // handled separately
                }

                let dest = home.join(&*name_str);
                if dry_run {
                    println!("  {} Would restore ~/{}", "→".dimmed(), name_str);
                } else {
                    if entry.file_type()?.is_file() {
                        fs::copy(entry.path(), &dest)?;
                    }
                    println!("  {} Restored ~/{}", "✓".green(), name_str);
                }
            }

            // Restore config directories
            let config_src = dots_dir.join("config");
            if config_src.exists() {
                for entry in fs::read_dir(&config_src)? {
                    let entry = entry?;
                    let name = entry.file_name();
                    let dest = xdg_config.join(&name);

                    if dry_run {
                        println!(
                            "  {} Would restore .config/{}",
                            "→".dimmed(),
                            name.to_string_lossy()
                        );
                    } else {
                        if entry.file_type()?.is_dir() {
                            copy_dir_recursive(&entry.path(), &dest)?;
                        } else {
                            fs::create_dir_all(&xdg_config)?;
                            fs::copy(entry.path(), &dest)?;
                        }
                        println!(
                            "  {} Restored .config/{}",
                            "✓".green(),
                            name.to_string_lossy()
                        );
                    }
                }
            }
        } else {
            println!("  {} No dotfiles in this backup", "⚠".yellow());
        }
    }

    output::separator();
    if dry_run {
        output::info("Dry run complete. No changes were made.");
    } else {
        output::success("Restore complete!");
    }

    Ok(())
}

// ─── List Backups ───────────────────────────────────────────────────────────

/// List all available backups
pub async fn list_backups(verbose: bool) -> Result<()> {
    let dir = backups_dir();

    output::header("Available Backups");

    if !dir.exists() {
        output::info("No backups found. Create one with: koompi backup create");
        return Ok(());
    }

    let mut entries: Vec<_> = fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .collect();

    if entries.is_empty() {
        output::info("No backups found. Create one with: koompi backup create");
        return Ok(());
    }

    entries.sort_by(|a, b| b.file_name().cmp(&a.file_name()));

    for entry in &entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        let meta_path = entry.path().join("system-meta.json");
        let size = dir_size(&entry.path());

        if verbose && meta_path.exists() {
            if let Ok(content) = fs::read_to_string(&meta_path) {
                if let Ok(meta) = serde_json::from_str::<SystemMeta>(&content) {
                    println!("  {} {}", "●".cyan(), name_str.bold());
                    println!("    Date:     {}", meta.timestamp);
                    println!("    Kernel:   {}", meta.kernel);
                    println!("    Hostname: {}", meta.hostname);
                    println!("    Size:     {}", output::format_bytes(size));

                    // Count packages
                    let official = entry.path().join("packages-official.txt");
                    let aur = entry.path().join("packages-aur.txt");
                    if official.exists() {
                        let count = fs::read_to_string(&official)
                            .map(|s| s.lines().count())
                            .unwrap_or(0);
                        println!("    Packages: {} official", count);
                    }
                    if aur.exists() {
                        let count = fs::read_to_string(&aur)
                            .map(|s| s.lines().count())
                            .unwrap_or(0);
                        println!("              {} AUR/foreign", count);
                    }
                    println!();
                    continue;
                }
            }
        }

        println!(
            "  {} {} ({})",
            "●".cyan(),
            name_str.bold(),
            output::format_bytes(size).dimmed()
        );
    }

    println!();
    output::kv("Total backups", &entries.len().to_string());
    output::kv("Backup directory", &dir.display().to_string());

    Ok(())
}

// ─── Diff Backup ────────────────────────────────────────────────────────────

/// Compare current system state with a backup
pub async fn diff_backup(name: &str) -> Result<()> {
    let dir = backups_dir();
    let backup_dir = find_backup(&dir, name)?;

    output::header(&format!("Comparing with backup: {}", name));

    // Compare official packages
    let official_path = backup_dir.join("packages-official.txt");
    if official_path.exists() {
        let backup_pkgs: std::collections::HashSet<String> =
            fs::read_to_string(&official_path)?
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect();

        let current = capture_command("pacman", &["-Qqen"])?;
        let current_pkgs: std::collections::HashSet<String> = current
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();

        let added: Vec<_> = current_pkgs.difference(&backup_pkgs).collect();
        let removed: Vec<_> = backup_pkgs.difference(&current_pkgs).collect();

        println!("{}", "Official Packages:".bold());
        if added.is_empty() && removed.is_empty() {
            println!("  {} No changes", "✓".green());
        } else {
            if !added.is_empty() {
                println!(
                    "  {} {} packages added since backup:",
                    "+".green().bold(),
                    added.len()
                );
                for pkg in &added {
                    println!("    {} {}", "+".green(), pkg);
                }
            }
            if !removed.is_empty() {
                println!(
                    "  {} {} packages removed since backup:",
                    "-".red().bold(),
                    removed.len()
                );
                for pkg in &removed {
                    println!("    {} {}", "-".red(), pkg);
                }
            }
        }
    }

    // Compare AUR packages
    let aur_path = backup_dir.join("packages-aur.txt");
    if aur_path.exists() {
        let backup_aur: std::collections::HashSet<String> =
            fs::read_to_string(&aur_path)?
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect();

        let current = capture_command("pacman", &["-Qqem"])?;
        let current_aur: std::collections::HashSet<String> = current
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();

        let added: Vec<_> = current_aur.difference(&backup_aur).collect();
        let removed: Vec<_> = backup_aur.difference(&current_aur).collect();

        println!();
        println!("{}", "AUR / Foreign Packages:".bold());
        if added.is_empty() && removed.is_empty() {
            println!("  {} No changes", "✓".green());
        } else {
            if !added.is_empty() {
                println!(
                    "  {} {} added:",
                    "+".green().bold(),
                    added.len()
                );
                for pkg in &added {
                    println!("    {} {}", "+".green(), pkg);
                }
            }
            if !removed.is_empty() {
                println!(
                    "  {} {} removed:",
                    "-".red().bold(),
                    removed.len()
                );
                for pkg in &removed {
                    println!("    {} {}", "-".red(), pkg);
                }
            }
        }
    }

    Ok(())
}

// ─── Helpers ────────────────────────────────────────────────────────────────

/// System metadata stored with each backup
#[derive(serde::Serialize, serde::Deserialize)]
struct SystemMeta {
    timestamp: String,
    kernel: String,
    hostname: String,
    arch: String,
    koompi_version: String,
}

impl SystemMeta {
    fn gather() -> Result<Self> {
        use sysinfo::System;
        Ok(Self {
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            kernel: System::kernel_version().unwrap_or_else(|| "unknown".into()),
            hostname: System::host_name().unwrap_or_else(|| "unknown".into()),
            arch: std::env::consts::ARCH.to_string(),
            koompi_version: env!("CARGO_PKG_VERSION").to_string(),
        })
    }
}

/// Find a backup directory by name (exact or prefix match)
fn find_backup(backups_dir: &Path, name: &str) -> Result<PathBuf> {
    let exact = backups_dir.join(name);
    if exact.exists() && exact.is_dir() {
        return Ok(exact);
    }

    // Try prefix match
    let mut matches: Vec<PathBuf> = Vec::new();
    if backups_dir.exists() {
        for entry in fs::read_dir(backups_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                let entry_name = entry.file_name();
                if entry_name.to_string_lossy().starts_with(name) {
                    matches.push(entry.path());
                }
            }
        }
    }

    match matches.len() {
        0 => anyhow::bail!("No backup found matching '{}'", name),
        1 => Ok(matches.remove(0)),
        _ => {
            eprintln!("Multiple backups match '{}':", name);
            for m in &matches {
                eprintln!(
                    "  {}",
                    m.file_name().unwrap_or_default().to_string_lossy()
                );
            }
            anyhow::bail!("Ambiguous backup name. Please be more specific.")
        }
    }
}

/// Run a command and capture stdout
fn capture_command(cmd: &str, args: &[&str]) -> Result<String> {
    let output = std::process::Command::new(cmd)
        .args(args)
        .output()
        .with_context(|| format!("Failed to run: {} {}", cmd, args.join(" ")))?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Detect available AUR helper
fn detect_aur_helper() -> Option<String> {
    for helper in &["paru", "yay"] {
        if which::which(helper).is_ok() {
            return Some(helper.to_string());
        }
    }
    None
}

/// Recursively copy a directory
fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<()> {
    if !dest.exists() {
        fs::create_dir_all(dest)?;
    }
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dest_path = dest.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &dest_path)?;
        }
    }
    Ok(())
}

/// Count files in a directory recursively
fn count_files(dir: &Path) -> u32 {
    let mut count = 0u32;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                count += 1;
            } else if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                count += count_files(&entry.path());
            }
        }
    }
    count
}

/// Calculate total size of a directory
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
