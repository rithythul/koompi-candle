//! Action types the agent can emit.
//!
//! The LLM produces structured action blocks that are parsed into these
//! types, validated, and then dispatched to the executor.

use serde::{Deserialize, Serialize};

/// An action the agent wants to perform.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tool", content = "args")]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Run a shell command.
    Shell { cmd: String },

    /// Install packages.
    PkgInstall {
        packages: Vec<String>,
        #[serde(default)]
        aur: bool,
    },

    /// Remove packages.
    PkgRemove {
        packages: Vec<String>,
        #[serde(default)]
        with_deps: bool,
    },

    /// Update system or specific packages.
    PkgUpdate {
        packages: Option<Vec<String>>,
    },

    /// Search packages.
    PkgSearch {
        query: String,
        #[serde(default)]
        aur: bool,
    },

    /// Show system information.
    SysInfo {},

    /// Run system health check.
    SysHealth {},

    /// Analyze disk usage.
    SysDisk {},

    /// Analyze memory usage.
    SysMemory {},

    /// List downloaded AI models.
    ModelList {},

    /// Download a model.
    ModelDownload { model: String },

    /// Show recommended models.
    ModelRecommend {},

    /// Read a file.
    FileRead { path: String },

    /// Write content to a file.
    FileWrite { path: String, content: String },

    /// Create a document (PDF, DOCX, etc.).
    FileCreate {
        path: String,
        content: String,
        #[serde(default = "default_format")]
        format: String,
    },

    /// Show network status.
    NetStatus {},

    /// Open a URL in the browser.
    OpenUrl { url: String },
}

fn default_format() -> String {
    "txt".to_string()
}

/// Classification of how dangerous an action is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyLevel {
    /// Safe to execute without confirmation (read-only, informational).
    Safe,
    /// Needs user confirmation before executing (installs, writes, etc.).
    Confirm,
    /// Dangerous — must explicitly confirm with warning (rm, dd, etc.).
    Dangerous,
}

impl Action {
    /// Classify the safety level of this action.
    pub fn safety(&self) -> SafetyLevel {
        match self {
            // Read-only / informational → safe
            Action::SysInfo { .. }
            | Action::SysHealth { .. }
            | Action::SysDisk { .. }
            | Action::SysMemory { .. }
            | Action::ModelList { .. }
            | Action::ModelRecommend { .. }
            | Action::FileRead { .. }
            | Action::NetStatus { .. }
            | Action::PkgSearch { .. } => SafetyLevel::Safe,

            // Installs, downloads, writes → confirm
            Action::PkgInstall { .. }
            | Action::PkgUpdate { .. }
            | Action::ModelDownload { .. }
            | Action::FileWrite { .. }
            | Action::FileCreate { .. }
            | Action::OpenUrl { .. } => SafetyLevel::Confirm,

            // Removals
            Action::PkgRemove { .. } => SafetyLevel::Confirm,

            // Shell commands need analysis
            Action::Shell { cmd } => classify_shell_safety(cmd),
        }
    }

    /// Short human-readable description of what this action does.
    pub fn describe(&self) -> String {
        match self {
            Action::Shell { cmd } => format!("Run: {}", cmd),
            Action::PkgInstall { packages, aur } => {
                let src = if *aur { " (AUR)" } else { "" };
                format!("Install{}: {}", src, packages.join(", "))
            }
            Action::PkgRemove { packages, .. } => {
                format!("Remove: {}", packages.join(", "))
            }
            Action::PkgUpdate { packages } => match packages {
                Some(pkgs) => format!("Update: {}", pkgs.join(", ")),
                None => "Full system update".to_string(),
            },
            Action::PkgSearch { query, .. } => format!("Search packages: {}", query),
            Action::SysInfo { .. } => "Show system info".to_string(),
            Action::SysHealth { .. } => "Run health check".to_string(),
            Action::SysDisk { .. } => "Analyze disk usage".to_string(),
            Action::SysMemory { .. } => "Analyze memory".to_string(),
            Action::ModelList { .. } => "List models".to_string(),
            Action::ModelDownload { model } => format!("Download model: {}", model),
            Action::ModelRecommend { .. } => "Show recommended models".to_string(),
            Action::FileRead { path } => format!("Read: {}", path),
            Action::FileWrite { path, .. } => format!("Write: {}", path),
            Action::FileCreate { path, format, .. } => {
                format!("Create {} file: {}", format.to_uppercase(), path)
            }
            Action::NetStatus { .. } => "Show network status".to_string(),
            Action::OpenUrl { url } => format!("Open: {}", url),
        }
    }
}

/// Analyze a shell command string to determine safety level.
fn classify_shell_safety(cmd: &str) -> SafetyLevel {
    let dangerous_patterns = [
        "rm -rf /",
        "rm -rf /*",
        "rm -r /",
        "dd if=",
        "mkfs",
        "fdisk",
        "parted",
        "> /dev/",
        "chmod -R 777 /",
        "chmod 777 /",
        ":(){ :|:& };:",
        "mv /* ",
        "mv / ",
        "wget.*| sh",
        "wget.*| bash",
        "curl.*| sh",
        "curl.*| bash",
        "| sh",
        "| bash",
        "> /etc/passwd",
        "> /etc/shadow",
        "tee /etc/passwd",
        "tee /etc/shadow",
        "eval ",
        "systemctl mask",
        "pacman -Rdd",
        "rm -rf ~",
        "rm -rf $HOME",
    ];

    let confirm_patterns = [
        "sudo",
        "pacman",
        "systemctl",
        "rm ",
        "rm -",
        "mv ",
        "cp ",
        "chmod",
        "chown",
        "kill",
        "pkill",
        "killall",
        "reboot",
        "shutdown",
        "poweroff",
        "mount",
        "umount",
        "systemctl disable",
        "systemctl stop",
        "modprobe -r",
        "rmmod",
        "ip link set",
        "iptables",
        "nft ",
    ];

    let lower = cmd.to_lowercase();

    for pat in &dangerous_patterns {
        if lower.contains(pat) {
            return SafetyLevel::Dangerous;
        }
    }

    for pat in &confirm_patterns {
        if lower.contains(pat) {
            return SafetyLevel::Confirm;
        }
    }

    SafetyLevel::Safe
}

/// Try to parse an action from the LLM output.
///
/// Looks for ```action blocks in the text and parses the JSON inside.
pub fn parse_actions(text: &str) -> Vec<Action> {
    let mut actions = Vec::new();

    // Find ```action ... ``` blocks
    let mut remaining = text;
    while let Some(start) = remaining.find("```action") {
        let after_marker = &remaining[start + "```action".len()..];
        if let Some(end) = after_marker.find("```") {
            let json_str = after_marker[..end].trim();
            if let Ok(action) = serde_json::from_str::<Action>(json_str) {
                actions.push(action);
            }
            remaining = &after_marker[end + 3..];
        } else {
            break;
        }
    }

    // Also try parsing bare JSON objects with "tool" key
    if actions.is_empty() {
        if let Ok(action) = serde_json::from_str::<Action>(text.trim()) {
            actions.push(action);
        }
    }

    actions
}

/// Extract the plain text portions (non-action) from agent output.
pub fn extract_text(text: &str) -> String {
    let mut result = String::new();
    let mut remaining = text;

    while let Some(start) = remaining.find("```action") {
        result.push_str(&remaining[..start]);
        let after = &remaining[start + "```action".len()..];
        if let Some(end) = after.find("```") {
            remaining = &after[end + 3..];
        } else {
            break;
        }
    }
    result.push_str(remaining);
    result.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_action_block() {
        let text = r#"I'll install firefox for you.

```action
{"tool": "pkg_install", "args": {"packages": ["firefox"], "aur": false}}
```

Done!"#;
        let actions = parse_actions(text);
        assert_eq!(actions.len(), 1);
        assert!(matches!(&actions[0], Action::PkgInstall { packages, aur } if packages == &["firefox"] && !aur));
    }

    #[test]
    fn extract_text_strips_actions() {
        let text = r#"Here is info.

```action
{"tool": "sys_info", "args": {}}
```

That should help."#;
        let plain = extract_text(text);
        assert!(plain.contains("Here is info."));
        assert!(plain.contains("That should help."));
        assert!(!plain.contains("sys_info"));
    }

    #[test]
    fn shell_safety_classification() {
        assert_eq!(classify_shell_safety("ls -la"), SafetyLevel::Safe);
        assert_eq!(classify_shell_safety("sudo pacman -Syu"), SafetyLevel::Confirm);
        assert_eq!(classify_shell_safety("rm -rf /"), SafetyLevel::Dangerous);
        assert_eq!(classify_shell_safety("sudo systemctl restart sshd"), SafetyLevel::Confirm);
    }
}
