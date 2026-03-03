# Project: koompi - Unified Tool for Arch Linux

## Product Vision

Build a unified command-line tool for Arch Linux that combines:
1. **AI Inference** - High-performance local LLM server (alternative to vLLM)
2. **Package Management** - Enhanced package manager on top of pacman

The goal is to create a single, powerful tool that serves as the "Swiss Army knife" for Arch Linux users - handling both AI workloads and system package management with a clean, consistent interface.

**Core Philosophy:**
- "One tool to rule them all" - Unified CLI for AI and system management
- "Run LLMs anywhere, fast" - Democratize AI inference on consumer hardware
- "Pacman, supercharged" - Enhanced package management with better UX
- Zero dependencies deployment - Single binary, no Python runtime needed
- Privacy-first - All inference happens locally, no data leaves the machine

## Product Name

**koompi** - Unified Tool for Arch Linux

- **koompi ai** (candle) - AI Inference Engine
- **koompi pkg** - Package Manager (pacman wrapper)

## CLI Structure Design

```
koompi-candle
├── ai                          # AI Inference (koompi candle)
│   ├── server <model>          # Start inference server
│   ├── download <model>        # Download a model from HuggingFace
│   ├── list                    # List available/downloaded models
│   ├── info                    # Show AI system info
│   └── bench <model>           # Benchmark a model
│
├── pkg                         # Package Management (pacman wrapper)
│   ├── install <package>       # Install package (pacman -S)
│   ├── remove <package>        # Remove package (pacman -R)
│   ├── update                  # Update system (pacman -Syu)
│   ├── search <query>          # Search packages (pacman -Ss)
│   ├── info <package>          # Package info (pacman -Si)
│   ├── clean                   # Clean cache (pacman -Sc)
│   ├── list                    # List installed packages
│   └── orphan                  # Find/remove orphan packages
│
├── sys                         # System utilities
│   ├── info                    # System information
│   ├── health                  # System health check
│   └── optimize                # System optimization tips
│
└── config                      # Global koompi configuration
    ├── set <key> <value>       # Set configuration
    ├── get <key>               # Get configuration
    └── init                    # Initialize koompi config
```

---

## Part 1: koompi ai (AI Inference)

### CLI Commands

#### Start Inference Server
```bash
# Basic usage
koompi ai server llama-3.2-3b

# With options
koompi ai server llama-3.2-3b --port 8000 --host 0.0.0.0

# With API key
koompi ai server mistral-7b --api-key sk-your-key

# With memory limit
koompi ai server llama-3.2-3b --memory 8GB
```

#### Model Management
```bash
# Download a model
koompi ai download mistralai/Mistral-7B-Instruct-v0.3

# List downloaded models
koompi ai list

# Show detailed model info
koompi ai list --verbose
```

#### System Information
```bash
# Show AI system info
koompi ai info
```

#### Benchmarking
```bash
# Benchmark a model
koompi ai bench llama-3.2-3b --prompts 100
```

### CLI Arguments for `koompi ai server`

| Argument | Short | Default | Description |
|----------|-------|---------|-------------|
| `--host` | `-H` | 127.0.0.1 | Host to bind server |
| `--port` | `-p` | 8000 | Port to listen on |
| `--context-length` | `-c` | 4096 | Maximum context length |
| `--max-tokens` | `-t` | 2048 | Maximum tokens to generate |
| `--temperature` | | 0.7 | Default temperature |
| `--batch-size` | `-b` | 32 | Maximum concurrent batches |
| `--memory` | | auto | Memory limit (e.g., 8GB) |
| `--api-key` | `-k` | none | API key for authentication |
| `--config` | `-C` | none | Path to config file |
| `--log-level` | `-l` | info | Log level |
| `--gpu` | `-g` | auto | GPU utilization (0.0-1.0) |

### Features

#### 1. OpenAI-Compatible REST API
- Full compatibility with OpenAI's chat completion API
- Endpoints: `/v1/chat/completions`, `/v1/completions`, `/v1/models`
- Streaming responses via Server-Sent Events (SSE)

#### 2. Efficient Memory Management
- PagedAttention-inspired KV cache management
- Memory pooling for reduced allocation overhead
- Support for quantized models (Q4, Q5, Q8, FP16)

#### 3. Model Support
- Llama 3.x family
- Mistral / Mixtral
- Phi-3 / Phi-2
- Qwen series
- Gemma
- GGUF format support

#### 4. Performance Optimizations
- Continuous batching for concurrent requests
- Efficient CPU inference with SIMD (AVX2, AVX-512, NEON)
- GPU acceleration support (CUDA, Metal) via feature flags

---

## Part 2: koompi pkg (Package Manager)

### Design Philosophy

koompi pkg is a user-friendly wrapper around pacman that:
- Provides intuitive commands (install/remove/update vs -S/-R/-Syu)
- Adds useful features not in vanilla pacman
- Maintains full pacman compatibility
- Offers better output formatting and colors
- Includes safety checks before operations

### CLI Commands

#### Install Packages
```bash
# Install a package
koompi pkg install firefox

# Install multiple packages
koompi pkg install firefox vscode chromium

# Install from AUR (using paru/yay if available)
koompi pkg install google-chrome --aur

# Install with dependencies info
koompi pkg install firefox --verbose
```

#### Remove Packages
```bash
# Remove a package
koompi pkg remove firefox

# Remove with dependencies
koompi pkg remove firefox --with-deps

# Remove configuration files too
koompi pkg remove firefox --purge
```

#### Update System
```bash
# Full system update
koompi pkg update

# Update with AUR packages
koompi pkg update --aur

# Update specific package
koompi pkg update firefox

# Dry run (show what would be updated)
koompi pkg update --dry-run
```

#### Search Packages
```bash
# Search in official repos
koompi pkg search firefox

# Search in AUR
koompi pkg search firefox --aur

# Search everywhere
koompi pkg search firefox --all

# Detailed search results
koompi pkg search firefox --verbose
```

#### Package Information
```bash
# Package info
koompi pkg info firefox

# Info for installed package
koompi pkg info firefox --installed

# Show dependencies
koompi pkg info firefox --deps
```

#### Clean Cache
```bash
# Clean package cache
koompi pkg clean

# Aggressive clean (keep only current versions)
koompi pkg clean --aggressive

# Dry run
koompi pkg clean --dry-run
```

#### List Packages
```bash
# List all installed packages
koompi pkg list

# List with versions
koompi pkg list --verbose

# List only explicitly installed
koompi pkg list --explicit

# List by size
koompi pkg list --size

# Export list to file
koompi pkg list --export packages.txt
```

#### Orphan Packages
```bash
# Find orphan packages
koompi pkg orphan

# Remove orphan packages
koompi pkg orphan --remove

# Remove with confirmation
koompi pkg orphan --remove --confirm
```

### Enhanced Features

| Feature | Description |
|---------|-------------|
| **Intuitive Commands** | `install` instead of `-S`, `remove` instead of `-R` |
| **AUR Support** | Automatic detection and use of paru/yay |
| **Color Output** | Beautiful, colorized output |
| **Progress Bars** | Visual progress for downloads |
| **Safety Checks** | Warn before removing critical packages |
| **Undo Support** | Easy rollback of recent operations |
| **Aliases** | Short aliases: `i` = install, `r` = remove, `u` = update |
| **Batch Operations** | Install/remove multiple packages easily |
| **Search Highlight** | Highlight search terms in results |

### pacman Command Mapping

| koompi pkg | pacman equivalent |
|------------|-------------------|
| `koompi pkg install foo` | `sudo pacman -S foo` |
| `koompi pkg remove foo` | `sudo pacman -R foo` |
| `koompi pkg remove foo --with-deps` | `sudo pacman -Rns foo` |
| `koompi pkg update` | `sudo pacman -Syu` |
| `koompi pkg search foo` | `pacman -Ss foo` |
| `koompi pkg info foo` | `pacman -Si foo` |
| `koompi pkg list` | `pacman -Q` |
| `koompi pkg clean` | `sudo pacman -Sc` |
| `koompi pkg orphan` | `pacman -Qdt` |

---

## Part 3: koompi sys (System Utilities)

### CLI Commands

```bash
# System information
koompi sys info

# System health check
koompi sys health

# Optimization tips
koompi sys optimize

# Disk usage analysis
koompi sys disk

# Memory usage
koompi sys memory
```

---

## Technical Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                          koompi CLI                             │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐  │
│  │    koompi ai    │  │   koompi pkg    │  │   koompi sys    │  │
│  │  (AI Inference) │  │ (Package Mgmt)  │  │(System Utils)   │  │
│  └─────────────────┘  └─────────────────┘  └─────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
           │                     │                     │
           ▼                     ▼                     ▼
┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐
│  AI Engine      │  │  pacman Wrapper │  │  System APIs    │
│  (Candle/LLM)   │  │  + AUR Helper   │  │  (/proc, etc)   │
└─────────────────┘  └─────────────────┘  └─────────────────┘
```

---

## Project Structure

```
koompi/
├── Cargo.toml
├── README.md
├── LICENSE
├── .gitignore
├── config/
│   └── default.toml
├── src/
│   ├── main.rs                   # Entry point
│   ├── lib.rs                    # Library root
│   ├── cli/
│   │   ├── mod.rs
│   │   ├── commands.rs           # CLI command definitions
│   │   └── args.rs               # Argument parsing
│   │
│   ├── ai/                       # AI Inference Module
│   │   ├── mod.rs
│   │   ├── server.rs             # Inference server
│   │   ├── model.rs              # Model management
│   │   ├── tokenizer.rs          # Tokenization
│   │   ├── inference.rs          # Inference engine
│   │   ├── cache/
│   │   │   ├── mod.rs
│   │   │   └── kv_cache.rs       # KV cache
│   │   └── api/
│   │       ├── mod.rs
│   │       ├── routes.rs         # API routes
│   │       └── handlers.rs       # Request handlers
│   │
│   ├── pkg/                      # Package Manager Module
│   │   ├── mod.rs
│   │   ├── pacman.rs             # pacman wrapper
│   │   ├── aur.rs                # AUR helper (paru/yay)
│   │   ├── commands.rs           # Package commands
│   │   ├── search.rs             # Package search
│   │   ├── cache.rs              # Package cache management
│   │   └── safety.rs             # Safety checks
│   │
│   ├── sys/                      # System Utilities Module
│   │   ├── mod.rs
│   │   ├── info.rs               # System info
│   │   ├── health.rs             # Health checks
│   │   ├── disk.rs               # Disk analysis
│   │   └── memory.rs             # Memory analysis
│   │
│   ├── config/
│   │   ├── mod.rs
│   │   └── settings.rs           # Configuration
│   │
│   └── utils/
│       ├── mod.rs
│       ├── output.rs             # Pretty printing
│       └── progress.rs           # Progress bars
│
├── tests/
│   ├── ai_tests/
│   ├── pkg_tests/
│   └── sys_tests/
│
└── benches/
    └── inference_bench.rs
```

---

## Key Dependencies

```toml
[package]
name = "koompi"
version = "0.1.0"
edition = "2021"
description = "Unified tool for Arch Linux: AI inference + package management"
license = "MIT OR Apache-2.0"

[[bin]]
name = "koompi"
path = "src/main.rs"

[dependencies]
# Async runtime
tokio = { version = "1.35", features = ["full"] }

# Web framework (for AI server)
axum = { version = "0.7", features = ["json"] }
tower = "0.4"
tower-http = { version = "0.5", features = ["cors", "trace"] }

# Serialization
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# ML Framework (for AI)
candle-core = "0.4"
candle-nn = "0.4"
candle-transformers = "0.4"
tokenizers = { version = "0.15", features = ["http"] }
hf-hub = { version = "0.3", features = ["tokio"] }

# CLI
clap = { version = "4", features = ["derive", "env", "string"] }

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

# Error handling
anyhow = "1"
thiserror = "1"

# Terminal output
colored = "2"
indicatif = "0.17"              # Progress bars
tabled = "0.15"                 # Table formatting
dialoguer = "0.11"              # Interactive prompts

# System info
sysinfo = "0.30"
nix = { version = "0.27", features = ["fs", "process"] }

# Utilities
uuid = { version = "1", features = ["v4", "serde"] }
parking_lot = "0.12"
which = "5"                     # Find executables
dirs = "5"                      # User directories

[features]
default = ["cpu"]
cpu = []
cuda = ["candle-core/cuda"]
metal = ["candle-core/metal"]
```

---

## API Endpoints (AI Server)

### Chat Completions
```
POST /v1/chat/completions
```

**Request:**
```json
{
  "model": "llama-3.2-3b",
  "messages": [
    {"role": "user", "content": "Hello!"}
  ],
  "temperature": 0.7,
  "max_tokens": 150,
  "stream": false
}
```

**Response:**
```json
{
  "id": "chatcmpl-a1b2c3d4",
  "object": "chat.completion",
  "created": 1699896000,
  "model": "llama-3.2-3b",
  "choices": [
    {
      "index": 0,
      "message": {
        "role": "assistant",
        "content": "Hello! How can I help you today?"
      },
      "finish_reason": "stop"
    }
  ],
  "usage": {
    "prompt_tokens": 10,
    "completion_tokens": 8,
    "total_tokens": 18
  }
}
```

### List Models
```
GET /v1/models
```

### Health Check
```
GET /health
```

---

## Implementation Phases

### Phase 1: Foundation (Week 1-2)
- [ ] Project setup with Cargo workspace
- [ ] CLI structure with nested subcommands
- [ ] Configuration management
- [ ] Logging and pretty output utilities
- [ ] Basic `koompi sys info` command

### Phase 2: Package Manager (Week 3-5)
- [ ] pacman wrapper implementation
- [ ] Install/remove/update commands
- [ ] Search functionality
- [ ] AUR support (paru/yay integration)
- [ ] Safety checks and confirmations
- [ ] Progress bars and colored output

### Phase 3: AI Foundation (Week 6-7)
- [ ] Model loading (GGUF format)
- [ ] Tokenizer integration
- [ ] Basic inference with Candle
- [ ] CPU backend implementation

### Phase 4: AI API Layer (Week 8-9)
- [ ] Axum server setup
- [ ] Chat completions endpoint
- [ ] Streaming with SSE
- [ ] OpenAI-compatible types

### Phase 5: AI Optimization (Week 10-11)
- [ ] KV cache management
- [ ] Request batching
- [ ] Memory optimization
- [ ] Performance benchmarks

### Phase 6: Polish & Release (Week 12)
- [ ] Comprehensive testing
- [ ] Documentation
- [ ] Release binaries for Arch Linux
- [ ] AUR package submission

---

## Quality Requirements

### AI Module
| Metric | Target |
|--------|--------|
| Performance | 10+ tokens/sec on CPU for 3B models |
| Memory | Run 7B quantized model in <6GB RAM |
| Latency | First token response <500ms on CPU |

### Package Manager Module
| Metric | Target |
|--------|--------|
| Speed | No noticeable overhead vs pacman |
| Compatibility | 100% pacman command compatibility |
| Safety | Warn before dangerous operations |

### Overall
| Metric | Target |
|--------|--------|
| Binary Size | Release binary <40MB |
| Startup | CLI response <100ms |
| Memory | <50MB idle (AI server not running) |

---

## Testing Strategy

### AI Module
- Unit tests for tokenization, caching
- Integration tests for API endpoints
- Benchmarks for inference speed

### Package Manager Module
- Unit tests for command parsing
- Integration tests with pacman (mocked)
- Safety check tests

### System Module
- Unit tests for info gathering
- Integration tests on Arch Linux

---

## Success Metrics

- [ ] Successfully runs Llama 3.2 3B on 8GB RAM machine
- [ ] Compatible with OpenAI Python SDK
- [ ] All pacman operations work through koompi pkg
- [ ] AUR packages can be installed via koompi pkg
- [ ] Single binary deployment works
- [ ] Works on Arch Linux (primary target)

---

## Target Platform

- **Primary:** Arch Linux
- **Secondary:** Arch-based distros (Manjaro, EndeavourOS, Garuda)
- **Focus:** CPU performance first, GPU acceleration as optional feature

---

## Future Extensibility

```
koompi
├── ai                    # AI Inference
├── pkg                   # Package Manager
├── sys                   # System Utilities
├── backup                # Future: System backup
├── monitor               # Future: System monitoring
├── net                   # Future: Network tools
└── dev                   # Future: Development tools
```

---

## Notes for Implementation

1. Start with package manager module - it's simpler and provides immediate value
2. Use `std::process::Command` to invoke pacman, parse output
3. Detect paru/yay automatically for AUR support
4. For AI, use Candle as the ML framework foundation
5. Focus on CPU optimization first - SIMD, efficient memory access
6. The binary name is `koompi`, installable via AUR
7. Design with Arch Linux users as primary audience
8. Follow Rust best practices: proper error handling, documentation, testing
