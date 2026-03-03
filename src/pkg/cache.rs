use anyhow::Result;

use crate::pkg::pacman;

/// Clean package cache
pub fn clean_cache(aggressive: bool) -> Result<()> {
    if aggressive {
        pacman::run_pacman_sudo(&["-Scc"])?;
    } else {
        pacman::run_pacman_sudo(&["-Sc"])?;
    }
    Ok(())
}

/// Get cache directory size info
pub fn cache_info() -> Result<String> {
    let output = std::process::Command::new("du")
        .args(["-sh", "/var/cache/pacman/pkg/"])
        .output()?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
