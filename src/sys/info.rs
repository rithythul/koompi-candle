use anyhow::Result;
use colored::Colorize;
use sysinfo::System;

use crate::utils::output;

/// Show comprehensive system information
pub async fn show_system_info() -> Result<()> {
    let mut sys = System::new_all();
    sys.refresh_all();

    output::banner();
    output::header("System Information");

    // OS info
    output::kv("OS", &format!(
        "{} {}",
        System::name().unwrap_or_else(|| "Unknown".into()),
        System::os_version().unwrap_or_else(|| "".into()),
    ));
    output::kv("Kernel", &System::kernel_version().unwrap_or_else(|| "Unknown".into()));
    output::kv("Hostname", &System::host_name().unwrap_or_else(|| "Unknown".into()));

    // CPU info
    output::header("CPU");
    let cpus = sys.cpus();
    if let Some(cpu) = cpus.first() {
        output::kv("Model", cpu.brand());
        output::kv("Cores", &cpus.len().to_string());
        output::kv("Frequency", &format!("{} MHz", cpu.frequency()));
    }

    // Memory info
    output::header("Memory");
    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let free_mem = total_mem - used_mem;
    output::kv("Total", &output::format_bytes(total_mem));
    output::kv("Used", &output::format_bytes(used_mem));
    output::kv("Free", &output::format_bytes(free_mem));
    let usage_pct = (used_mem as f64 / total_mem as f64 * 100.0) as u64;
    output::kv_colored("Usage", &format!("{}%", usage_pct), usage_pct < 80);

    // Swap info
    let total_swap = sys.total_swap();
    if total_swap > 0 {
        output::header("Swap");
        let used_swap = sys.used_swap();
        output::kv("Total", &output::format_bytes(total_swap));
        output::kv("Used", &output::format_bytes(used_swap));
    }

    // GPU detection
    output::header("GPU");
    match detect_gpu() {
        Some(gpu_info) => output::kv("GPU", &gpu_info),
        None => output::kv("GPU", "Not detected"),
    }

    Ok(())
}

/// Show system optimization tips
pub async fn show_optimization_tips() -> Result<()> {
    let mut sys = System::new_all();
    sys.refresh_all();

    output::header("Optimization Tips");

    // Memory check
    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let usage_pct = used_mem as f64 / total_mem as f64 * 100.0;

    if usage_pct > 80.0 {
        println!(
            "  {} Memory usage is high ({:.0}%). Consider closing unused applications.",
            "●".yellow(),
            usage_pct
        );
    } else {
        println!(
            "  {} Memory usage is healthy ({:.0}%)",
            "●".green(),
            usage_pct
        );
    }

    // Swap check
    let total_swap = sys.total_swap();
    if total_swap == 0 {
        println!(
            "  {} No swap configured. Consider adding swap for stability.",
            "●".yellow()
        );
    }

    // Package cache check
    println!(
        "  {} Run '{}' to free disk space from package cache.",
        "●".blue(),
        "koompi pkg clean".cyan()
    );

    // Orphan check
    println!(
        "  {} Run '{}' to find unused packages.",
        "●".blue(),
        "koompi pkg orphan".cyan()
    );

    // AI tips
    if total_mem > 8 * 1024 * 1024 * 1024 {
        println!(
            "  {} You have enough RAM ({}) to run 3B-7B quantized models.",
            "●".green(),
            output::format_bytes(total_mem).green()
        );
    } else {
        println!(
            "  {} Limited RAM ({}). Consider Q4 quantized models for AI inference.",
            "●".yellow(),
            output::format_bytes(total_mem).yellow()
        );
    }

    Ok(())
}

/// Detect GPU information
fn detect_gpu() -> Option<String> {
    let output = std::process::Command::new("lspci")
        .output()
        .ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if line.contains("VGA") || line.contains("3D") || line.contains("Display") {
            // Extract the device name part
            if let Some(idx) = line.find(": ") {
                return Some(line[idx + 2..].to_string());
            }
        }
    }
    None
}
