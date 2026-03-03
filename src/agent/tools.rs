//! Tool registry — extensible registry of agent capabilities.
//!
//! Each tool has a name, description, and schema so the LLM prompt
//! can be auto-generated from the registry instead of hard-coded.

use serde::{Deserialize, Serialize};

/// Description of a tool the agent can use.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDef {
    /// Tool name (matches Action variant names).
    pub name: String,
    /// Short human description of what the tool does.
    pub description: String,
    /// JSON-schema-like argument description for the LLM.
    pub args_schema: String,
    /// Whether the tool is enabled.
    pub enabled: bool,
}

/// The global tool registry.
pub struct ToolRegistry {
    tools: Vec<ToolDef>,
}

impl ToolRegistry {
    /// Create the default registry with all built-in tools.
    pub fn default_registry() -> Self {
        Self {
            tools: builtin_tools(),
        }
    }

    /// Get all enabled tools.
    pub fn enabled(&self) -> Vec<&ToolDef> {
        self.tools.iter().filter(|t| t.enabled).collect()
    }

    /// Format tools as a string for injection into the system prompt.
    pub fn prompt_section(&self) -> String {
        let mut s = String::from("AVAILABLE TOOLS:\n");
        for t in self.enabled() {
            s.push_str(&format!("- {}: {} Args: {}\n", t.name, t.description, t.args_schema));
        }
        s
    }

    /// Disable a tool by name.
    pub fn disable(&mut self, name: &str) {
        if let Some(t) = self.tools.iter_mut().find(|t| t.name == name) {
            t.enabled = false;
        }
    }

    /// Enable a tool by name.
    pub fn enable(&mut self, name: &str) {
        if let Some(t) = self.tools.iter_mut().find(|t| t.name == name) {
            t.enabled = true;
        }
    }
}

fn builtin_tools() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "shell".into(),
            description: "Run a shell command.".into(),
            args_schema: r#"{"cmd": "string"}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "pkg_install".into(),
            description: "Install packages via pacman or AUR.".into(),
            args_schema: r#"{"packages": ["string"], "aur": bool}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "pkg_remove".into(),
            description: "Remove packages.".into(),
            args_schema: r#"{"packages": ["string"], "with_deps": bool}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "pkg_update".into(),
            description: "Update system or specific packages.".into(),
            args_schema: r#"{"packages": null | ["string"]}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "pkg_search".into(),
            description: "Search for packages.".into(),
            args_schema: r#"{"query": "string", "aur": bool}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "sys_info".into(),
            description: "Show system information (RAM, CPU, uptime).".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "sys_health".into(),
            description: "Run a system health check.".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "sys_disk".into(),
            description: "Analyze disk usage.".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "sys_memory".into(),
            description: "Analyze memory usage.".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "model_list".into(),
            description: "List downloaded AI models.".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "model_download".into(),
            description: "Download an AI model.".into(),
            args_schema: r#"{"model": "string"}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "model_recommend".into(),
            description: "Show recommended models for this hardware.".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "file_read".into(),
            description: "Read a file's contents.".into(),
            args_schema: r#"{"path": "string"}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "file_write".into(),
            description: "Write content to a file.".into(),
            args_schema: r#"{"path": "string", "content": "string"}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "file_create".into(),
            description: "Create a document (txt, md, pdf, docx).".into(),
            args_schema: r#"{"path": "string", "content": "string", "format": "string"}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "net_status".into(),
            description: "Show network interface status and routes.".into(),
            args_schema: r#"{}"#.into(),
            enabled: true,
        },
        ToolDef {
            name: "open_url".into(),
            description: "Open a URL in the default browser.".into(),
            args_schema: r#"{"url": "string"}"#.into(),
            enabled: true,
        },
    ]
}
