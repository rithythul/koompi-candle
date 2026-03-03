use anyhow::Result;
use colored::Colorize;
use sysinfo::System;

use crate::utils::output;

/// Run a comprehensive system health check
pub async fn check_health() -> Result<()> {
    output::header("System Health Check");

    let mut all_good = true;

    // 1. Check disk space
    check_disk_space(&mut all_good)?;

    // 2. Check memory
    check_memory(&mut all_good);

    // 3. Check pacman database
    check_pacman_db(&mut all_good);

    // 4. Check for failed systemd services
    check_systemd_services(&mut all_good);

    // 5. Check for orphan packages
    check_orphans(&mut all_good);

    // 6. Check pacman keyring
    check_keyring(&mut all_good);

    output::separator();
    if all_good {
        output::success("All health checks passed!");
    } else {
        output::warning("Some health checks need attention. See above for details.");
    }

    Ok(())
}

fn check_disk_space(all_good: &mut bool) -> Result<()> {
    let output_str = std::process::Command::new("df")
        .args(["-h", "/"])
        .output()?;
    let stdout = String::from_utf8_lossy(&output_str.stdout);

    if let Some(line) = stdout.lines().nth(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5 {
            let usage = parts[4].trim_end_matches('%');
            if let Ok(pct) = usage.parse::<u32>() {
                if pct > 90 {
                    println!("  {} Disk usage: {}% (critical!)", "✗".red(), pct);
                    *all_good = false;
                } else if pct > 75 {
                    println!("  {} Disk usage: {}% (warning)", "⚠".yellow(), pct);
                } else {
                    println!("  {} Disk usage: {}%", "✓".green(), pct);
                }
            }
        }
    }
    Ok(())
}

fn check_memory(all_good: &mut bool) {
    let mut sys = System::new_all();
    sys.refresh_all();

    let total = sys.total_memory();
    let used = sys.used_memory();
    let pct = (used as f64 / total as f64 * 100.0) as u32;

    if pct > 90 {
        println!(
            "  {} Memory usage: {}% ({} / {})",
            "✗".red(),
            pct,
            output::format_bytes(used),
            output::format_bytes(total)
        );
        *all_good = false;
    } else if pct > 75 {
        println!(
            "  {} Memory usage: {}% ({} / {})",
            "⚠".yellow(),
            pct,
            output::format_bytes(used),
            output::format_bytes(total)
        );
    } else {
        println!(
            "  {} Memory usage: {}% ({} / {})",
            "✓".green(),
            pct,
            output::format_bytes(used),
            output::format_bytes(total)
        );
    }
}

fn check_pacman_db(all_good: &mut bool) {
    match std::process::Command::new("pacman")
        .args(["-Dk"])
        .output()
    {
        Ok(output) if output.status.success() => {
            println!("  {} Pacman database: OK", "✓".green());
        }
        _ => {
            println!("  {} Pacman database: issues detected", "⚠".yellow());
            *all_good = false;
        }
    }
}

fn check_systemd_services(all_good: &mut bool) {
    match std::process::Command::new("systemctl")
        .args(["--failed", "--no-legend"])
        .output()
    {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let failed_count = stdout.lines().count();
            if failed_count > 0 {
                println!(
                    "  {} Failed systemd services: {}",
                    "✗".red(),
                    failed_count
                );
                for line in stdout.lines().take(5) {
                    println!("    {}", line.dimmed());
                }
                *all_good = false;
            } else {
                println!("  {} Systemd services: all running", "✓".green());
            }
        }
        Err(_) => {
            println!("  {} Could not check systemd services", "⚠".yellow());
        }
    }
}

fn check_orphans(all_good: &mut bool) {
    match crate::pkg::pacman::list_orphans() {
        Ok(orphans) if !orphans.is_empty() => {
            println!(
                "  {} Orphan packages: {} found",
                "⚠".yellow(),
                orphans.len()
            );
            *all_good = false;
        }
        _ => {
            println!("  {} No orphan packages", "✓".green());
        }
    }
}

fn check_keyring(_all_good: &mut bool) {
    match std::process::Command::new("pacman-key")
        .args(["--list-keys"])
        .output()
    {
        Ok(output) if output.status.success() => {
            println!("  {} Pacman keyring: OK", "✓".green());
        }
        _ => {
            println!("  {} Pacman keyring: could not verify", "⚠".yellow());
        }
    }
}
