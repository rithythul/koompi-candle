use clap::{Parser, Subcommand};

/// koompi - Unified Tool for Arch Linux
///
/// A single, powerful CLI for AI inference and system package management.
/// Commands are smart — no need to remember `ai` or `pkg` prefixes.
///
/// Examples:
///   koompi install firefox          # Install a package
///   koompi server llama-3.2-3b      # Start AI inference server
///   koompi download org/model       # Download an AI model
///   koompi ask "how to fix pacman"  # Ask the built-in AI assistant
#[derive(Parser, Debug)]
#[command(
    name = "koompi",
    version,
    about = "Unified tool for Arch Linux: AI inference + package management",
    long_about = "koompi - One tool to rule them all.\n\n\
        Smart CLI that auto-detects context: package commands just work,\n\
        AI commands just work, and a built-in assistant helps with Arch Linux.\n\n\
        Examples:\n  \
          koompi install firefox              # package\n  \
          koompi server llama-3.2-3b          # AI server\n  \
          koompi download mistralai/Mistral   # AI model\n  \
          koompi ask \"how to fix broken keyring\"  # AI assistant",
    propagate_version = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Set log level (trace, debug, info, warn, error)
    #[arg(long, global = true, env = "KOOMPI_LOG")]
    pub log_level: Option<String>,

    /// Use local model for inference (default)
    #[arg(long, global = true)]
    pub local: bool,

    /// Use cloud API for inference
    #[arg(long, global = true)]
    pub cloud: bool,

    /// Override cloud model (e.g. gpt-4o, claude-sonnet-4-20250514)
    #[arg(long, global = true)]
    pub cloud_model: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    // ─── Package Commands (top-level, intuitive) ─────────────────────────

    /// Install packages (pacman -S)
    #[command(alias = "i")]
    Install {
        /// Package name(s) to install
        #[arg(required = true)]
        packages: Vec<String>,

        /// Install from AUR (using paru/yay)
        #[arg(long)]
        aur: bool,

        /// Show verbose installation details
        #[arg(long, short)]
        verbose: bool,
    },

    /// Remove packages (pacman -R)
    #[command(alias = "r")]
    Remove {
        /// Package name(s) to remove
        #[arg(required = true)]
        packages: Vec<String>,

        /// Remove with dependencies (pacman -Rns)
        #[arg(long)]
        with_deps: bool,

        /// Remove configuration files too
        #[arg(long)]
        purge: bool,
    },

    /// Update system or specific packages (pacman -Syu)
    #[command(alias = "u")]
    Update {
        /// Specific package(s) to update (omit for full system update)
        packages: Option<Vec<String>>,

        /// Include AUR packages in update
        #[arg(long)]
        aur: bool,

        /// Show what would be updated without doing it
        #[arg(long)]
        dry_run: bool,
    },

    /// Search packages or models
    #[command(alias = "s")]
    Search {
        /// Search query
        query: String,

        /// Search in AUR only
        #[arg(long)]
        aur: bool,

        /// Search everywhere (repos + AUR)
        #[arg(long)]
        all: bool,

        /// Search AI models instead of packages
        #[arg(long)]
        models: bool,

        /// Detailed search results
        #[arg(long, short)]
        verbose: bool,
    },

    /// Show package or system info
    Info {
        /// Package name (omit for system info)
        name: Option<String>,

        /// Show info for installed version
        #[arg(long)]
        installed: bool,

        /// Show dependency tree
        #[arg(long)]
        deps: bool,

        /// Show AI system info (GPU, memory, features)
        #[arg(long)]
        ai: bool,
    },

    /// List installed packages or downloaded models
    #[command(alias = "ls")]
    List {
        /// List AI models instead of packages
        #[arg(long)]
        models: bool,

        /// Show detailed info (versions, sizes)
        #[arg(long, short)]
        verbose: bool,

        /// List only explicitly installed packages
        #[arg(long)]
        explicit: bool,

        /// Sort by installed size
        #[arg(long)]
        size: bool,

        /// Export package list to file
        #[arg(long)]
        export: Option<String>,
    },

    /// Clean package cache (pacman -Sc)
    Clean {
        /// Aggressive clean (keep only current versions)
        #[arg(long)]
        aggressive: bool,

        /// Show what would be cleaned
        #[arg(long)]
        dry_run: bool,
    },

    /// Find/remove orphan packages (pacman -Qdt)
    Orphan {
        /// Remove orphan packages
        #[arg(long)]
        remove: bool,

        /// Confirm before removing
        #[arg(long)]
        confirm: bool,
    },

    // ─── AI Commands (top-level, context-obvious) ────────────────────────

    /// Start AI inference server
    #[command(alias = "serve")]
    Server {
        /// Model name or path (e.g., llama-3.2-3b)
        model: String,

        /// Host to bind server
        #[arg(short = 'H', long, default_value = "127.0.0.1")]
        host: String,

        /// Port to listen on
        #[arg(short, long, default_value_t = 8000)]
        port: u16,

        /// Maximum context length
        #[arg(short = 'c', long, default_value_t = 4096)]
        context_length: usize,

        /// Maximum tokens to generate
        #[arg(short = 't', long, default_value_t = 2048)]
        max_tokens: usize,

        /// Default temperature
        #[arg(long, default_value_t = 0.7)]
        temperature: f64,

        /// Maximum concurrent batches
        #[arg(short = 'b', long, default_value_t = 32)]
        batch_size: usize,

        /// Memory limit (e.g., 8GB)
        #[arg(long)]
        memory: Option<String>,

        /// API key for authentication
        #[arg(short = 'k', long)]
        api_key: Option<String>,

        /// GPU utilization (0.0-1.0, 'auto' = automatic)
        #[arg(short = 'g', long, default_value_t = -1.0)]
        gpu: f64,
    },

    /// Download an AI model from HuggingFace
    Download {
        /// Model identifier (e.g., mistralai/Mistral-7B-Instruct-v0.3)
        model: String,
    },

    /// Benchmark an AI model
    Bench {
        /// Model name or path to benchmark
        model: String,

        /// Number of prompts to run
        #[arg(long, default_value_t = 100)]
        prompts: usize,
    },

    // ─── Built-in AI Assistant ───────────────────────────────────────────

    /// Ask the built-in AI assistant about Arch Linux
    ///
    /// Uses a local LLM to answer questions about Arch Linux, pacman,
    /// system configuration, troubleshooting, and more.
    ///
    /// Examples:
    ///   koompi ask "how to fix broken pacman keyring"
    ///   koompi ask "what is eating my disk space"
    ///   koompi ask "how to install nvidia drivers"
    ///   koompi ask "explain systemd timers"
    Ask {
        /// Your question (natural language)
        question: Vec<String>,

        /// Model to use for answering (default: auto-detect best available)
        #[arg(long, short)]
        model: Option<String>,

        /// Maximum tokens in response
        #[arg(long, default_value_t = 1024)]
        max_tokens: usize,

        /// Include live system context in the prompt (disk, memory, packages)
        #[arg(long)]
        with_context: bool,
    },

    /// Start an interactive chat session with the AI assistant
    Chat {
        /// Model to use (default: auto-detect best available)
        #[arg(long, short)]
        model: Option<String>,

        /// System prompt override
        #[arg(long)]
        system_prompt: Option<String>,
    },

    // ─── System & Config (grouped, less frequent) ────────────────────────

    /// System utilities (info, health, optimize, disk, memory)
    Sys {
        #[command(subcommand)]
        command: SysCommands,
    },

    /// Manage koompi configuration
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },

    // ─── Extensions ──────────────────────────────────────────────────────

    /// System backup and restore
    Backup {
        #[command(subcommand)]
        command: BackupCommands,
    },

    /// Real-time system monitoring
    #[command(alias = "mon")]
    Monitor {
        #[command(subcommand)]
        command: MonitorCommands,
    },

    /// Network diagnostics
    Net {
        #[command(subcommand)]
        command: NetCommands,
    },

    /// Development tooling
    Dev {
        #[command(subcommand)]
        command: DevCommands,
    },

    /// Manage AI models (download, list, run, remove)
    Models {
        #[command(subcommand)]
        command: ModelCommands,
    },
}

// ─── System Commands ─────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum SysCommands {
    /// Show system information
    Info,

    /// Run system health check
    Health,

    /// Show optimization tips
    Optimize,

    /// Disk usage analysis
    Disk,

    /// Memory usage analysis
    Memory,
}

// ─── Config Commands ─────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum ConfigCommands {
    /// Set a configuration value
    Set {
        /// Configuration key (e.g., ai.port)
        key: String,

        /// Configuration value
        value: String,
    },

    /// Get a configuration value
    Get {
        /// Configuration key (e.g., ai.port)
        key: String,
    },

    /// Initialize koompi configuration
    Init,
}

// ─── Backup Commands ─────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum BackupCommands {
    /// Create a system backup (packages, configs, dotfiles)
    Create {
        /// Backup name (default: auto-generated timestamp)
        #[arg(long)]
        name: Option<String>,

        /// Include dotfiles and config directories
        #[arg(long)]
        dots: bool,

        /// Show verbose output
        #[arg(long, short)]
        verbose: bool,
    },

    /// Restore from a backup
    Restore {
        /// Backup name or prefix
        name: String,

        /// Restore packages
        #[arg(long, default_value_t = true)]
        packages: bool,

        /// Restore koompi configuration
        #[arg(long, default_value_t = true)]
        config: bool,

        /// Restore dotfiles
        #[arg(long)]
        dots: bool,

        /// Show what would be restored without making changes
        #[arg(long)]
        dry_run: bool,
    },

    /// List available backups
    List {
        /// Show detailed information
        #[arg(long, short)]
        verbose: bool,
    },

    /// Compare current system with a backup
    Diff {
        /// Backup name or prefix
        name: String,
    },
}

// ─── Monitor Commands ────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum MonitorCommands {
    /// Live system dashboard (CPU + memory + top processes)
    #[command(alias = "dash")]
    Dashboard {
        /// Refresh interval in milliseconds
        #[arg(long, short, default_value_t = 1000)]
        interval: u64,

        /// Number of refresh cycles (omit for infinite)
        #[arg(long, short)]
        count: Option<u32>,
    },

    /// Per-core CPU utilisation
    Cpu {
        /// Refresh interval in milliseconds
        #[arg(long, short, default_value_t = 1000)]
        interval: u64,

        /// Number of refresh cycles
        #[arg(long, short)]
        count: Option<u32>,
    },

    /// Memory and swap usage
    Mem {
        /// Refresh interval in milliseconds
        #[arg(long, short, default_value_t = 1000)]
        interval: u64,

        /// Number of refresh cycles
        #[arg(long, short)]
        count: Option<u32>,
    },

    /// Top processes by resource usage
    Proc {
        /// Sort by memory instead of CPU
        #[arg(long)]
        mem: bool,

        /// Number of processes to show
        #[arg(long, short = 'n', default_value_t = 15)]
        limit: usize,

        /// Refresh interval in milliseconds
        #[arg(long, short, default_value_t = 1000)]
        interval: u64,

        /// Number of refresh cycles
        #[arg(long, short)]
        count: Option<u32>,
    },

    /// Disk I/O statistics
    Io {
        /// Refresh interval in milliseconds
        #[arg(long, short, default_value_t = 1000)]
        interval: u64,

        /// Number of refresh cycles
        #[arg(long, short)]
        count: Option<u32>,
    },
}

// ─── Net Commands ────────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum NetCommands {
    /// Show network interface status
    Status,

    /// Ping a host
    Ping {
        /// Host to ping
        host: String,

        /// Number of pings
        #[arg(long, short, default_value_t = 4)]
        count: u32,
    },

    /// DNS lookup for a hostname
    Dns {
        /// Hostname to resolve
        host: String,

        /// Show extended DNS information
        #[arg(long, short)]
        verbose: bool,
    },

    /// Show open / listening ports
    Ports {
        /// Include all connections (not just listening)
        #[arg(long, short)]
        all: bool,
    },

    /// Run a simple network speed test
    Speed,

    /// Traceroute to a host
    Trace {
        /// Host to trace
        host: String,

        /// Maximum number of hops
        #[arg(long, default_value_t = 30)]
        max_hops: u32,
    },
}

// ─── Dev Commands ────────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum DevCommands {
    /// Show development environment (compilers, tools, runtimes)
    Env,

    /// Clean build artifacts (target/, node_modules/, __pycache__/, …)
    Clean {
        /// Directory to scan (default: current directory)
        path: Option<String>,

        /// Show what would be removed without deleting
        #[arg(long)]
        dry_run: bool,

        /// Show each directory being cleaned
        #[arg(long, short)]
        verbose: bool,
    },

    /// Check and install development dependencies
    Deps {
        /// Automatically install missing essential packages
        #[arg(long)]
        install: bool,
    },

    /// Initialize a new project from a template
    Init {
        /// Project template (rust, python, node, c, cpp, go)
        template: String,

        /// Project name / directory
        name: String,
    },
}

// ─── Model Commands ──────────────────────────────────────────────────────────

#[derive(Subcommand, Debug)]
pub enum ModelCommands {
    /// List downloaded models
    #[command(alias = "ls")]
    List {
        /// Show detailed info (size, format, path)
        #[arg(long, short)]
        verbose: bool,
    },

    /// Show recommended models for this hardware
    #[command(alias = "rec")]
    Recommend,

    /// Download a model from the catalog or HuggingFace
    ///
    /// Examples:
    ///   koompi models download qwen2.5-7b
    ///   koompi models download Qwen/Qwen2.5-7B-Instruct-GGUF
    #[command(alias = "dl")]
    Download {
        /// Model name (from catalog) or HuggingFace repo ID
        model: String,
    },

    /// Load and run a model (interactive or for the server)
    Run {
        /// Model name or path
        model: String,

        /// Maximum context length
        #[arg(short = 'c', long, default_value_t = 4096)]
        context_length: usize,
    },

    /// Show status of the currently loaded model
    Status,

    /// Remove a downloaded model from disk
    #[command(alias = "rm")]
    Remove {
        /// Model name to remove
        model: String,

        /// Skip confirmation
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Show hardware profile and model tier
    Hardware,

    /// Search the model catalog
    Search {
        /// Search query
        query: String,
    },
}
