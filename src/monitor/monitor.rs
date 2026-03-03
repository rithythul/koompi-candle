//! Real-time system monitoring module for koompi.
//!
//! Provides live-updating views of CPU, memory, disk I/O, network,
//! and per-process resource usage — all rendered in the terminal.

use anyhow::Result;
use colored::Colorize;
use sysinfo::System;
use std::io::{self, Write};
use std::time::Duration;

use crate::utils::output;

/// Default refresh interval in milliseconds
const DEFAULT_INTERVAL_MS: u64 = 1000;

// ─── Live Dashboard ─────────────────────────────────────────────────────────

/// Show a live system dashboard (CPU + memory + top processes)
pub async fn dashboard(interval: Option<u64>, count: Option<u32>) -> Result<()> {
    let interval_ms = interval.unwrap_or(DEFAULT_INTERVAL_MS);
    let sleep_dur = Duration::from_millis(interval_ms);

    let mut sys = System::new_all();
    sys.refresh_all();

    // Initial pause to collect deltas
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut iteration = 0u32;
    loop {
        sys.refresh_all();

        // Clear screen
        print!("\x1b[2J\x1b[H");

        println!(
            "{}  —  refreshing every {}s  (press Ctrl-C to exit)",
            "koompi monitor".cyan().bold(),
            interval_ms as f64 / 1000.0
        );
        println!();

        // CPU overview
        render_cpu_overview(&sys);

        // Memory overview
        println!();
        render_memory_overview(&sys);

        // Top processes
        println!();
        render_top_processes(&sys, 10);

        io::stdout().flush()?;

        iteration += 1;
        if let Some(max) = count {
            if iteration >= max {
                break;
            }
        }

        tokio::time::sleep(sleep_dur).await;
    }

    Ok(())
}

// ─── CPU Monitor ────────────────────────────────────────────────────────────

/// Show per-core CPU utilization
pub async fn cpu_monitor(interval: Option<u64>, count: Option<u32>) -> Result<()> {
    let interval_ms = interval.unwrap_or(DEFAULT_INTERVAL_MS);
    let sleep_dur = Duration::from_millis(interval_ms);

    let mut sys = System::new_all();
    sys.refresh_all();
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut iteration = 0u32;
    loop {
        sys.refresh_all();

        print!("\x1b[2J\x1b[H");
        println!(
            "{}  (Ctrl-C to exit)",
            "koompi monitor cpu".cyan().bold()
        );
        println!();

        render_cpu_overview(&sys);

        // Per-core bars
        println!();
        println!("{}", "Per-Core Usage:".bold());
        for (i, cpu) in sys.cpus().iter().enumerate() {
            let usage = cpu.cpu_usage();
            print!("  Core {:>2}: ", i);
            render_bar(usage as f64, 30);
            println!(" {:>5.1}%", usage);
        }

        io::stdout().flush()?;

        iteration += 1;
        if let Some(max) = count {
            if iteration >= max {
                break;
            }
        }

        tokio::time::sleep(sleep_dur).await;
    }

    Ok(())
}

// ─── Memory Monitor ─────────────────────────────────────────────────────────

/// Show live memory and swap usage
pub async fn memory_monitor(interval: Option<u64>, count: Option<u32>) -> Result<()> {
    let interval_ms = interval.unwrap_or(DEFAULT_INTERVAL_MS);
    let sleep_dur = Duration::from_millis(interval_ms);

    let mut sys = System::new_all();

    let mut iteration = 0u32;
    loop {
        sys.refresh_all();

        print!("\x1b[2J\x1b[H");
        println!(
            "{}  (Ctrl-C to exit)",
            "koompi monitor mem".cyan().bold()
        );
        println!();

        render_memory_overview(&sys);

        // Swap details
        let total_swap = sys.total_swap();
        if total_swap > 0 {
            println!();
            let used_swap = sys.used_swap();
            let swap_pct = used_swap as f64 / total_swap as f64 * 100.0;
            println!("{}", "Swap:".bold());
            println!(
                "  Total: {}   Used: {}   Free: {}",
                output::format_bytes(total_swap).cyan(),
                output::format_bytes(used_swap).yellow(),
                output::format_bytes(total_swap - used_swap).green(),
            );
            print!("  ");
            render_bar(swap_pct, 50);
            println!(" {:.1}%", swap_pct);
        }

        // Top memory consumers
        println!();
        render_top_by_memory(&sys, 10);

        io::stdout().flush()?;

        iteration += 1;
        if let Some(max) = count {
            if iteration >= max {
                break;
            }
        }

        tokio::time::sleep(sleep_dur).await;
    }

    Ok(())
}

// ─── Process Monitor ────────────────────────────────────────────────────────

/// Show top processes sorted by CPU or memory usage
pub async fn process_monitor(
    sort_by_mem: bool,
    limit: usize,
    interval: Option<u64>,
    count: Option<u32>,
) -> Result<()> {
    let interval_ms = interval.unwrap_or(DEFAULT_INTERVAL_MS);
    let sleep_dur = Duration::from_millis(interval_ms);

    let mut sys = System::new_all();
    sys.refresh_all();
    tokio::time::sleep(Duration::from_millis(500)).await;

    let sort_label = if sort_by_mem { "memory" } else { "CPU" };

    let mut iteration = 0u32;
    loop {
        sys.refresh_all();

        print!("\x1b[2J\x1b[H");
        println!(
            "{}  sorted by {} — top {} (Ctrl-C to exit)",
            "koompi monitor proc".cyan().bold(),
            sort_label.yellow(),
            limit
        );
        println!();

        if sort_by_mem {
            render_top_by_memory(&sys, limit);
        } else {
            render_top_processes(&sys, limit);
        }

        io::stdout().flush()?;

        iteration += 1;
        if let Some(max) = count {
            if iteration >= max {
                break;
            }
        }

        tokio::time::sleep(sleep_dur).await;
    }

    Ok(())
}

// ─── I/O Monitor ────────────────────────────────────────────────────────────

/// Show disk I/O statistics
pub async fn io_monitor(interval: Option<u64>, count: Option<u32>) -> Result<()> {
    let interval_ms = interval.unwrap_or(DEFAULT_INTERVAL_MS);
    let sleep_dur = Duration::from_millis(interval_ms);

    let mut prev_stats = read_diskstats()?;
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut iteration = 0u32;
    loop {
        let curr_stats = read_diskstats()?;

        print!("\x1b[2J\x1b[H");
        println!(
            "{}  (Ctrl-C to exit)",
            "koompi monitor io".cyan().bold()
        );
        println!();

        println!(
            "  {:<12} {:>12} {:>12} {:>12} {:>12}",
            "Device".bold(),
            "Read/s".bold(),
            "Write/s".bold(),
            "Read MB/s".bold(),
            "Write MB/s".bold(),
        );
        output::separator();

        let elapsed_s = interval_ms as f64 / 1000.0;

        for (dev, curr) in &curr_stats {
            if let Some(prev) = prev_stats.get(dev) {
                let reads_per_s = (curr.reads.saturating_sub(prev.reads)) as f64 / elapsed_s;
                let writes_per_s = (curr.writes.saturating_sub(prev.writes)) as f64 / elapsed_s;
                let read_bytes_per_s =
                    (curr.read_sectors.saturating_sub(prev.read_sectors)) as f64 * 512.0
                        / elapsed_s;
                let write_bytes_per_s =
                    (curr.write_sectors.saturating_sub(prev.write_sectors)) as f64 * 512.0
                        / elapsed_s;

                // Only show active block devices (skip zero-activity partitions)
                if reads_per_s > 0.0 || writes_per_s > 0.0 || dev.starts_with("sd") || dev.starts_with("nvme") || dev.starts_with("vd") {
                    println!(
                        "  {:<12} {:>12.0} {:>12.0} {:>11.2}M {:>11.2}M",
                        dev.cyan(),
                        reads_per_s,
                        writes_per_s,
                        read_bytes_per_s / (1024.0 * 1024.0),
                        write_bytes_per_s / (1024.0 * 1024.0),
                    );
                }
            }
        }

        io::stdout().flush()?;

        prev_stats = curr_stats;

        iteration += 1;
        if let Some(max) = count {
            if iteration >= max {
                break;
            }
        }

        tokio::time::sleep(sleep_dur).await;
    }

    Ok(())
}

// ─── Rendering Helpers ──────────────────────────────────────────────────────

fn render_cpu_overview(sys: &System) {
    let cpus = sys.cpus();
    let avg: f32 = if cpus.is_empty() {
        0.0
    } else {
        cpus.iter().map(|c| c.cpu_usage()).sum::<f32>() / cpus.len() as f32
    };

    println!("{}", "CPU:".bold());
    print!("  Average: ");
    render_bar(avg as f64, 40);
    println!(" {:>5.1}% ({} cores)", avg, cpus.len());
}

fn render_memory_overview(sys: &System) {
    let total = sys.total_memory();
    let used = sys.used_memory();
    let pct = if total > 0 {
        used as f64 / total as f64 * 100.0
    } else {
        0.0
    };

    println!("{}", "Memory:".bold());
    print!("  RAM:  ");
    render_bar(pct, 40);
    println!(
        " {:.1}%  ({} / {})",
        pct,
        output::format_bytes(used),
        output::format_bytes(total)
    );
}

fn render_top_processes(sys: &System, limit: usize) {
    println!("{}", "Top Processes (by CPU):".bold());
    println!(
        "  {:<8} {:<25} {:>8} {:>10}",
        "PID".dimmed(),
        "Name".dimmed(),
        "CPU %".dimmed(),
        "Memory".dimmed()
    );

    let mut procs: Vec<_> = sys.processes().iter().collect();
    procs.sort_by(|a, b| {
        b.1.cpu_usage()
            .partial_cmp(&a.1.cpu_usage())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for (pid, proc_info) in procs.iter().take(limit) {
        let cpu = proc_info.cpu_usage();
        let mem = proc_info.memory();
        let name = proc_info.name();
        let name_display = if name.len() > 24 {
            format!("{}…", &name[..23])
        } else {
            name.to_string()
        };

        let cpu_colored = if cpu > 50.0 {
            format!("{:>7.1}%", cpu).red().to_string()
        } else if cpu > 10.0 {
            format!("{:>7.1}%", cpu).yellow().to_string()
        } else {
            format!("{:>7.1}%", cpu)
        };

        println!(
            "  {:<8} {:<25} {} {:>10}",
            pid.as_u32(),
            name_display,
            cpu_colored,
            output::format_bytes(mem)
        );
    }
}

fn render_top_by_memory(sys: &System, limit: usize) {
    println!("{}", "Top Processes (by Memory):".bold());
    println!(
        "  {:<8} {:<25} {:>10} {:>8}",
        "PID".dimmed(),
        "Name".dimmed(),
        "Memory".dimmed(),
        "CPU %".dimmed()
    );

    let mut procs: Vec<_> = sys.processes().iter().collect();
    procs.sort_by(|a, b| b.1.memory().cmp(&a.1.memory()));

    for (pid, proc_info) in procs.iter().take(limit) {
        let cpu = proc_info.cpu_usage();
        let mem = proc_info.memory();
        let name = proc_info.name();
        let name_display = if name.len() > 24 {
            format!("{}…", &name[..23])
        } else {
            name.to_string()
        };

        println!(
            "  {:<8} {:<25} {:>10} {:>7.1}%",
            pid.as_u32(),
            name_display,
            output::format_bytes(mem),
            cpu,
        );
    }
}

fn render_bar(percent: f64, width: usize) {
    let filled = ((percent / 100.0) * width as f64).round() as usize;
    let filled = filled.min(width);
    print!("[");
    for i in 0..width {
        if i < filled {
            if percent > 90.0 {
                print!("{}", "█".red());
            } else if percent > 70.0 {
                print!("{}", "█".yellow());
            } else {
                print!("{}", "█".green());
            }
        } else {
            print!("{}", "░".dimmed());
        }
    }
    print!("]");
}

// ─── Disk I/O Parsing ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct DiskStats {
    reads: u64,
    writes: u64,
    read_sectors: u64,
    write_sectors: u64,
}

fn read_diskstats() -> Result<std::collections::HashMap<String, DiskStats>> {
    let content = std::fs::read_to_string("/proc/diskstats")
        .unwrap_or_default();
    let mut map = std::collections::HashMap::new();

    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 14 {
            let name = parts[2].to_string();
            // Skip partitions (only show whole devices and nvme namespaces)
            let is_device = name.starts_with("sd")
                || name.starts_with("nvme")
                || name.starts_with("vd")
                || name.starts_with("mmcblk");
            if !is_device {
                continue;
            }

            let reads = parts[3].parse().unwrap_or(0);
            let read_sectors = parts[5].parse().unwrap_or(0);
            let writes = parts[7].parse().unwrap_or(0);
            let write_sectors = parts[9].parse().unwrap_or(0);

            map.insert(
                name,
                DiskStats {
                    reads,
                    writes,
                    read_sectors,
                    write_sectors,
                },
            );
        }
    }

    Ok(map)
}
