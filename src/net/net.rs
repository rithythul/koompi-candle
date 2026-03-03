//! Network diagnostics module for koompi.
//!
//! Provides tools for inspecting network interfaces, open ports,
//! DNS lookups, connectivity tests, and bandwidth measurement.

use anyhow::{Context, Result};
use colored::Colorize;
use std::net::ToSocketAddrs;
use std::process::Command;
use std::time::Instant;

use crate::utils::output;

// ─── Network Status ─────────────────────────────────────────────────────────

/// Display network interface status
pub async fn show_status() -> Result<()> {
    output::header("Network Interfaces");

    let interfaces = parse_ip_addr()?;

    for iface in &interfaces {
        let state_colored = if iface.state == "UP" {
            iface.state.green().to_string()
        } else {
            iface.state.red().to_string()
        };

        println!("  {} {} [{}]", "●".cyan(), iface.name.bold(), state_colored);

        if let Some(ref mac) = iface.mac {
            println!("    MAC:  {}", mac.dimmed());
        }
        for addr in &iface.addresses {
            let label = if addr.contains(':') { "IPv6" } else { "IPv4" };
            println!("    {}:  {}", label, addr.cyan());
        }
        if let Some(ref mtu) = iface.mtu {
            println!("    MTU:  {}", mtu);
        }
        println!();
    }

    // Default gateway
    if let Ok(gateway) = get_default_gateway() {
        output::kv("Default gateway", &gateway);
    }

    // DNS servers
    if let Ok(dns) = get_dns_servers() {
        for (i, server) in dns.iter().enumerate() {
            if i == 0 {
                output::kv("DNS servers", server);
            } else {
                output::kv("", server);
            }
        }
    }

    Ok(())
}

// ─── Connectivity / Ping ────────────────────────────────────────────────────

/// Ping a host and display results
pub async fn ping_host(host: &str, count: u32) -> Result<()> {
    output::header(&format!("Ping: {}", host));

    let output_res = Command::new("ping")
        .args(["-c", &count.to_string(), "-W", "3", host])
        .output()
        .context("Failed to run ping. Is iputils installed?")?;

    let stdout = String::from_utf8_lossy(&output_res.stdout);
    let stderr = String::from_utf8_lossy(&output_res.stderr);

    if output_res.status.success() {
        // Show each ping line
        for line in stdout.lines() {
            if line.contains("bytes from") {
                // Extract time
                if let Some(time_part) = line.split("time=").nth(1) {
                    let time_str = time_part.trim();
                    println!("  {} {}", "●".green(), line.trim());
                    let _ = time_str; // used for colorization context
                }
            } else if line.contains("ping statistics") || line.contains("packets transmitted") {
                println!("  {}", line.trim());
            } else if line.contains("rtt min/avg/max") {
                println!("  {}", line.trim().cyan());
            }
        }
    } else {
        output::error(&format!("Ping failed: {}", stderr.trim()));
    }

    Ok(())
}

// ─── DNS Lookup ─────────────────────────────────────────────────────────────

/// Perform DNS resolution for a hostname
pub async fn dns_lookup(host: &str, verbose: bool) -> Result<()> {
    output::header(&format!("DNS Lookup: {}", host));

    // Rust standard library resolution
    let start = Instant::now();
    let port_host = format!("{}:80", host);
    match port_host.to_socket_addrs() {
        Ok(addrs) => {
            let elapsed = start.elapsed();
            let addrs: Vec<_> = addrs.collect();

            println!("  {} Resolved in {:.1}ms", "✓".green(), elapsed.as_secs_f64() * 1000.0);
            println!();

            for addr in &addrs {
                let ip = addr.ip();
                let kind = if ip.is_ipv4() { "A" } else { "AAAA" };
                println!("  {} {}: {}", kind.bold(), host, ip.to_string().cyan());
            }
        }
        Err(e) => {
            output::error(&format!("Resolution failed: {}", e));
        }
    }

    // Use `dig` or `drill` for verbose output
    if verbose {
        println!();
        let dig_tool = if which::which("dig").is_ok() {
            Some("dig")
        } else if which::which("drill").is_ok() {
            Some("drill")
        } else {
            None
        };

        if let Some(tool) = dig_tool {
            println!("{}", format!("Extended lookup via {}:", tool).bold());
            let out = Command::new(tool).arg(host).output()?;
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if !line.starts_with(';') && !line.is_empty() {
                    println!("  {}", line);
                }
            }
        }
    }

    Ok(())
}

// ─── Open Ports ─────────────────────────────────────────────────────────────

/// Show open/listening ports
pub async fn show_ports(all: bool) -> Result<()> {
    output::header("Open Ports");

    // Use ss (socket statistics)
    let args = if all {
        vec!["-tulnpa"]
    } else {
        vec!["-tulnp"]
    };

    let out = Command::new("ss")
        .args(&args)
        .output()
        .context("Failed to run ss. Is iproute2 installed?")?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();

    if lines.len() <= 1 {
        output::info("No listening ports found.");
        return Ok(());
    }

    // Print header
    if let Some(header_line) = lines.first() {
        println!("  {}", header_line.dimmed());
    }

    // Parse and display entries
    for line in lines.iter().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5 {
            let proto = parts[0];
            let local = parts[4];

            // Colorize based on protocol
            let proto_colored = match proto {
                "tcp" | "tcp6" => proto.green().to_string(),
                "udp" | "udp6" => proto.yellow().to_string(),
                _ => proto.to_string(),
            };

            // Try to extract process name
            let process = if parts.len() >= 7 {
                parts[6..].join(" ")
            } else {
                String::new()
            };

            println!(
                "  {:<8} {:<30} {}",
                proto_colored,
                local.cyan(),
                process.dimmed()
            );
        }
    }

    Ok(())
}

// ─── Speed Test ─────────────────────────────────────────────────────────────

/// Run a simple bandwidth speed test
pub async fn speed_test() -> Result<()> {
    output::header("Network Speed Test");

    // Download test using curl to measure throughput
    output::info("Testing download speed...");

    let test_urls = [
        ("Cloudflare", "https://speed.cloudflare.com/__down?bytes=10000000"),
        ("Google", "https://www.google.com/generate_204"),
    ];

    for (name, url) in &test_urls {
        let start = Instant::now();
        let out = Command::new("curl")
            .args([
                "-o", "/dev/null",
                "-s",
                "-w", "%{speed_download} %{time_total} %{size_download}",
                "--max-time", "10",
                "--connect-timeout", "5",
                url,
            ])
            .output();

        match out {
            Ok(output) if output.status.success() => {
                let elapsed = start.elapsed();
                let result = String::from_utf8_lossy(&output.stdout);
                let parts: Vec<&str> = result.split_whitespace().collect();

                if parts.len() >= 3 {
                    let speed_bps: f64 = parts[0].parse().unwrap_or(0.0);
                    let time_total: f64 = parts[1].parse().unwrap_or(0.0);
                    let size: f64 = parts[2].parse().unwrap_or(0.0);

                    if speed_bps > 0.0 {
                        let speed_mbps = speed_bps * 8.0 / 1_000_000.0;
                        println!(
                            "  {} {}: {:.2} Mbps ({} in {:.2}s)",
                            "●".green(),
                            name,
                            speed_mbps,
                            output::format_bytes(size as u64),
                            time_total
                        );
                        continue;
                    }
                }

                println!(
                    "  {} {}: completed in {:.1}s",
                    "●".yellow(),
                    name,
                    elapsed.as_secs_f64()
                );
            }
            _ => {
                println!("  {} {}: failed to connect", "✗".red(), name);
            }
        }
    }

    // Latency test
    println!();
    output::info("Testing latency...");

    let latency_hosts = [
        ("1.1.1.1", "Cloudflare DNS"),
        ("8.8.8.8", "Google DNS"),
        ("9.9.9.9", "Quad9 DNS"),
    ];

    for (ip, label) in &latency_hosts {
        let out = Command::new("ping")
            .args(["-c", "3", "-W", "3", ip])
            .output();

        match out {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                // Extract average RTT from summary line
                if let Some(line) = stdout.lines().find(|l| l.contains("rtt") || l.contains("round-trip")) {
                    if let Some(stats) = line.split('=').nth(1) {
                        let parts: Vec<&str> = stats.split('/').collect();
                        if parts.len() >= 2 {
                            let avg = parts[1].trim();
                            println!(
                                "  {} {} ({}): {} ms avg",
                                "●".green(),
                                label,
                                ip,
                                avg.cyan()
                            );
                            continue;
                        }
                    }
                }
                println!("  {} {} ({}): OK", "●".green(), label, ip);
            }
            _ => {
                println!("  {} {} ({}): unreachable", "✗".red(), label, ip);
            }
        }
    }

    Ok(())
}

// ─── Traceroute ─────────────────────────────────────────────────────────────

/// Run traceroute to a host
pub async fn traceroute(host: &str, max_hops: u32) -> Result<()> {
    output::header(&format!("Traceroute: {}", host));

    // Prefer traceroute, fall back to tracepath
    let (cmd, args): (&str, Vec<String>) =
        if which::which("traceroute").is_ok() {
            (
                "traceroute",
                vec!["-m".into(), max_hops.to_string(), host.into()],
            )
        } else if which::which("tracepath").is_ok() {
            ("tracepath", vec!["-m".into(), max_hops.to_string(), host.into()])
        } else {
            anyhow::bail!(
                "Neither traceroute nor tracepath found. Install with: koompi install traceroute"
            );
        };

    println!("  Using: {}", cmd.cyan());
    println!();

    let child = Command::new(cmd)
        .args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .with_context(|| format!("Failed to start {}", cmd))?;

    let output_res = child.wait_with_output()?;
    let stdout = String::from_utf8_lossy(&output_res.stdout);

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Colorize hop numbers and asterisks
        if trimmed.contains("* * *") {
            println!("  {}", trimmed.dimmed());
        } else {
            println!("  {}", trimmed);
        }
    }

    if !output_res.status.success() {
        let stderr = String::from_utf8_lossy(&output_res.stderr);
        if !stderr.is_empty() {
            output::warning(&stderr.trim().to_string());
        }
    }

    Ok(())
}

// ─── Helpers ────────────────────────────────────────────────────────────────

#[derive(Debug)]
struct NetworkInterface {
    name: String,
    state: String,
    mac: Option<String>,
    mtu: Option<String>,
    addresses: Vec<String>,
}

/// Parse `ip addr` output to get interface information
fn parse_ip_addr() -> Result<Vec<NetworkInterface>> {
    let out = Command::new("ip")
        .args(["addr", "show"])
        .output()
        .context("Failed to run 'ip addr'. Is iproute2 installed?")?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut interfaces: Vec<NetworkInterface> = Vec::new();
    let mut current: Option<NetworkInterface> = None;

    for line in stdout.lines() {
        if !line.starts_with(' ') && !line.is_empty() {
            // New interface line: "2: enp0s31f6: <BROADCAST,...> mtu 1500 ..."
            if let Some(iface) = current.take() {
                interfaces.push(iface);
            }

            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let name = parts[1].trim_end_matches(':').to_string();

                let state = if line.contains("state UP") || line.contains(",UP") {
                    "UP".into()
                } else if line.contains("state DOWN") {
                    "DOWN".into()
                } else {
                    "UNKNOWN".into()
                };

                let mtu = parts
                    .iter()
                    .position(|&p| p == "mtu")
                    .and_then(|i| parts.get(i + 1))
                    .map(|s| s.to_string());

                current = Some(NetworkInterface {
                    name,
                    state,
                    mac: None,
                    mtu,
                    addresses: Vec::new(),
                });
            }
        } else if let Some(ref mut iface) = current {
            let trimmed = line.trim();
            if trimmed.starts_with("link/ether") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 2 {
                    iface.mac = Some(parts[1].to_string());
                }
            } else if trimmed.starts_with("inet ") || trimmed.starts_with("inet6 ") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 2 {
                    iface.addresses.push(parts[1].to_string());
                }
            }
        }
    }

    if let Some(iface) = current {
        interfaces.push(iface);
    }

    Ok(interfaces)
}

/// Get the default gateway
fn get_default_gateway() -> Result<String> {
    let out = Command::new("ip")
        .args(["route", "show", "default"])
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        if line.starts_with("default via") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                return Ok(format!("{} via {}", parts[2], parts.get(4).unwrap_or(&"")));
            }
        }
    }
    anyhow::bail!("No default gateway found")
}

/// Get DNS server addresses from /etc/resolv.conf
fn get_dns_servers() -> Result<Vec<String>> {
    let content = std::fs::read_to_string("/etc/resolv.conf")
        .context("Failed to read /etc/resolv.conf")?;
    let servers: Vec<String> = content
        .lines()
        .filter(|l| l.starts_with("nameserver"))
        .filter_map(|l| l.split_whitespace().nth(1))
        .map(String::from)
        .collect();
    Ok(servers)
}
