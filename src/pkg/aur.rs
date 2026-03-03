use anyhow::{Context, Result};
use std::process::Command;
use tracing::debug;
use which::which;

/// Detected AUR helper
#[derive(Debug, Clone)]
pub enum AurHelper {
    Paru,
    Yay,
    None,
}

impl std::fmt::Display for AurHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AurHelper::Paru => write!(f, "paru"),
            AurHelper::Yay => write!(f, "yay"),
            AurHelper::None => write!(f, "none"),
        }
    }
}

/// Detect the available AUR helper (prefers paru over yay)
pub fn detect_aur_helper() -> AurHelper {
    if which("paru").is_ok() {
        AurHelper::Paru
    } else if which("yay").is_ok() {
        AurHelper::Yay
    } else {
        AurHelper::None
    }
}

/// Get the AUR helper command name
fn helper_cmd(helper: &AurHelper) -> Result<&str> {
    match helper {
        AurHelper::Paru => Ok("paru"),
        AurHelper::Yay => Ok("yay"),
        AurHelper::None => {
            anyhow::bail!(
                "No AUR helper found. Install paru or yay:\n  \
                 sudo pacman -S --needed base-devel\n  \
                 git clone https://aur.archlinux.org/paru.git\n  \
                 cd paru && makepkg -si"
            );
        }
    }
}

/// Install packages from AUR
pub fn install_aur(packages: &[String]) -> Result<()> {
    let helper = detect_aur_helper();
    let cmd = helper_cmd(&helper)?;
    debug!("Using AUR helper: {}", cmd);

    let mut args = vec!["-S"];
    for pkg in packages {
        args.push(pkg.as_str());
    }

    let status = Command::new(cmd)
        .args(&args)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .with_context(|| format!("Failed to execute {cmd}"))?;

    if !status.success() {
        anyhow::bail!("{cmd} exited with status: {status}");
    }

    Ok(())
}

/// Search AUR packages
pub fn search_aur(query: &str) -> Result<String> {
    let helper = detect_aur_helper();
    let cmd = helper_cmd(&helper)?;

    let output = Command::new(cmd)
        .args(["-Ss", query])
        .output()
        .with_context(|| format!("Failed to execute {cmd}"))?;

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Update AUR packages
pub fn update_aur() -> Result<()> {
    let helper = detect_aur_helper();
    let cmd = helper_cmd(&helper)?;

    let status = Command::new(cmd)
        .args(["-Syu"])
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .with_context(|| format!("Failed to execute {cmd}"))?;

    if !status.success() {
        anyhow::bail!("{cmd} exited with status: {status}");
    }

    Ok(())
}
