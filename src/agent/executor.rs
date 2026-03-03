//! Action executor — runs confirmed actions and returns results.
//!
//! Each action variant maps to a concrete function call (package management,
//! system utilities, shell, file operations, etc.).

use anyhow::{bail, Context, Result};
use colored::Colorize;
use std::process::Command;
use std::time::Duration;
use tracing::info;

use crate::agent::action::{Action, SafetyLevel};
use crate::utils::output;

/// Maximum time a shell command can run before being killed (seconds).
const SHELL_TIMEOUT_SECS: u64 = 120;

/// Paths that must never be written to by the agent.
const BLOCKED_WRITE_PATHS: &[&str] = &[
    "/etc/passwd",
    "/etc/shadow",
    "/etc/sudoers",
    "/etc/gshadow",
    "/boot/",
    "/usr/lib/systemd/",
    "/proc/",
    "/sys/",
    "/dev/",
];

/// Result of executing an action.
#[derive(Debug, Clone)]
pub struct ActionResult {
    /// Whether the action succeeded.
    pub success: bool,
    /// Human-readable output.
    pub output: String,
}

impl ActionResult {
    pub fn ok(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: output.into(),
        }
    }

    pub fn err(output: impl Into<String>) -> Self {
        Self {
            success: false,
            output: output.into(),
        }
    }
}

/// Execute an action after confirmation (caller handles the confirm gate).
pub async fn execute(action: &Action) -> Result<ActionResult> {
    match action {
        Action::Shell { cmd } => execute_shell(cmd).await,
        Action::PkgInstall { packages, aur } => execute_pkg_install(packages, *aur).await,
        Action::PkgRemove { packages, with_deps } => {
            execute_pkg_remove(packages, *with_deps).await
        }
        Action::PkgUpdate { packages } => execute_pkg_update(packages.as_deref()).await,
        Action::PkgSearch { query, aur } => execute_pkg_search(query, *aur).await,
        Action::SysInfo { .. } => execute_sys_info().await,
        Action::SysHealth { .. } => execute_sys_health().await,
        Action::SysDisk { .. } => execute_sys_disk().await,
        Action::SysMemory { .. } => execute_sys_memory().await,
        Action::ModelList { .. } => execute_model_list().await,
        Action::ModelDownload { model } => execute_model_download(model).await,
        Action::ModelRecommend { .. } => execute_model_recommend().await,
        Action::FileRead { path } => execute_file_read(path).await,
        Action::FileWrite { path, content } => execute_file_write(path, content).await,
        Action::FileCreate { path, content, format } => {
            execute_file_create(path, content, format).await
        }
        Action::NetStatus { .. } => execute_net_status().await,
        Action::OpenUrl { url } => execute_open_url(url).await,
    }
}

/// Ask user for confirmation based on safety level.
/// Returns true if the action should proceed.
pub fn confirm_action(action: &Action) -> bool {
    let safety = action.safety();

    match safety {
        SafetyLevel::Safe => true,
        SafetyLevel::Confirm => {
            println!();
            output::info(&format!("Action: {}", action.describe().cyan()));
            match dialoguer::Confirm::new()
                .with_prompt("Proceed?")
                .default(true)
                .interact()
            {
                Ok(yes) => yes,
                Err(_) => false,
            }
        }
        SafetyLevel::Dangerous => {
            println!();
            output::warning(&format!("{} {}", "DANGEROUS:".red().bold(), action.describe().red()));
            match dialoguer::Confirm::new()
                .with_prompt("This could cause data loss. Are you sure?")
                .default(false)
                .interact()
            {
                Ok(yes) => yes,
                Err(_) => false,
            }
        }
    }
}

// ─── Individual Executors ────────────────────────────────────────────────────

async fn execute_shell(cmd: &str) -> Result<ActionResult> {
    info!("Executing shell: {}", cmd);

    let child = tokio::process::Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .with_context(|| format!("Failed to run command: {}", cmd))?;

    let timeout = Duration::from_secs(SHELL_TIMEOUT_SECS);
    let output = match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => return Err(e.into()),
        Err(_) => {
            return Ok(ActionResult::err(format!(
                "Command timed out after {}s: {}",
                SHELL_TIMEOUT_SECS, cmd
            )));
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    let mut result = stdout;
    if !stderr.is_empty() {
        if !result.is_empty() {
            result.push('\n');
        }
        result.push_str(&stderr);
    }

    if output.status.success() {
        Ok(ActionResult::ok(result))
    } else {
        Ok(ActionResult::err(format!(
            "Command exited with code {}\n{}",
            output.status.code().unwrap_or(-1),
            result
        )))
    }
}

async fn execute_pkg_install(packages: &[String], aur: bool) -> Result<ActionResult> {
    // Validate package names — only allow alphanumeric, dash, underscore, dot, plus
    for pkg in packages {
        if !pkg.chars().all(|c| c.is_alphanumeric() || "-_.+@".contains(c)) {
            return Ok(ActionResult::err(format!(
                "Invalid package name: '{}'. Refusing to execute.", pkg
            )));
        }
    }

    let mut args: Vec<&str> = if aur {
        let helper = if which::which("paru").is_ok() {
            "paru"
        } else if which::which("yay").is_ok() {
            "yay"
        } else {
            return Ok(ActionResult::err(
                "No AUR helper found. Install paru or yay first.",
            ));
        };
        vec![helper, "-S"]
    } else {
        vec!["sudo", "pacman", "-S"]
    };

    let pkg_refs: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
    args.extend(&pkg_refs);

    info!("Executing: {}", args.join(" "));
    let output = Command::new(args[0])
        .args(&args[1..])
        .output()
        .with_context(|| "Failed to run package install")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined = if stderr.is_empty() { stdout } else { format!("{}\n{}", stdout, stderr) };

    if output.status.success() {
        Ok(ActionResult::ok(combined))
    } else {
        Ok(ActionResult::err(combined))
    }
}

async fn execute_pkg_remove(packages: &[String], with_deps: bool) -> Result<ActionResult> {
    for pkg in packages {
        if !pkg.chars().all(|c| c.is_alphanumeric() || "-_.+@".contains(c)) {
            return Ok(ActionResult::err(format!(
                "Invalid package name: '{}'. Refusing to execute.", pkg
            )));
        }
    }

    let flag = if with_deps { "-Rns" } else { "-R" };
    let mut args = vec!["sudo", "pacman", flag];
    let pkg_refs: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
    args.extend(&pkg_refs);

    info!("Executing: {}", args.join(" "));
    let output = Command::new(args[0])
        .args(&args[1..])
        .output()
        .with_context(|| "Failed to run package remove")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined = if stderr.is_empty() { stdout } else { format!("{}\n{}", stdout, stderr) };

    if output.status.success() {
        Ok(ActionResult::ok(combined))
    } else {
        Ok(ActionResult::err(combined))
    }
}

async fn execute_pkg_update(packages: Option<&[String]>) -> Result<ActionResult> {
    let mut args = vec!["sudo", "pacman"];
    match packages {
        Some(pkgs) => {
            for pkg in pkgs {
                if !pkg.chars().all(|c| c.is_alphanumeric() || "-_.+@".contains(c)) {
                    return Ok(ActionResult::err(format!(
                        "Invalid package name: '{}'. Refusing to execute.", pkg
                    )));
                }
            }
            args.push("-S");
            let pkg_refs: Vec<&str> = pkgs.iter().map(|s| s.as_str()).collect();
            args.extend(pkg_refs);
        }
        None => {
            args.push("-Syu");
        }
    };

    info!("Executing: {}", args.join(" "));
    let output = Command::new(args[0])
        .args(&args[1..])
        .output()
        .with_context(|| "Failed to run package update")?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined = if stderr.is_empty() { stdout } else { format!("{}\n{}", stdout, stderr) };

    if output.status.success() {
        Ok(ActionResult::ok(combined))
    } else {
        Ok(ActionResult::err(combined))
    }
}

async fn execute_pkg_search(query: &str, aur: bool) -> Result<ActionResult> {
    let cmd = if aur {
        format!("paru -Ss {} 2>/dev/null || yay -Ss {} 2>/dev/null || pacman -Ss {}", query, query, query)
    } else {
        format!("pacman -Ss {}", query)
    };
    execute_shell(&cmd).await
}

async fn execute_sys_info() -> Result<ActionResult> {
    let mut info = String::new();

    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    info.push_str(&format!(
        "RAM: {:.1} GiB / {:.1} GiB\n",
        sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0),
        sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0),
    ));
    info.push_str(&format!("CPUs: {} cores\n", sys.cpus().len()));
    info.push_str(&format!(
        "Uptime: {} hours\n",
        sysinfo::System::uptime() / 3600
    ));

    if let Some(hostname) = sysinfo::System::host_name() {
        info.push_str(&format!("Hostname: {}\n", hostname));
    }

    Ok(ActionResult::ok(info))
}

async fn execute_sys_health() -> Result<ActionResult> {
    execute_shell("echo '=== Disk ===' && df -h / /home 2>/dev/null && echo && echo '=== Memory ===' && free -h && echo && echo '=== Failed Services ===' && systemctl --failed --no-pager 2>/dev/null || true").await
}

async fn execute_sys_disk() -> Result<ActionResult> {
    execute_shell("df -h && echo && du -sh /var/cache/pacman/pkg/ 2>/dev/null || true").await
}

async fn execute_sys_memory() -> Result<ActionResult> {
    execute_shell("free -h && echo && ps aux --sort=-%mem | head -11").await
}

async fn execute_model_list() -> Result<ActionResult> {
    match crate::ai::model_manager::ModelManager::new() {
        Ok(mgr) => {
            let models = mgr.list_downloaded()?;
            if models.is_empty() {
                return Ok(ActionResult::ok("No models downloaded. Use `koompi models download <model>` to get one."));
            }
            let mut out = String::from("Downloaded models:\n");
            for m in &models {
                out.push_str(&format!(
                    "  {} [{}] {}\n",
                    m.name,
                    m.format,
                    output::format_bytes(m.size_bytes)
                ));
            }
            Ok(ActionResult::ok(out))
        }
        Err(e) => Ok(ActionResult::err(format!("Failed to list models: {}", e))),
    }
}

async fn execute_model_download(model: &str) -> Result<ActionResult> {
    match crate::ai::model_manager::ModelManager::new() {
        Ok(mgr) => {
            mgr.download(model).await?;
            Ok(ActionResult::ok(format!("Model '{}' downloaded successfully.", model)))
        }
        Err(e) => Ok(ActionResult::err(format!("Failed to download: {}", e))),
    }
}

async fn execute_model_recommend() -> Result<ActionResult> {
    match crate::ai::model_manager::ModelManager::new() {
        Ok(mgr) => {
            let recs = mgr.recommend();
            if recs.is_empty() {
                return Ok(ActionResult::ok("No recommended models for this hardware."));
            }
            let mut out = String::from("Recommended models:\n");
            for e in &recs {
                out.push_str(&format!(
                    "  {:<30} {:>6}  {}\n",
                    e.name,
                    e.size_display(),
                    e.description
                ));
            }
            Ok(ActionResult::ok(out))
        }
        Err(e) => Ok(ActionResult::err(format!("Error: {}", e))),
    }
}

/// Check if a path is in the blocked list.
fn is_blocked_path(path: &str) -> bool {
    let canonical = std::path::Path::new(path);
    // Expand to absolute path for checking
    let abs = if canonical.is_absolute() {
        canonical.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_default()
            .join(canonical)
    };
    let abs_str = abs.to_string_lossy();

    for blocked in BLOCKED_WRITE_PATHS {
        if abs_str.starts_with(blocked) || abs_str == blocked.trim_end_matches('/') {
            return true;
        }
    }
    false
}

async fn execute_file_read(path: &str) -> Result<ActionResult> {
    // Block sensitive paths
    if is_blocked_path(path) {
        return Ok(ActionResult::err(format!(
            "Refused to read sensitive path: {}", path
        )));
    }

    match std::fs::read_to_string(path) {
        Ok(content) => {
            // Limit output size
            if content.len() > 10_000 {
                Ok(ActionResult::ok(format!(
                    "{}...\n\n[Truncated, {} bytes total]",
                    &content[..10_000],
                    content.len()
                )))
            } else {
                Ok(ActionResult::ok(content))
            }
        }
        Err(e) => Ok(ActionResult::err(format!("Failed to read '{}': {}", path, e))),
    }
}

async fn execute_file_write(path: &str, content: &str) -> Result<ActionResult> {
    // Block sensitive paths
    if is_blocked_path(path) {
        return Ok(ActionResult::err(format!(
            "Refused to write to sensitive path: {}", path
        )));
    }

    // Create parent directories
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    match std::fs::write(path, content) {
        Ok(_) => Ok(ActionResult::ok(format!(
            "Written {} bytes to {}",
            content.len(),
            path
        ))),
        Err(e) => Ok(ActionResult::err(format!("Failed to write '{}': {}", path, e))),
    }
}

async fn execute_file_create(path: &str, content: &str, format: &str) -> Result<ActionResult> {
    // Block sensitive paths
    if is_blocked_path(path) {
        return Ok(ActionResult::err(format!(
            "Refused to create file at sensitive path: {}", path
        )));
    }

    match format {
        "txt" | "text" => execute_file_write(path, content).await,
        "md" | "markdown" => execute_file_write(path, content).await,
        "pdf" => {
            // Try typst first, then pandoc
            if which::which("typst").is_ok() {
                let tmp_dir = std::env::temp_dir();
                let tmp = tmp_dir.join(format!("koompi_{}.typ", std::process::id()));
                std::fs::write(&tmp, content)?;
                let status = Command::new("typst")
                    .args(["compile", &tmp.to_string_lossy(), path])
                    .status()
                    .context("Failed to run typst")?;
                let _ = std::fs::remove_file(&tmp);
                if status.success() {
                    Ok(ActionResult::ok(format!("Created PDF: {}", path)))
                } else {
                    Ok(ActionResult::err("typst compilation failed"))
                }
            } else if which::which("pandoc").is_ok() {
                let tmp_dir = std::env::temp_dir();
                let tmp = tmp_dir.join(format!("koompi_{}.md", std::process::id()));
                std::fs::write(&tmp, content)?;
                let status = Command::new("pandoc")
                    .args([&tmp.to_string_lossy().to_string(), "-o", path])
                    .status()
                    .context("Failed to run pandoc")?;
                let _ = std::fs::remove_file(&tmp);
                if status.success() {
                    Ok(ActionResult::ok(format!("Created PDF: {}", path)))
                } else {
                    Ok(ActionResult::err("pandoc conversion failed"))
                }
            } else {
                Ok(ActionResult::err(
                    "Neither typst nor pandoc found. Install one: sudo pacman -S typst",
                ))
            }
        }
        "docx" => {
            if which::which("pandoc").is_ok() {
                let tmp_dir = std::env::temp_dir();
                let tmp = tmp_dir.join(format!("koompi_{}.md", std::process::id()));
                std::fs::write(&tmp, content)?;
                let status = Command::new("pandoc")
                    .args([&tmp.to_string_lossy().to_string(), "-o", path])
                    .status()
                    .context("Failed to run pandoc")?;
                let _ = std::fs::remove_file(&tmp);
                if status.success() {
                    Ok(ActionResult::ok(format!("Created DOCX: {}", path)))
                } else {
                    Ok(ActionResult::err("pandoc conversion failed"))
                }
            } else {
                Ok(ActionResult::err(
                    "pandoc not found. Install: sudo pacman -S pandoc",
                ))
            }
        }
        _ => Ok(ActionResult::err(format!(
            "Unsupported format: {}. Supported: txt, md, pdf, docx",
            format
        ))),
    }
}

async fn execute_net_status() -> Result<ActionResult> {
    execute_shell("ip -br addr && echo && ip route | head -5").await
}

async fn execute_open_url(url: &str) -> Result<ActionResult> {
    // Validate URL doesn't contain shell metacharacters
    if url.contains('`') || url.contains('$') || url.contains(';') || url.contains('|') {
        return Ok(ActionResult::err(format!(
            "URL contains suspicious characters: {}", url
        )));
    }

    let output = Command::new("xdg-open")
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();

    match output {
        Ok(_) => Ok(ActionResult::ok(format!("Opened: {}", url))),
        Err(e) => Ok(ActionResult::err(format!("Failed to open URL: {}", e))),
    }
}
