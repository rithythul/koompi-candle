use anyhow::{Context, Result};
use std::process::Command;
use tracing::debug;

/// Execute a pacman command and return its output
pub fn run_pacman(args: &[&str]) -> Result<String> {
    debug!("Running: pacman {}", args.join(" "));

    let output = Command::new("pacman")
        .args(args)
        .output()
        .with_context(|| "Failed to execute pacman. Is pacman installed?")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        if !stderr.is_empty() {
            anyhow::bail!("pacman error: {}", stderr.trim());
        }
        anyhow::bail!("pacman exited with status: {}", output.status);
    }

    Ok(stdout)
}

/// Execute a pacman command with sudo
pub fn run_pacman_sudo(args: &[&str]) -> Result<String> {
    debug!("Running: sudo pacman {}", args.join(" "));

    let output = Command::new("sudo")
        .arg("pacman")
        .args(args)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .with_context(|| "Failed to execute sudo pacman")?;

    if !output.success() {
        anyhow::bail!("pacman exited with status: {}", output);
    }

    Ok(String::new())
}

/// Execute a pacman command with sudo and capture output
pub fn run_pacman_sudo_capture(args: &[&str]) -> Result<String> {
    debug!("Running: sudo pacman {}", args.join(" "));

    let output = Command::new("sudo")
        .arg("pacman")
        .args(args)
        .output()
        .with_context(|| "Failed to execute sudo pacman")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        if !stderr.is_empty() {
            anyhow::bail!("pacman error: {}", stderr.trim());
        }
        anyhow::bail!("pacman exited with status: {}", output.status);
    }

    Ok(stdout)
}

/// Check if a package is installed
pub fn is_installed(package: &str) -> bool {
    Command::new("pacman")
        .args(["-Q", package])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Get list of installed packages
pub fn list_installed() -> Result<Vec<(String, String)>> {
    let output = run_pacman(&["-Q"])?;
    let packages: Vec<(String, String)> = output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(2, ' ');
            let name = parts.next()?.to_string();
            let version = parts.next().unwrap_or("").to_string();
            Some((name, version))
        })
        .collect();
    Ok(packages)
}

/// Get list of explicitly installed packages
pub fn list_explicit() -> Result<Vec<(String, String)>> {
    let output = run_pacman(&["-Qe"])?;
    let packages: Vec<(String, String)> = output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(2, ' ');
            let name = parts.next()?.to_string();
            let version = parts.next().unwrap_or("").to_string();
            Some((name, version))
        })
        .collect();
    Ok(packages)
}

/// Get orphan packages
pub fn list_orphans() -> Result<Vec<String>> {
    let output = run_pacman(&["-Qdt"]);
    match output {
        Ok(out) => {
            let orphans: Vec<String> = out
                .lines()
                .filter_map(|line| {
                    let name = line.split_whitespace().next()?;
                    Some(name.to_string())
                })
                .collect();
            Ok(orphans)
        }
        Err(_) => Ok(Vec::new()), // No orphans
    }
}

/// Search for packages in repositories
pub fn search_repos(query: &str) -> Result<String> {
    run_pacman(&["-Ss", query])
}

/// Get package info from repositories
pub fn package_info(package: &str) -> Result<String> {
    run_pacman(&["-Si", package])
}

/// Get installed package info
pub fn installed_info(package: &str) -> Result<String> {
    run_pacman(&["-Qi", package])
}
