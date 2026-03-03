use anyhow::Result;
use colored::Colorize;

use crate::pkg::{aur, pacman};
use crate::utils::output;

/// Install one or more packages
pub async fn install(packages: &[String], aur_mode: bool, verbose: bool) -> Result<()> {
    if packages.is_empty() {
        anyhow::bail!("No packages specified");
    }

    if aur_mode {
        output::info(&format!(
            "Installing from AUR: {}",
            packages.join(", ").cyan()
        ));
        aur::install_aur(packages)?;
    } else {
        output::info(&format!(
            "Installing: {}",
            packages.join(", ").cyan()
        ));

        let mut args = vec!["-S"];
        if verbose {
            args.push("--verbose");
        }
        for pkg in packages {
            args.push(pkg.as_str());
        }
        pacman::run_pacman_sudo(&args)?;
    }

    output::success("Installation complete");
    Ok(())
}

/// Remove one or more packages
pub async fn remove(packages: &[String], with_deps: bool, purge: bool) -> Result<()> {
    if packages.is_empty() {
        anyhow::bail!("No packages specified");
    }

    // Safety check for critical packages
    for pkg in packages {
        if crate::pkg::safety::is_critical(pkg) {
            output::warning(&format!(
                "Package '{}' is critical! Removing it may break your system.",
                pkg.red().bold()
            ));
            let confirm = dialoguer::Confirm::new()
                .with_prompt("Are you sure you want to continue?")
                .default(false)
                .interact()?;
            if !confirm {
                output::info("Operation cancelled");
                return Ok(());
            }
        }
    }

    let mut args = Vec::new();
    if with_deps && purge {
        args.push("-Rns");
    } else if with_deps {
        args.push("-Rns");
    } else if purge {
        args.push("-Rn");
    } else {
        args.push("-R");
    }

    for pkg in packages {
        args.push(pkg.as_str());
    }

    output::info(&format!(
        "Removing: {}",
        packages.join(", ").cyan()
    ));
    pacman::run_pacman_sudo(&args)?;
    output::success("Removal complete");
    Ok(())
}

/// Update system or specific packages
pub async fn update(packages: Option<&[String]>, aur_mode: bool, dry_run: bool) -> Result<()> {
    if aur_mode {
        output::info("Updating system including AUR packages...");
        aur::update_aur()?;
    } else if let Some(pkgs) = packages {
        if pkgs.is_empty() {
            // Full system update
            if dry_run {
                output::info("Dry run: checking for updates...");
                let result = pacman::run_pacman(&["-Qu"])?;
                if result.is_empty() {
                    output::success("System is up to date!");
                } else {
                    println!("{}", result);
                }
            } else {
                output::info("Updating system...");
                pacman::run_pacman_sudo(&["-Syu"])?;
                output::success("System updated");
            }
        } else {
            // Update specific packages
            output::info(&format!(
                "Updating: {}",
                pkgs.join(", ").cyan()
            ));
            let mut args = vec!["-S"];
            for pkg in pkgs {
                args.push(pkg.as_str());
            }
            pacman::run_pacman_sudo(&args)?;
            output::success("Packages updated");
        }
    } else {
        // Full system update
        if dry_run {
            output::info("Dry run: checking for updates...");
            let result = pacman::run_pacman(&["-Qu"]);
            match result {
                Ok(r) if r.is_empty() => output::success("System is up to date!"),
                Ok(r) => println!("{}", r),
                Err(_) => output::success("System is up to date!"),
            }
        } else {
            output::info("Updating system...");
            pacman::run_pacman_sudo(&["-Syu"])?;
            output::success("System updated");
        }
    }
    Ok(())
}

/// Search for packages
pub async fn search(query: &str, aur_only: bool, all: bool, _verbose: bool) -> Result<()> {
    if aur_only {
        output::info(&format!("Searching AUR for: {}", query.cyan()));
        let result = aur::search_aur(query)?;
        if result.is_empty() {
            output::warning("No packages found in AUR");
        } else {
            println!("{}", result);
        }
    } else if all {
        // Search both repos and AUR
        output::info(&format!("Searching all sources for: {}", query.cyan()));

        output::header("Official Repositories");
        match pacman::search_repos(query) {
            Ok(result) if !result.is_empty() => println!("{}", result),
            _ => output::warning("No packages found in official repos"),
        }

        let aur_helper = aur::detect_aur_helper();
        if !matches!(aur_helper, aur::AurHelper::None) {
            output::header("AUR");
            match aur::search_aur(query) {
                Ok(result) if !result.is_empty() => println!("{}", result),
                _ => output::warning("No packages found in AUR"),
            }
        }
    } else {
        output::info(&format!("Searching for: {}", query.cyan()));
        let result = pacman::search_repos(query)?;
        if result.is_empty() {
            output::warning("No packages found");
        } else {
            println!("{}", result);
        }
    }
    Ok(())
}

/// Show package information
pub async fn info(package: &str, installed: bool, deps: bool) -> Result<()> {
    if installed {
        let result = pacman::installed_info(package)?;
        println!("{}", result);
    } else {
        let result = pacman::package_info(package)?;
        println!("{}", result);
    }

    if deps {
        output::header("Dependencies");
        let dep_info = pacman::run_pacman(&["-Si", package])?;
        for line in dep_info.lines() {
            if line.starts_with("Depends On") || line.starts_with("Optional Deps") {
                println!("{}", line);
            }
        }
    }

    Ok(())
}

/// Clean package cache
pub async fn clean(aggressive: bool, dry_run: bool) -> Result<()> {
    if dry_run {
        output::info("Dry run: showing what would be cleaned...");
        let result = pacman::run_pacman(&["-Sc", "--print"])?;
        println!("{}", result);
    } else if aggressive {
        output::warning("Aggressive clean: removing all cached packages except installed versions");
        pacman::run_pacman_sudo(&["-Scc"])?;
        output::success("Cache cleaned aggressively");
    } else {
        output::info("Cleaning package cache...");
        pacman::run_pacman_sudo(&["-Sc"])?;
        output::success("Cache cleaned");
    }
    Ok(())
}

/// List installed packages
pub async fn list(
    verbose: bool,
    explicit: bool,
    _size: bool,
    export: Option<&str>,
) -> Result<()> {
    let packages = if explicit {
        pacman::list_explicit()?
    } else {
        pacman::list_installed()?
    };

    if let Some(path) = export {
        let content: String = packages
            .iter()
            .map(|(name, version)| format!("{name} {version}"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(path, &content)?;
        output::success(&format!("Exported {} packages to {}", packages.len(), path));
        return Ok(());
    }

    if verbose {
        for (name, version) in &packages {
            println!("{} {}", name.cyan(), version.dimmed());
        }
    } else {
        for (name, _) in &packages {
            println!("{}", name);
        }
    }

    output::info(&format!("Total: {} packages", packages.len()));
    Ok(())
}

/// Find/remove orphan packages
pub async fn orphan(remove: bool, confirm: bool) -> Result<()> {
    let orphans = pacman::list_orphans()?;

    if orphans.is_empty() {
        output::success("No orphan packages found");
        return Ok(());
    }

    output::info(&format!("Found {} orphan package(s):", orphans.len()));
    for pkg in &orphans {
        println!("  {}", pkg.yellow());
    }

    if remove {
        if confirm {
            let proceed = dialoguer::Confirm::new()
                .with_prompt("Remove all orphan packages?")
                .default(false)
                .interact()?;
            if !proceed {
                output::info("Operation cancelled");
                return Ok(());
            }
        }

        let pkg_refs: Vec<&str> = orphans.iter().map(|s| s.as_str()).collect();
        let mut args = vec!["-Rns"];
        args.extend(pkg_refs);
        pacman::run_pacman_sudo(&args)?;
        output::success("Orphan packages removed");
    }

    Ok(())
}
