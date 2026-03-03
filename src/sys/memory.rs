use anyhow::Result;
use colored::Colorize;
use sysinfo::System;

use crate::utils::output;

/// Analyze memory usage
pub async fn analyze_memory() -> Result<()> {
    let mut sys = System::new_all();
    sys.refresh_all();

    output::header("Memory Analysis");

    // Overall memory
    let total = sys.total_memory();
    let used = sys.used_memory();
    let free = total - used;
    let pct = used as f64 / total as f64 * 100.0;

    println!("{}", "Physical Memory:".bold());
    output::kv("Total", &output::format_bytes(total));
    output::kv("Used", &output::format_bytes(used));
    output::kv("Free", &output::format_bytes(free));
    output::kv_colored("Usage", &format!("{:.1}%", pct), pct < 80.0);

    // Memory bar
    print!("  [");
    let bar_width = 40;
    let filled = (pct / 100.0 * bar_width as f64) as usize;
    for i in 0..bar_width {
        if i < filled {
            if pct > 90.0 {
                print!("{}", "█".red());
            } else if pct > 75.0 {
                print!("{}", "█".yellow());
            } else {
                print!("{}", "█".green());
            }
        } else {
            print!("{}", "░".dimmed());
        }
    }
    println!("]");

    // Swap
    let total_swap = sys.total_swap();
    if total_swap > 0 {
        println!();
        println!("{}", "Swap:".bold());
        let used_swap = sys.used_swap();
        let free_swap = total_swap - used_swap;
        let swap_pct = used_swap as f64 / total_swap as f64 * 100.0;

        output::kv("Total", &output::format_bytes(total_swap));
        output::kv("Used", &output::format_bytes(used_swap));
        output::kv("Free", &output::format_bytes(free_swap));
        output::kv_colored("Usage", &format!("{:.1}%", swap_pct), swap_pct < 50.0);
    } else {
        println!();
        output::warning("No swap configured");
    }

    // Top processes by memory
    println!();
    println!("{}", "Top Memory Consumers:".bold());
    sys.refresh_all();

    let mut processes: Vec<_> = sys.processes().values().collect();
    processes.sort_by(|a, b| b.memory().cmp(&a.memory()));

    println!(
        "  {:<30} {:>12} {:>8}",
        "Process".underline(),
        "Memory".underline(),
        "PID".underline()
    );
    for proc in processes.iter().take(10) {
        println!(
            "  {:<30} {:>12} {:>8}",
            proc.name(),
            output::format_bytes(proc.memory()),
            proc.pid()
        );
    }

    // AI inference capability assessment
    println!();
    println!("{}", "AI Inference Capability:".bold());
    let available_gb = free as f64 / (1024.0 * 1024.0 * 1024.0);
    if available_gb > 16.0 {
        println!(
            "  {} Can run 13B quantized models ({:.1} GB available)",
            "●".green(),
            available_gb
        );
    } else if available_gb > 8.0 {
        println!(
            "  {} Can run 7B quantized models ({:.1} GB available)",
            "●".green(),
            available_gb
        );
    } else if available_gb > 4.0 {
        println!(
            "  {} Can run 3B quantized models ({:.1} GB available)",
            "●".yellow(),
            available_gb
        );
    } else {
        println!(
            "  {} Limited AI capability ({:.1} GB available). Close other applications.",
            "●".red(),
            available_gb
        );
    }

    Ok(())
}
