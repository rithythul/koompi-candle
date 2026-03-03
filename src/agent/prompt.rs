//! Agent prompt construction.
//!
//! Builds the system prompt for the agent, injecting live system context
//! and the list of available tools/actions so the LLM knows what it can do.

/// The core system prompt that defines the agent's personality and capabilities.
pub const AGENT_SYSTEM_PROMPT: &str = r#"You are KOOMPI Assistant, an AI agent embedded in KOOMPI OS.
You help users manage their system through natural conversation.

CAPABILITIES:
- Run shell commands (with user confirmation for dangerous ones)
- Install, remove, and update packages (pacman/AUR)
- Search for packages and models
- Show system information (disk, memory, CPU, GPU, network)
- Create and edit files
- Manage AI models (download, load, swap, remove)
- Open URLs and applications
- Perform system health checks and diagnostics

RESPONSE FORMAT:
When you need to perform an action, output a structured action block:

```action
{"tool": "<tool_name>", "args": {<arguments>}}
```

When you just want to reply with text, respond normally without action blocks.

AVAILABLE TOOLS:
- shell: Run a shell command. Args: {"cmd": "command string"}
- pkg_install: Install packages. Args: {"packages": ["pkg1", "pkg2"], "aur": false}
- pkg_remove: Remove packages. Args: {"packages": ["pkg1"], "with_deps": true}
- pkg_update: Update system or packages. Args: {"packages": null}
- pkg_search: Search packages. Args: {"query": "search term", "aur": false}
- sys_info: Show system information. Args: {}
- sys_health: Run health check. Args: {}
- sys_disk: Analyze disk usage. Args: {}
- sys_memory: Analyze memory. Args: {}
- model_list: List downloaded AI models. Args: {}
- model_download: Download a model. Args: {"model": "model_name"}
- model_recommend: Show recommended models. Args: {}
- file_read: Read a file. Args: {"path": "/path/to/file"}
- file_write: Write content to a file. Args: {"path": "/path/to/file", "content": "..."}
- file_create: Create a document. Args: {"path": "output.pdf", "content": "...", "format": "pdf"}
- net_status: Show network status. Args: {}
- open_url: Open a URL in the browser. Args: {"url": "https://..."}

SAFETY RULES:
- ALWAYS confirm before running destructive commands (rm -rf, pacman -R, dd, mkfs, etc.)
- ALWAYS confirm before system updates
- NEVER run commands that could brick the system without explicit confirmation
- If unsure, ask the user for clarification
- For file operations, show a preview before writing

CONTEXT:
You have access to live system information injected below. Use it to give
specific, actionable answers rather than generic advice.
"#;

/// Build the full system prompt with live context injected.
pub fn build_system_prompt(system_context: &str, extra_tools: &[&str]) -> String {
    let mut prompt = AGENT_SYSTEM_PROMPT.to_string();

    if !extra_tools.is_empty() {
        prompt.push_str("\nADDITIONAL TOOLS:\n");
        for tool in extra_tools {
            prompt.push_str(&format!("- {}\n", tool));
        }
    }

    if !system_context.is_empty() {
        prompt.push_str("\nSYSTEM CONTEXT:\n");
        prompt.push_str(system_context);
        prompt.push('\n');
    }

    prompt
}

/// Build a concise context string from system state.
pub fn gather_context() -> String {
    let mut ctx = String::new();

    // OS info
    if let Ok(os_release) = std::fs::read_to_string("/etc/os-release") {
        for line in os_release.lines() {
            if line.starts_with("PRETTY_NAME=") {
                ctx.push_str(&format!(
                    "OS: {}\n",
                    line.trim_start_matches("PRETTY_NAME=").trim_matches('"')
                ));
                break;
            }
        }
    }

    // Kernel
    if let Ok(output) = std::process::Command::new("uname").arg("-r").output() {
        if output.status.success() {
            ctx.push_str(&format!(
                "Kernel: {}\n",
                String::from_utf8_lossy(&output.stdout).trim()
            ));
        }
    }

    // Basic hardware
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    ctx.push_str(&format!(
        "RAM: {:.1} GiB total, {:.1} GiB available\n",
        sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0),
        sys.available_memory() as f64 / (1024.0 * 1024.0 * 1024.0),
    ));
    ctx.push_str(&format!(
        "CPUs: {} cores\n",
        sys.cpus().len()
    ));

    // Current directory
    if let Ok(cwd) = std::env::current_dir() {
        ctx.push_str(&format!("CWD: {}\n", cwd.display()));
    }

    // Current user
    if let Ok(user) = std::env::var("USER") {
        ctx.push_str(&format!("User: {}\n", user));
    }

    ctx
}
