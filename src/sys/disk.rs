use anyhow::Result;
use colored::Colorize;

use crate::utils::output;

/// Analyze disk usage
pub async fn analyze_disk() -> Result<()> {
    output::header("Disk Usage Analysis");

    // Overall disk usage
    let df_output = std::process::Command::new("df")
        .args(["-h", "--type=ext4", "--type=btrfs", "--type=xfs", "--type=f2fs"])
        .output()?;
    let stdout = String::from_utf8_lossy(&df_output.stdout);

    println!("{}", "Filesystem Usage:".bold());
    for line in stdout.lines() {
        println!("  {}", line);
    }

    // Pacman cache size
    output::separator();
    println!("{}", "Package Cache:".bold());
    match std::process::Command::new("du")
        .args(["-sh", "/var/cache/pacman/pkg/"])
        .output()
    {
        Ok(output) => {
            let size = String::from_utf8_lossy(&output.stdout);
            let size_str = size.split_whitespace().next().unwrap_or("Unknown");
            println!("  Pacman cache: {}", size_str.cyan());
        }
        Err(_) => println!("  Pacman cache: {}", "Could not determine".dimmed()),
    }

    // Largest directories in /home
    output::separator();
    println!("{}", "Largest directories in /home:".bold());
    match std::process::Command::new("du")
        .args(["-h", "--max-depth=2", "--threshold=100M"])
        .arg(dirs::home_dir().unwrap_or_default())
        .output()
    {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut entries: Vec<&str> = stdout.lines().collect();
            entries.sort_by(|a, b| {
                // Rough comparison by size prefix
                b.cmp(a)
            });
            for entry in entries.iter().take(10) {
                println!("  {}", entry);
            }
        }
        Err(_) => println!("  {}", "Could not analyze home directory".dimmed()),
    }

    Ok(())
}
