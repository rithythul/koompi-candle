# koompi — Product Vision

> An AI-powered OS companion. One binary. Local-first intelligence. CLI + Desktop.

---

## 1. What Is koompi?

koompi is an AI-native operating system companion for KOOMPI OS (Arch Linux). It ships as a single Rust binary that puts a conversational AI agent at the center of the computing experience — managing packages, creating documents, controlling applications, and diagnosing system problems through natural language.

**Users type naturally. The AI figures out what to do.**

```
$ koompi

> install firefox and obs-studio
  sudo pacman -S firefox obs-studio
  Run this? [Y/n] ✓

> why is my boot so slow?
  Checking systemd-analyze... 12.3s total
  Bottleneck: NetworkManager-wait-online (4.2s)
  Fix: sudo systemctl disable NetworkManager-wait-online.service
  Run this? [Y/n]

> write me a resignation letter as a docx
  Creating document...
  ✓ Saved to ~/Documents/resignation-letter.docx

> trim video.mp4 from 1:30 to 3:45
  ffmpeg -i video.mp4 -ss 00:01:30 -to 00:03:45 -c copy output.mp4
  Run this? [Y/n] ✓
```

| Pillar | One-liner |
|--------|-----------|
| **Conversational Agent** | Natural language interface that understands the OS — not a chatbot, an agent that acts |
| **Local-First AI** | Production-grade LLM inference powered by candle — no Python, no Docker, privacy by default |
| **Cloud Hybrid** | `--local` for privacy, `--cloud` for frontier model power (Anthropic, OpenAI, etc.) |
| **Package Management** | Intuitive pacman + AUR wrapper with safety rails |
| **System Awareness** | Deep integration with systemd, pacman, hardware, services — model-agnostic Skill System injects OS knowledge into any LLM |
| **Document & File Creation** | Generate DOCX, PDF, spreadsheets, presentations from natural language |
| **App & Media Control** | FFmpeg pipelines, D-Bus app control, CLI tool orchestration |
| **Desktop App** | Tauri-powered chat GUI for all skill levels — not just terminal users |

---

## 2. Why koompi Exists

### Problem

Linux users — from beginners to experts — interact with the OS through memorized commands, man pages, and forum posts. Even simple tasks require knowing specific syntax: `pacman -Syu`, `systemctl status`, `ffmpeg -i`. There is no unified, intelligent interface that understands user intent and acts on it.

Meanwhile, AI coding assistants (Claude Code, GitHub Copilot) prove that conversational agents can be transformative — but they target developers and run on cloud APIs. Nobody is building an **OS-native AI agent** that:

- Runs locally on consumer hardware
- Understands system state (packages, services, disk, memory)
- Takes actions on behalf of users (install packages, create files, run commands)
- Works for **all skill levels**, not just programmers

### Solution

koompi puts an AI agent between users and the operating system:

- **"Just tell it what to do"** — Natural language in, actions out. No syntax to memorize.
- **"It knows the machine"** — Reads system state (packages, services, disk, memory, GPU) and gives contextual answers.
- **"Local-first, cloud-optional"** — Run 7B–70B models locally for privacy. Switch to `--cloud` for complex tasks.
- **"CLI and GUI"** — Power users get a terminal REPL. Others get a desktop chat app.
- **"One binary, zero deps"** — A single `cargo build --release`. No Python, no Node, no containers.
- **"It creates things"** — Documents, spreadsheets, PDFs from a sentence. FFmpeg commands from a description.
- **"KOOMPI OS native"** — Ships pre-installed on KOOMPI OS with a curated model. First-party experience.

---

## 3. Core Design Principles

| Principle | Manifestation |
|-----------|---------------|
| **Conversation-First** | The primary interface is natural language. `koompi` (bare) launches the agent REPL. Users just type. |
| **Agent, Not Chatbot** | The AI doesn't just answer — it proposes actions, asks confirmation, executes, and reports results. |
| **Local-First, Cloud-Optional** | Default is local inference. `--cloud` or config flag enables API providers when needed. |
| **Confirmation Gate** | Every destructive or side-effecting action requires explicit user approval. No silent execution. |
| **Smart Defaults** | Auto-detects hardware, recommends models, remembers last-used model. Zero-config first run. |
| **Progressive Disclosure** | Beginners type naturally. Power users use direct commands (`koompi install`, `koompi server`, etc.). |
| **Safety Rails** | Critical packages protected. Dangerous commands flagged. Dry-run available on everything. |
| **One Core, Two Faces** | CLI REPL and Desktop GUI share the exact same agent core. No feature divergence. |
| **Extensible Config** | TOML configuration at `~/.config/koompi/config.toml` with per-module sections. |

---

## 4. Target Audience

| Segment | Why koompi |
|---------|-----------|
| **KOOMPI OS users (all levels)** | Pre-installed AI companion that makes Linux approachable for everyone |
| **Arch Linux daily drivers** | Better UX over raw pacman; AI-powered troubleshooting and system management |
| **Non-technical users** | Natural language interface — no commands to memorize; desktop GUI for comfort |
| **Students & educators** | Document creation, system learning, AI tutor built into the OS |
| **AI hobbyists / researchers** | Run quantized LLMs locally without Python; OpenAI-compatible API |
| **Privacy-conscious users** | Full local inference — no telemetry, no data leaving the machine |
| **Content creators** | FFmpeg-powered media tasks through natural language |

Primary: KOOMPI OS. Secondary: Arch Linux and Arch-based distributions (Manjaro, EndeavourOS, Garuda).

---

## 5. Feature Map

### 5.1 AI Inference Engine (`koompi server`)

A production-grade inference server built on [Hugging Face candle](https://github.com/huggingface/candle).

| Capability | Details |
|------------|---------|
| **Model formats** | GGUF (quantized — Q4, Q5, Q8) and SafeTensors (full-precision FP16/FP32) |
| **Architectures** | Llama 2/3, CodeLlama, Mistral, Phi-3 — dispatched through a unified `ModelBackend` enum |
| **Inference pipeline** | Tokenize → Prefill (full prompt in one forward pass) → Autoregressive decode loop → Streaming token emission |
| **Sampling** | Temperature, Top-K, Top-P (nucleus), repetition penalty — composable via `LogitsProcessor` |
| **Chat templates** | Llama 2, Llama 3, Mistral, ChatML — auto-detected from tokenizer vocabulary |
| **API** | OpenAI-compatible REST: `POST /v1/chat/completions`, `GET /v1/models`, `GET /health` |
| **Streaming** | Server-Sent Events (SSE) with `[DONE]` sentinel — works directly with the OpenAI Python SDK |
| **Auth** | Optional Bearer token authentication (`--api-key`) |
| **Devices** | CPU (default, SIMD-optimized via candle), CUDA (`--features cuda`), Metal (`--features metal`) |

**Inference Pipeline Diagram:**

```
User Prompt
    ↓
TokenizerWrapper.encode()         →  token IDs
    ↓
ModelBackend.forward(prompt, 0)   →  logits (prefill)
    ↓
LogitsProcessor.sample(logits)    →  first token
    ↓
  ┌────────────────────────────────────┐
  │  Autoregressive Decode Loop        │
  │  ModelBackend.forward(token, pos)  │
  │  LogitsProcessor.sample(logits)    │
  │  Check EOS / stop sequences        │
  │  Emit token via callback / SSE     │
  └──────────────┬─────────────────────┘
                 ↓
TokenizerWrapper.decode()         →  generated text
```

### 5.2 Conversational Agent (`koompi` — Primary Interface)

The core experience. Users launch `koompi` (bare) and enter a conversational REPL. The AI classifies intent, proposes actions, asks for confirmation, executes, and reports results — all through natural language. The **Skill System** injects structured domain knowledge so any model — local or cloud, 1B or 70B — can correctly manage Arch Linux.

| Feature | Description |
|---------|-------------|
| **Agent REPL** | `koompi` launches an interactive session. Users type naturally; the AI routes to the right action. |
| **Single-shot shortcut** | `koompi ask "why is my boot slow"` — one question, one answer, exit. Convenience alias for scripting. |
| **Skill-augmented prompt** | Per-message skill selection injects relevant domain knowledge (pacman flags, systemd patterns, etc.) into the LLM prompt. Model-agnostic — works with any model. |
| **Action parser** | Parses ```action blocks from LLM output — 18 action types (shell, pkg, sys, file, model, net). |
| **Skill validation** | Before execution, relevant skills validate proposed actions: Ok / Warn / Suggest / Reject. Catches partial upgrades, dangerous rm commands, critical service masking. |
| **Confirmation gate** | Every destructive or side-effecting action is shown to users for approval before execution. Three safety levels: Safe, Confirm, Dangerous. |
| **Action executor** | Runs confirmed actions: shell commands, package ops, file creation, system queries. Results fed back to conversation. |
| **Post-action hints** | Skills provide follow-up guidance after execution (reboot after kernel update, AUR suggestion for missing packages). |
| **System context (automatic)** | Every turn automatically includes system state: OS, kernel, disk, memory, failed services, installed packages. |
| **Conversation memory** | Multi-turn history with sliding window. The agent remembers what was discussed and what actions were taken. |
| **Slash commands** | `/clear`, `/model`, `/skills`, `/swap`, `/help` — inline session controls. |
| **`--local` / `--cloud`** | Users choose inference backend: local candle engine (privacy) or cloud API (power). |

**Agent Action Format:**

The LLM emits structured actions within its response:

```
<action type="shell">sudo pacman -S firefox</action>
<action type="file" path="~/Documents/letter.docx" format="docx">Dear Manager...</action>
<action type="answer">The boot takes 12.3s because NetworkManager-wait-online is slow.</action>
```

The Rust agent core parses these tags, displays the plan, collects user confirmation, and executes.

### 5.2.1 Skill System (Model-Agnostic Knowledge Layer)

LLMs — especially small local models — lack deep knowledge of Arch Linux internals. The Skill System solves this by injecting structured domain expertise into every prompt, making koompi **model-agnostic**. Any model — from a 1.5B Qwen to a 70B Llama — receives the same expert knowledge about pacman, systemd, filesystems, and networking.

**How skills participate in every conversation turn:**

1. **Selection** — `SkillRegistry.select(input)` uses keyword matching (not LLM) to find relevant skills
2. **Knowledge injection** — Selected skills inject structured context (flags, best practices, troubleshooting) into the LLM prompt before generation
3. **Validation** — After the LLM proposes an action, relevant skills validate it (catch partial upgrades, dangerous commands)
4. **Post-action hints** — After execution, skills analyze output and suggest follow-ups (reboot after NVIDIA, try AUR for missing packages)

| Skill Pack | Domain | Key Knowledge |
|------------|--------|---------------|
| **ArchLinux** | General Arch Linux | Directory layout (`/etc/pacman.conf`, `/var/cache/pacman/pkg/`), config locations, common troubleshooting (lock files, keyring, conflicts), NVIDIA drivers, PipeWire audio, WiFi (NM/iwd) |
| **Pacman** | Package management | All flags (-S, -R, -Q, -U, -F) with every variant, critical rules (never partial upgrade), AUR helpers (paru/yay), pacman.conf options |
| **Systemd** | Service management | systemctl operations, journalctl queries, timer creation, targets/runlevels, unit file paths, common issues |
| **Filesystem** | Disk & file operations | df/du/ncdu/lsblk, chmod/chown with common modes, mounting/fstab, mkfs (ext4/btrfs/fat32), btrfs specifics |
| **Networking** | Network diagnostics | nmcli, iwd, ip commands, resolvectl/dig, ping/traceroute/mtr/ss, nftables/ufw, SSH |

**Safety validations built into skills:**
- Pacman: **rejects** partial upgrades (`pacman -Sy` without `-u`); warns about `-Rdd`
- Filesystem: **rejects** `rm -rf /` and `chmod 777 /`; warns about `dd` and `mkfs`
- Systemd: **warns** about masking critical services (dbus, logind, NetworkManager)

**Extensibility:** Implement the `Skill` trait and register with `SkillRegistry`. Planned skill packs: Docker, Git, Bluetooth, Wayland, BTRFS snapshots, Flatpak.

### 5.3 Model Manager (`koompi models`)

Unified model lifecycle management. Handles discovery, download, loading, unloading, and hot-swapping.

| Feature | Description |
|---------|-------------|
| **Hardware detection** | Auto-detects RAM, GPU (NVIDIA/AMD/Intel), VRAM, CPU cores. Recommends models that fit. |
| **Curated registry** | Ships with a tested `models.json` catalog of recommended GGUF models for each hardware tier. |
| **First-run wizard** | On first launch with no models, displays recommended models and offers one-click download. |
| **Download with progress** | HuggingFace Hub download with progress bar, resume support for interrupted downloads. |
| **Load / unload** | `koompi models run <model>` loads into RAM. `koompi models stop` frees memory. |
| **Hot-swap** | Switch models mid-session: unload current, load new. Conversation history preserved. |
| **Auto-load** | Remembers last-used model. On subsequent launches, loads it automatically. |
| **Daemon mode** | `koompi models run <model> -d` — run as background process, accessible via API. |
| **Status** | `koompi models status` — shows active model, RAM usage, tokens/sec. |
| **Delete** | `koompi models remove <model>` — removes from disk with confirmation. |
| **HuggingFace search** | `koompi models search <query>` — search HuggingFace for GGUF models. |

### 5.4 Cloud Provider Integration

Users can configure cloud AI providers for `--cloud` mode when frontier model capability is needed.

| Feature | Description |
|---------|-------------|
| **Provider support** | Anthropic (Claude), OpenAI (GPT-4), and any OpenAI-compatible API endpoint. |
| **Configuration** | `koompi config set cloud.provider anthropic` and `koompi config set cloud.api_key sk-ant-...` |
| **Seamless switching** | Same agent prompt, same action format. Only the inference backend changes. |
| **Fallback** | Optionally auto-fallback to cloud when local model struggles (e.g., very long context). |

### 5.5 Document & File Creation

The agent creates files from natural language descriptions.

| Format | Method | Example |
|--------|--------|---------|
| **Markdown** | Direct write | "write meeting notes" → `notes.md` |
| **DOCX** | AI generates Markdown → convert via `pandoc` or `docx-rs` | "write a resignation letter as docx" → `letter.docx` |
| **PDF** | Markdown → `typst` or `pandoc` | "create a project report as PDF" → `report.pdf` |
| **CSV / XLSX** | AI generates structured data → write with `rust_xlsxwriter` | "make a budget spreadsheet" → `budget.xlsx` |
| **Slides** | Markdown → `marp` or `typst` | "create presentation slides about Rust" → `slides.pdf` |
| **Code files** | Direct write | "create a Python script that sorts files by date" → `sort_files.py` |
| **Config files** | Direct write | "generate an nginx config for a reverse proxy" → `nginx.conf` |

### 5.6 App & Media Control (Tool Registry)

The agent orchestrates installed CLI tools and system services.

| Domain | Tools | Example |
|--------|-------|---------|
| **Video/Audio** | FFmpeg | "trim video from 1:30 to 3:45", "convert to mp4", "extract audio" |
| **Images** | ImageMagick | "resize all images to 800px wide", "convert PNG to JPEG" |
| **System services** | systemctl | "restart nginx", "enable bluetooth", "check failed services" |
| **Files** | find, fd, rg | "find all large files in home", "search for TODO in project" |
| **Archives** | tar, zip, 7z | "compress this folder", "extract archive.tar.gz" |
| **Networking** | curl, wget, ssh | "download this file", "check if port 8080 is open" |
| **Desktop apps** | D-Bus, xdg-open | "open this PDF", "take a screenshot" (via D-Bus / CLI wrappers) |

The agent maps user intent to the right tool and generates the correct command. The tool registry is extensible — users can add custom tool mappings in config.

### 5.7 Built-in AI Assistant (Legacy — kept as shortcuts)

Retained for backward compatibility and quick one-off queries.

| Feature | Description |
|---------|-------------|
| **Single-shot Q&A** | `koompi ask "how to fix broken pacman keyring"` — loads a model, generates, exits |
| **Interactive chat** | `koompi chat` — multi-turn conversation (now launches the full agent REPL) |
| **System context injection** | `--with-context` gathers live system state and injects into prompt |

### 5.8 Package Management (`koompi install`, `koompi remove`, `koompi update`, …)

An intuitive wrapper around pacman with AUR helper integration.

| Command | pacman equivalent | Extra features |
|---------|-------------------|----------------|
| `koompi install foo` | `sudo pacman -S foo` | AUR mode (`--aur`), verbose output, colored progress |
| `koompi remove foo` | `sudo pacman -R foo` | Safety checks for critical packages, `--with-deps` (-Rns), `--purge` |
| `koompi update` | `sudo pacman -Syu` | AUR updates (`--aur`), dry-run mode, per-package updates |
| `koompi search foo` | `pacman -Ss foo` | AUR search, combined search (`--all`), AI model search (`--models`) |
| `koompi info foo` | `pacman -Si foo` | System info fallback, AI system info (`--ai`), dependency tree (`--deps`) |
| `koompi list` | `pacman -Q` | Model listing (`--models`), sort by size, export to file, explicit-only |
| `koompi clean` | `sudo pacman -Sc` | Aggressive clean, dry-run |
| `koompi orphan` | `pacman -Qdt` | Auto-remove with confirmation |

**AUR integration:** Auto-detects paru or yay; configurable via `[pkg] aur_helper` in config.

**Safety:** 15+ critical packages are protected with removal warnings (base, linux, systemd, glibc, pacman, bash, coreutils, etc.).

### 5.9 System Utilities (`koompi sys`)

| Command | Description |
|---------|-------------|
| `koompi sys info` | OS, kernel, hostname, CPU (model/cores/frequency), memory/swap, GPU detection |
| `koompi sys health` | Multi-point health check: disk space, memory, pacman DB integrity, failed systemd services, orphan packages, keyring status |
| `koompi sys disk` | Disk usage analysis |
| `koompi sys memory` | Memory usage breakdown |
| `koompi sys optimize` | Actionable optimization tips based on current system state |

### 5.10 Configuration (`koompi config`)

| Command | Description |
|---------|-------------|
| `koompi config init` | Bootstrap `~/.config/koompi/config.toml` with sensible defaults |
| `koompi config set ai.port 8080` | Dot-notation key-value mutation |
| `koompi config get ai.port` | Read a single config value |

**Config sections:** `[general]` (log level), `[ai]` (host, port, context length, temperature, model directory), `[pkg]` (AUR toggle, helper preference, confirm, color), `[sys]` (health warnings).

### 5.11 System Backup (`koompi backup`)

| Command | Description |
|---------|-------------|
| `koompi backup create [--dots] [--name X]` | Snapshot package lists, configs, dotfiles |
| `koompi backup restore <name> [--dry-run]` | Restore packages, config, and dotfiles |
| `koompi backup list [--verbose]` | List available backups |
| `koompi backup diff <name>` | Compare current system state with a backup |

Backups are stored in `~/.local/share/koompi/backups/`, each containing package lists (official + AUR), pacman.conf, koompi config, systemd user units, system metadata (JSON), and optionally dotfiles/config directories.

### 5.12 Real-time Monitoring (`koompi monitor`)

| Command | Description |
|---------|-------------|
| `koompi monitor dashboard` | Live dashboard: CPU, memory, top processes |
| `koompi monitor cpu` | Per-core CPU utilisation bars |
| `koompi monitor mem` | Memory & swap usage with progress bars |
| `koompi monitor proc [--mem] [-n 15]` | Top processes by CPU or memory |
| `koompi monitor io` | Disk I/O statistics (reads/writes per second) |

All monitor subcommands accept `--interval` (ms) and `--count` for refresh control.

### 5.13 Network Diagnostics (`koompi net`)

| Command | Description |
|---------|-------------|
| `koompi net status` | Network interfaces, IPs, gateway, DNS servers |
| `koompi net ping <host>` | ICMP ping with coloured output |
| `koompi net dns <host> [--verbose]` | DNS resolution (stdlib + dig/drill) |
| `koompi net ports [--all]` | Open/listening ports via `ss` |
| `koompi net speed` | Download bandwidth + latency test |
| `koompi net trace <host>` | Traceroute / tracepath |

### 5.14 Development Tooling (`koompi dev`)

| Command | Description |
|---------|-------------|
| `koompi dev env` | Detect compilers, runtimes, build tools, editors |
| `koompi dev clean [path] [--dry-run]` | Remove build artifacts (target/, node_modules/, …) |
| `koompi dev deps [--install]` | Check/install essential dev packages |
| `koompi dev init <template> <name>` | Scaffold a new project (rust, python, node, c, cpp, go) |

---

### 5.15 Desktop Application (Tauri)

A GUI chat interface powered by Tauri v2 (Rust backend + Svelte frontend). Shares the exact same agent core as the CLI.

| Feature | Description |
|---------|-------------|
| **Chat UI** | Message bubbles, Markdown rendering, code blocks with "Run" button, file previews |
| **Model Manager UI** | Visual model browser — downloaded models, recommended models, download progress, start/stop |
| **Settings panel** | Cloud provider configuration, default model selection, inference parameters |
| **File previews** | Created documents shown inline with "Open" button |
| **Progress indicators** | Streaming responses, download progress, command execution status |
| **System tray** | Optional background mode — agent accessible from system tray icon |

---

## 6. CLI Quick Reference

```
koompi                                          # Launch agent REPL (primary interface)
│
├─ (bare)             [--local|--cloud]          # Conversational agent
├─ ask <question>     [--model] [--local|--cloud]# One-shot question
├─ chat               [--model] [--system-prompt]# Interactive chat (alias for bare)
│
├─ models                                        # List downloaded models
├─ models download <model>                       # Download from HuggingFace
├─ models run <model> [-d]                       # Load model (optionally as daemon)
├─ models stop                                   # Unload model / stop daemon
├─ models status                                 # Show active model + memory usage
├─ models remove <model>                         # Delete model from disk
├─ models search <query>                         # Search HuggingFace
│
├─ server <model> [--host] [--port] ...          # Start OpenAI-compatible API server
│
├─ install <pkg...> [--aur] [--verbose]          # Package install
├─ remove <pkg...> [--with-deps] [--purge]       # Package remove
├─ update [pkg...] [--aur] [--dry-run]           # System / package update
├─ search <query> [--aur|--all|--models]         # Search packages or models
├─ info [name] [--ai] [--deps] [--installed]     # Package / system / AI info
├─ list [--models] [--explicit] [--size]         # List packages or models
├─ clean [--aggressive] [--dry-run]              # Clean package cache
├─ orphan [--remove] [--confirm]                 # Orphan package management
│
├─ sys info | health | optimize | disk | memory  # System utilities
├─ config init | set | get                       # Configuration management
│
├─ backup create | restore | list | diff         # System backup / restore
├─ monitor dashboard | cpu | mem | proc | io     # Real-time monitoring
├─ net status | ping | dns | ports | speed       # Network diagnostics
└─ dev env | clean | deps | init                 # Development tooling
```

Short aliases: `i` = install, `r` = remove, `u` = update, `s` = search, `ls` = list, `serve` = server, `mon` = monitor.

---

## 7. Architecture

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                              koompi                                          │
│                                                                              │
│  ┌─────────────────────┐     ┌─────────────────────┐                        │
│  │  CLI REPL (terminal)│     │  Desktop App (Tauri) │                        │
│  │  - Agent REPL       │     │  - Chat UI (Svelte)  │                        │
│  │  - Direct commands  │     │  - Model Manager UI  │                        │
│  │  - One-shot ask     │     │  - Settings panel    │                        │
│  └────────┬────────────┘     └────────┬─────────────┘                        │
│           │                           │                                      │
│           ▼                           ▼                                      │
│  ┌────────────────────────────────────────────────────────┐                  │
│  │                    Agent Core                          │                  │
│  │  - System prompt (intent classification + actions)     │                  │
│  │  - Action parser (```action blocks)                    │                  │
│  │  - Confirmation gate (Safe / Confirm / Dangerous)      │                  │
│  │  - Action executor (18 action types)                   │                  │
│  │  - Conversation memory (sliding window)                │                  │
│  └───────────────────┬────────────────────────────────────┘                  │
│                      │                                                       │
│  ┌───────────────────▼────────────────────────────────────┐                  │
│  │              Skill System (Model-Agnostic)             │                  │
│  │  - SkillRegistry: selects relevant skills per input    │                  │
│  │  - Knowledge injection: domain context → LLM prompt    │                  │
│  │  - Command templates: pre-validated OS commands        │                  │
│  │  - Action validation: pre-exec safety checking         │                  │
│  │  - Post-action hints: follow-up guidance               │                  │
│  │                                                        │                  │
│  │  Built-in skills:                                      │                  │
│  │  ┌──────────┐ ┌────────┐ ┌─────────┐ ┌────────────┐   │                  │
│  │  │ArchLinux │ │ Pacman │ │ Systemd │ │ Filesystem │   │                  │
│  │  └──────────┘ └────────┘ └─────────┘ └────────────┘   │                  │
│  │  ┌────────────┐ ┌───────────┐ ┌─────────────────────┐ │                  │
│  │  │ Networking │ │  Custom   │ │  User skill packs   │ │                  │
│  │  └────────────┘ └───────────┘ └─────────────────────┘ │                  │
│  └────────────────────┬───────────────────────────────────┘                  │
│                       │                                                      │
│           ┌───────────┴──────────┐                                           │
│           ▼                      ▼                                           │
│  ┌─────────────────┐   ┌──────────────────┐                                 │
│  │  Local Inference │   │  Cloud Provider  │                                 │
│  │  (candle engine) │   │  (HTTP client)   │                                 │
│  │  --local         │   │  --cloud         │                                 │
│  └────────┬─────────┘   └─────────┬────────┘                                │
│           │                       │                                          │
│  ┌────────▼─────────────────┐     │   ┌────────────────────────────────┐     │
│  │  Model Manager           │     │   │  Context Engine               │     │
│  │  - Registry (curated)    │     │   │  - System state (sysinfo)     │     │
│  │  - Download (HF Hub)     │     │   │  - Package state (pacman)     │     │
│  │  - Load / unload / swap  │     │   │  - Service state (systemd)    │     │
│  │  - Hardware profiler     │     │   │  - Session state (cwd, files) │     │
│  └──────────────────────────┘     │   └────────────────────────────────┘     │
│                                   │                                          │
│  ┌─────────────────────────────────────────────────────────────────────────┐ │
│  │  Existing Modules                                                      │ │
│  │  pkg/ (pacman+AUR) │ sys/ (health,disk,mem) │ backup/ │ monitor/ │ ... │ │
│  └─────────────────────────────────────────────────────────────────────────┘ │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────────┐ │
│  │  Tool Registry (FFmpeg, ImageMagick, systemctl, find, tar, curl, ...)  │ │
│  └─────────────────────────────────────────────────────────────────────────┘ │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────────┐ │
│  │  File Creator (Markdown, DOCX via pandoc/docx-rs, PDF via typst, CSV)  │ │
│  └─────────────────────────────────────────────────────────────────────────┘ │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────────┐ │
│  │  HTTP Layer (axum) — POST /v1/chat/completions, GET /v1/models, ...    │ │
│  └─────────────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Skill System — Model-Agnostic Knowledge Injection

The Skill System is the key architectural innovation. LLMs — especially small local models — lack deep knowledge of Arch Linux, pacman internals, systemd nuances, and distribution-specific patterns. Rather than depending on the model to "know" the OS, koompi injects structured domain knowledge into every prompt through a **model-agnostic skill layer**.

**Why this matters:** A 1.5B parameter model that has never seen an Arch Linux wiki page can still correctly suggest `pacman -S firefox` — because the Pacman skill injects comprehensive flag reference, best practices, and troubleshooting patterns directly into the prompt context. Any model — local or cloud, 1B or 70B — gets the same expert knowledge.

**How it works:**

```
User Input: "install firefox"
       │
       ▼
┌─────────────────────────────┐
│  SkillRegistry.select()     │  ← keyword matching, no LLM needed
│  Relevant: [pacman, arch]   │
└──────────────┬──────────────┘
               ▼
┌─────────────────────────────┐
│  build_context()            │  ← combines knowledge from selected skills
│  Pacman flags, Arch layout, │
│  best practices, warnings   │
└──────────────┬──────────────┘
               ▼
┌─────────────────────────────┐
│  Inject into LLM prompt     │  ← knowledge appears before <|assistant|>
│  System prompt + skill ctx  │
│  + user history + input     │
└──────────────┬──────────────┘
               ▼
┌─────────────────────────────┐
│  LLM generates response     │  ← any model, informed by skill knowledge
│  "```action shell           │
│   sudo pacman -S firefox"   │
└──────────────┬──────────────┘
               ▼
┌─────────────────────────────┐
│  skill.validate(action)     │  ← pre-execution safety check
│  Ok / Warn / Suggest / Reject│
└──────────────┬──────────────┘
               ▼
┌─────────────────────────────┐
│  confirm_action() + execute │
└──────────────┬──────────────┘
               ▼
┌─────────────────────────────┐
│  post_action_hints()        │  ← follow-up guidance from skills
│  "NVIDIA: reboot required"  │
└─────────────────────────────┘
```

**The `Skill` trait:**

```rust
pub trait Skill: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn relevance(&self, input: &str) -> f32;           // keyword-based scoring
    fn knowledge_context(&self) -> String;              // structured domain knowledge
    fn command_templates(&self) -> Vec<CommandTemplate>; // pre-validated commands
    fn validate(&self, action: &Action) -> ValidationResult;
    fn post_action_hint(&self, action: &Action, output: &str) -> Option<String>;
}
```

**Built-in skill packs:**

| Skill | Keywords | Knowledge Injected |
|-------|----------|--------------------|
| **ArchLinux** | arch, linux, kernel, mkinitcpio, grub, ... | Directory layout, config file locations, troubleshooting patterns, NVIDIA drivers, audio (PipeWire), WiFi (NM/iwd) |
| **Pacman** | pacman, install, remove, update, package, ... | All operation flags (-S, -R, -Q, -U, -F) with every variant, critical rules (never partial upgrade), AUR helpers, pacman.conf |
| **Systemd** | systemd, service, systemctl, journal, timer, ... | Service management, journalctl queries, timer creation, targets/runlevels, unit file locations |
| **Filesystem** | disk, mount, permission, chmod, btrfs, ... | Disk usage tools, permission modes, mounting/fstab, filesystem creation, btrfs specifics |
| **Networking** | network, wifi, dns, ip, firewall, ssh, ... | NetworkManager (nmcli), iwd, iproute2, DNS diagnostics, firewall (nftables/ufw), SSH |

**Validation examples:**
- Pacman skill **rejects** partial upgrades (`pacman -Sy` without `-u`) — common Arch footgun
- Filesystem skill **rejects** `rm -rf /` and `chmod 777 /`
- Systemd skill **warns** about masking critical services (dbus, logind, NetworkManager)

**Post-action hint examples:**
- After NVIDIA driver install: "Reboot required for NVIDIA driver to take effect"
- After `pacman` "target not found": "Package not in official repos — try AUR: `paru -S <pkg>`"
- After kernel update: "A reboot is recommended to run the new kernel"

**Extensibility:** New skills are added by implementing the `Skill` trait and registering with `SkillRegistry`. Future skill packs: Docker, Git, Bluetooth, Wayland, BTRFS snapshots, Flatpak.

### Source Layout

```
src/
├── main.rs                    Entry point — CLI parse + dispatch
├── lib.rs                     Library root (pub mod declarations)
├── cli/
│   └── commands.rs            CLI definitions (Commands enum, ModelCommands, etc.)
├── agent/                     ★ Conversational agent core
│   ├── mod.rs                 Module declarations
│   ├── prompt.rs              System prompt + context gathering
│   ├── action.rs              Action enum (18 types), SafetyLevel, parser
│   ├── executor.rs            Execute actions (shell, file, pkg, sys, model, net)
│   ├── context.rs             Conversation memory (sliding window)
│   ├── tools.rs               Extensible tool registry (17 built-in tools)
│   ├── repl.rs                CLI REPL loop with skill orchestration
│   └── skills/                ★ Model-agnostic knowledge injection
│       ├── mod.rs             Skill trait, SkillRegistry, keyword_score()
│       ├── archlinux.rs       Arch Linux domain knowledge + validation
│       ├── pacman.rs          pacman flag reference + troubleshooting
│       ├── systemd.rs         systemd service/journal/timer knowledge
│       ├── filesystem.rs      Permissions, mounting, btrfs, disk tools
│       └── networking.rs      NM, iwd, iproute2, DNS, firewall, SSH
├── ai/
│   ├── inference.rs           InferenceEngine — prefill + autoregressive decode
│   ├── model_loader.rs        ModelBackend enum, format detection, HF resolution
│   ├── model_manager.rs       ★ Download / load / unload / swap / status
│   ├── hardware.rs            ★ Hardware detection + model recommendations
│   ├── registry.rs            ★ Curated model catalog (12 models, 5 tiers)
│   ├── first_run.rs           ★ First-run wizard with hardware-aware picks
│   ├── sampler.rs             LogitsProcessor — temperature, top-k, top-p
│   ├── tokenizer.rs           TokenizerWrapper, ChatTemplate, chat formatting
│   ├── server.rs              Axum HTTP server, AppState, startup
│   ├── assistant.rs           Legacy ask() / chat() — wraps agent core
│   ├── model.rs               download_model(), list_models(), benchmark
│   ├── batch.rs               Batch scheduler for concurrent requests
│   ├── gpu.rs                 GPU detection and configuration
│   ├── api/
│   │   ├── mod.rs             OpenAI-compatible types (serde)
│   │   ├── handlers.rs        Endpoint handlers
│   │   └── routes.rs          Axum router
│   └── cache/
│       └── kv_cache.rs        KV cache utilities
├── creator/                   ★ PLANNED — file/document creation
│   ├── mod.rs                 Creator dispatch
│   ├── markdown.rs            Markdown writer
│   ├── docx.rs                DOCX generation (pandoc or docx-rs)
│   ├── pdf.rs                 PDF generation (typst or pandoc)
│   ├── spreadsheet.rs         CSV/XLSX generation
│   └── slides.rs              Presentation generation
├── tools/                     ★ PLANNED — tool registry
│   ├── mod.rs                 Tool registry + dispatch
│   ├── registry.rs            Tool definitions, intent mapping
│   ├── ffmpeg.rs              FFmpeg command generation
│   ├── imagemagick.rs         ImageMagick command generation
│   └── dbus.rs                D-Bus app control (future)
├── pkg/                       Package management (pacman + AUR)
├── sys/                       System utilities (info, health, disk, memory)
├── config/                    Configuration management (TOML)
├── backup/                    System backup / restore
├── monitor/                   Real-time monitoring
├── net/                       Network diagnostics
├── dev/                       Development tooling
└── utils/                     Shared utilities (output, progress)
```

---

## 8. Technology Stack

| Layer | Technology | Purpose |
|-------|-----------|---------|
| Language | Rust 2021 edition | Performance, safety, single-binary output |
| ML Framework | candle-core / candle-nn / candle-transformers 0.8 | Model loading, tensor ops, architecture impls |
| Tokenization | HuggingFace tokenizers 0.15 | BPE/Unigram tokenization, chat templates |
| Model Hub | hf-hub 0.3 | Download and cache HuggingFace models |
| HTTP Server | axum 0.7 + tower + tower-http | Async REST API, CORS, tracing middleware |
| HTTP Client | reqwest 0.12 | Cloud provider API calls (--cloud mode) |
| Streaming | tokio-stream + async-stream + futures | SSE for streaming token generation |
| CLI | clap 4 (derive) | Argument parsing, subcommands, env vars |
| Async Runtime | tokio (full) | Async I/O for server, downloads, cloud API |
| System Info | sysinfo 0.30 + nix 0.27 | CPU, memory, disk, GPU, process introspection |
| Document Gen | pandoc (external) or typst (Rust-native) | DOCX, PDF, slides conversion |
| Spreadsheets | rust_xlsxwriter (future) | XLSX/CSV generation |
| Desktop App | Tauri v2 + Svelte (future) | Cross-platform desktop GUI |
| Serialization | serde + serde_json + toml | JSON API types, TOML config, models.json |
| Terminal UX | colored + indicatif + tabled + dialoguer | Colors, spinners, tables, interactive prompts |
| Error Handling | anyhow + thiserror | Ergonomic error propagation |
| Logging | tracing + tracing-subscriber | Structured, filterable logging |

**Feature flags:** `default = ["cpu"]`, `cuda`, `metal` — compile-time backend selection.

**Release profile:** `opt-level = 3`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"` — optimized for binary size and throughput.

---

## 9. Quality Targets

### AI Module

| Metric | Target |
|--------|--------|
| Throughput | ≥ 10 tokens/sec on CPU for 3B parameter models |
| Memory | Run 7B quantized model in < 6 GB RAM |
| First-token latency | < 500 ms on CPU |
| API compatibility | Full OpenAI Python SDK interoperability |
| Agent reliability | Actions correctly parsed ≥ 95% of the time with recommended models |

### Package Manager

| Metric | Target |
|--------|--------|
| Overhead | No perceptible latency vs raw pacman |
| Compatibility | 100% pacman operation mapping |
| Safety | Warn before removing any of 15+ critical system packages |

### Agent

| Metric | Target |
|--------|--------|
| Intent accuracy | Correct action type (shell/file/answer/package) ≥ 90% with 7B models |
| Confirmation UX | Every side-effecting action shown before execution — zero silent mutations |
| Response time | First token within 1s on local, within 500ms on cloud |

### Overall

| Metric | Target |
|--------|--------|
| Binary size (release) | < 50 MB (increased for agent + creator + tools modules) |
| CLI startup | < 100 ms (agent REPL, before model load) |
| Model load time | < 5s for 7B GGUF on SSD |
| Idle memory (no model) | < 50 MB |

---

## 10. Supported Models

| Family | Formats | Notes |
|--------|---------|-------|
| Qwen 2.5 | GGUF (quantized) | Recommended default model for agent tasks |
| Llama 3 / 3.x | GGUF, SafeTensors | Strong general-purpose; full chat template support |
| DeepSeek Coder V2 | GGUF | Recommended for code-heavy tasks |
| Mistral / Mixtral | GGUF, SafeTensors | Balanced quality/speed |
| Phi-3 | GGUF (quantized) | Lightweight, good for low-RAM systems |
| CodeLlama | GGUF, SafeTensors | Code-focused variant of Llama |
| ChatML-based models | Any | Auto-detected via `<|im_start|>` token presence |

**Recommended by hardware tier:**

| System RAM | Recommended Model | Size |
|------------|-------------------|------|
| 4-8 GB | Llama-3.2-3B-Instruct-Q4 | ~2 GB |
| 8-16 GB | Qwen2.5-7B-Instruct-Q5_K_M | ~5 GB |
| 16-32 GB | Qwen2.5-14B-Instruct-Q5 or Mistral-7B-Q8 | ~10 GB |
| 32-64 GB | Llama-3-70B-Instruct-Q4 or Qwen2.5-72B-Q4 | ~40 GB |
| GPU (8GB+ VRAM) | Same models with CUDA/Metal acceleration | — |

Model resolution order: direct file path → direct directory → `~/.local/share/koompi/models/` → HuggingFace Hub download/cache.

---

## 11. Roadmap

### Phase 1 — Foundation (Complete ✓)
- [x] Project scaffolding (Cargo workspace, feature flags, release profile)
- [x] Flat CLI structure with clap derive (Commands enum, aliases)
- [x] TOML configuration management (`~/.config/koompi/config.toml`)
- [x] Logging (tracing) and pretty terminal output (colored, indicatif)
- [x] `koompi sys info` / `health` / `disk` / `memory` / `optimize`

### Phase 2 — Package Manager (Complete ✓)
- [x] pacman wrapper (`run_pacman`, `run_pacman_sudo`, output capture)
- [x] Install / remove / update / search / info / list / clean / orphan
- [x] AUR helper auto-detection and integration (paru / yay)
- [x] Critical-package safety checks
- [x] Colored output and progress indicators

### Phase 3 — AI Foundation (Complete ✓)
- [x] Model format detection (GGUF / SafeTensors)
- [x] Multi-architecture `ModelBackend` (Llama, Mistral, QuantizedLlama, QuantizedPhi3)
- [x] `TokenizerWrapper` with chat template auto-detection
- [x] `LogitsProcessor` — temperature, top-k, top-p, repetition penalty
- [x] `InferenceEngine` — prefill + autoregressive decode with streaming callback

### Phase 4 — AI API & Server (Complete ✓)
- [x] Axum server with CORS and tracing middleware
- [x] `POST /v1/chat/completions` (streaming SSE + non-streaming JSON)
- [x] `GET /v1/models`, `GET /health`
- [x] API key authentication
- [x] OpenAI-compatible request/response types
- [x] Continuous batching for concurrent server requests

### Phase 5 — AI Assistant (Complete ✓)
- [x] `koompi ask` — single-shot Q&A with local LLM
- [x] `koompi chat` — interactive multi-turn conversation
- [x] Arch Linux expert system prompt
- [x] Live system context injection (`--with-context`)
- [x] HuggingFace model download (`koompi download`)

### Phase 6 — Extensions (Complete ✓)
- [x] System backup / restore (`koompi backup`)
- [x] Real-time monitoring (`koompi monitor`)
- [x] Network diagnostics (`koompi net`)
- [x] Development tooling (`koompi dev`)

---

### Phase 7 — Model Manager (Complete ✓)
- [x] **T7.1** Hardware profiler (`ai/hardware.rs`) — HardwareProfile, HardwareTier, detect()
- [x] **T7.2** Curated model registry (`ai/registry.rs`) — 12 models across 5 tiers
- [x] **T7.3** Model manager core (`ai/model_manager.rs`) — download, load, unload, swap, remove, auto_load
- [x] **T7.4** First-run wizard (`ai/first_run.rs`) — hardware-aware model recommendations
- [x] **T7.5** CLI commands (`koompi models`) — list, download, run, status, remove, hardware, search

### Phase 8 — Agent Core & Skill System (Complete ✓)

The brain. Transforms koompi from a tool collection into a conversational OS companion. The key innovation is the **model-agnostic Skill System** — structured domain knowledge that gets injected into any LLM's prompt, so even tiny models can correctly manage Arch Linux.

- [x] **T8.1** Skill trait & registry (`agent/skills/mod.rs`)
  - `Skill` trait: relevance scoring (keyword-based), knowledge injection, command templates, action validation, post-action hints
  - `SkillRegistry`: selects relevant skills per user input (threshold 0.1), builds combined context, validates actions, generates post-action guidance
  - `keyword_score()` utility for weighted keyword matching (no LLM needed for skill selection)
- [x] **T8.2** Arch Linux skill pack (`agent/skills/archlinux.rs`)
  - ~30 weighted keywords, deep knowledge: directory layout, config locations, troubleshooting (lock files, keyring, conflicts, partial upgrades), best practices, NVIDIA drivers, audio (PipeWire/PulseAudio), WiFi (NM/iwd)
  - 12 command templates, validation (warns about partial upgrades), post-action hints (NVIDIA reboot, keyring issues)
- [x] **T8.3** Pacman skill pack (`agent/skills/pacman.rs`)
  - Comprehensive flag reference: ALL operation flags (-S, -R, -Q, -U, -F) with every variant documented
  - Critical rules (never partial upgrade), AUR helper patterns, pacman.conf options
  - 8 command templates, validation (**rejects** `pacman -Sy` without `-u`), post-action hints (target not found → AUR, lock → fix, kernel → reboot)
- [x] **T8.4** Systemd skill pack (`agent/skills/systemd.rs`)
  - systemctl operations, journalctl queries, timer creation, targets/runlevels, unit file locations
  - 8 command templates, validation (warns about masking critical services), hints (daemon-reload after edits)
- [x] **T8.5** Filesystem skill pack (`agent/skills/filesystem.rs`)
  - Disk usage tools, permission modes (chmod/chown), mounting/fstab, filesystem creation, btrfs specifics
  - 6 command templates, validation (**rejects** `rm -rf /` and `chmod 777 /`), warns about dd and mkfs
- [x] **T8.6** Networking skill pack (`agent/skills/networking.rs`)
  - NetworkManager (nmcli), iwd, iproute2 (ip commands), DNS (resolvectl/dig), diagnostics, firewall (nftables/ufw), SSH
  - 8 command templates
- [x] **T8.7** Agent system prompt (`agent/prompt.rs`)
  - AGENT_SYSTEM_PROMPT const: personality, capability list, ```action block format, tool list, safety rules
  - `build_system_prompt()` with extra tools/context injection
  - `gather_context()`: reads /etc/os-release, uname, sysinfo, CWD, USER
- [x] **T8.8** Action types & parser (`agent/action.rs`)
  - `Action` enum: 18 variants (Shell, PkgInstall, PkgRemove, PkgUpdate, PkgSearch, SysInfo, SysHealth, SysDisk, SysMemory, ModelList, ModelDownload, ModelRecommend, FileRead, FileWrite, FileCreate, NetStatus, OpenUrl)
  - `SafetyLevel` enum (Safe/Confirm/Dangerous) with `classify_shell_safety()` for command analysis
  - `parse_actions()`: finds ```action blocks in LLM output; `extract_text()`: strips action blocks
- [x] **T8.9** Confirmation gate & executor (`agent/executor.rs`)
  - `confirm_action()`: displays proposed action, shows safety level, asks Y/n via dialoguer
  - `execute()`: async dispatcher for all 18 action types
  - Shell via `sh -c`, packages via pacman/paru/yay, files via typst/pandoc, sys via sysinfo, models via ModelManager
- [x] **T8.10** Conversation memory (`agent/context.rs`)
  - `ConversationContext` with sliding window, `build_prompt()` with `<|system|>/<|user|>/<|assistant|>/<|end|>` tags
  - Prune to max_turns, add_user/add_assistant
- [x] **T8.11** Tool registry (`agent/tools.rs`)
  - `ToolDef` struct, `ToolRegistry` with enable/disable, prompt_section() for injection
  - 17 built-in tools defined (shell, file ops, package ops, system, network, model management)
- [x] **T8.12** REPL with skill orchestration (`agent/repl.rs`)
  - `koompi` (bare) launches conversational REPL
  - Flow: banner → ModelManager init → first_run check → model load → SkillRegistry init → REPL loop
  - Per-message: skill selection → context injection → LLM generate → action parse → skill validation → execute → post-action hints
  - Slash commands: /quit, /clear, /model, /skills, /swap, /help

### Phase 9 — Cloud Provider & --local/--cloud

Enable hybrid inference. Local by default, cloud when users need frontier capability.

- [ ] **T9.1** Inference backend trait (`ai/backend.rs`)
  - Define `InferenceBackend` trait: `generate(prompt, config) -> stream of tokens`
  - `LocalBackend` wrapping existing `InferenceEngine`
  - `CloudBackend` wrapping HTTP client
- [ ] **T9.2** Cloud HTTP client (`ai/cloud.rs`)
  - Support Anthropic Messages API (`POST /v1/messages`)
  - Support OpenAI Chat Completions API (`POST /v1/chat/completions`)
  - Support any OpenAI-compatible endpoint (custom base URL)
  - Streaming response parsing (SSE)
  - API key from config or environment variable
- [ ] **T9.3** Config extension
  - Add `[cloud]` section to config: `provider`, `api_key`, `base_url`, `model`, `max_tokens`
  - `koompi config set cloud.provider anthropic`
  - `koompi config set cloud.api_key sk-ant-...`
- [ ] **T9.4** CLI flags
  - `--local` flag (default): use local candle engine
  - `--cloud` flag: use configured cloud provider
  - Persist preference in config: `[agent] default_backend = "local"`

### Phase 10 — CLI Agent REPL (Partially Complete ✓)

The terminal interface. `koompi` (bare) enters the conversational agent.

- [x] **T10.1** REPL loop (`agent/repl.rs`)
  - Launch agent REPL when `koompi` is run with no subcommand
  - Welcome banner showing: model name, backend (local/cloud), system summary
  - Stream LLM response tokens in real-time
  - Parse and execute actions inline with confirmation
  - Skill-augmented context injection per message
  - Multi-turn conversation with history
- [x] **T10.2** Slash commands
  - `/clear` — reset conversation history
  - `/model` — show active model
  - `/skills` — list registered skills with descriptions
  - `/swap <model>` — hot-swap to a different model
  - `/help` — show available commands
  - `/quit` or `quit` — exit
- [x] **T10.3** CLI dispatch
  - Bare `koompi` (no subcommand) → launch agent REPL
  - `Option<Commands>` in clap — subcommand is optional
  - `koompi ask` still works as one-shot mode
- [ ] **T10.4** End-to-end testing
  - Test full flow: launch → first_run → model load → conversation with skill injection
  - Verify skill context appears in prompt
  - Verify skill validation catches bad actions
  - Test slash commands

### Phase 11 — Document & File Creation

Enable the agent to create files from natural language.

- [ ] **T11.1** Creator module scaffold (`creator/mod.rs`)
  - `Creator` struct with `create(content, format, path) -> Result<PathBuf>`
  - Format enum: `Markdown`, `Docx`, `Pdf`, `Csv`, `Xlsx`, `Slides`, `Code`, `Config`
- [ ] **T11.2** Markdown writer (`creator/markdown.rs`)
  - Direct file write with proper formatting
- [ ] **T11.3** DOCX generation (`creator/docx.rs`)
  - Strategy 1: shell out to `pandoc` if available (Markdown → DOCX)
  - Strategy 2: use `docx-rs` crate for native generation (no external deps)
  - Auto-detect available method
- [ ] **T11.4** PDF generation (`creator/pdf.rs`)
  - Strategy 1: shell out to `typst` if available (Typst markup → PDF)
  - Strategy 2: shell out to `pandoc` (Markdown → PDF via LaTeX or wkhtmltopdf)
  - Auto-detect available method
- [ ] **T11.5** Spreadsheet generation (`creator/spreadsheet.rs`)
  - CSV: standard library write
  - XLSX: `rust_xlsxwriter` crate
  - AI generates structured data (headers + rows), creator formats it
- [ ] **T11.6** Integrate with agent
  - Agent emits `<action type="file" format="docx" path="...">content</action>`
  - Executor calls Creator with appropriate format
  - Show file path + size on completion

### Phase 12 — Tool Registry & App Control

The agent orchestrates installed CLI tools for media, files, and system tasks.

- [ ] **T12.1** Tool registry (`tools/registry.rs`)
  - Define `Tool` struct: name, binary, description, availability check (`which`), example patterns
  - Built-in tools: FFmpeg, ImageMagick, systemctl, find/fd, tar/zip, curl/wget
  - `ToolRegistry::available_tools()` — list tools installed on the system
  - Inject available tools into agent system prompt
- [ ] **T12.2** FFmpeg integration (`tools/ffmpeg.rs`)
  - Common templates: trim video, convert format, extract audio, add audio, resize, compress
  - Agent generates FFmpeg commands; executor runs them
- [ ] **T12.3** ImageMagick integration (`tools/imagemagick.rs`)
  - Common templates: resize, convert format, batch process, create thumbnails
- [ ] **T12.4** System service control
  - Agent can propose `systemctl enable/disable/restart/status` commands
  - Confirmation gate prevents accidental service disruption
- [ ] **T12.5** Extensible tool config
  - Users can add custom tools in `~/.config/koompi/tools.toml`
  - Each tool: name, binary, description, patterns

### Phase 13 — Desktop Application (Tauri)

GUI chat interface. Same agent, visual interface.

- [ ] **T13.1** Tauri project scaffold
  - Initialize Tauri v2 project alongside existing Rust crate
  - Share `koompi` as a library dependency in Tauri backend
  - Svelte frontend setup with Tailwind CSS
- [ ] **T13.2** Chat UI
  - Message list: user bubbles (right), agent bubbles (left)
  - Markdown rendering in agent messages
  - Code blocks with syntax highlighting and "Run" button
  - Streaming: tokens appear as they generate
  - Input box with send button and keyboard shortcut (Enter)
- [ ] **T13.3** Action UI
  - Shell actions: show command in styled code block with "Run" / "Cancel" buttons
  - File actions: show file preview with "Save" / "Cancel" buttons
  - Package actions: show package list with "Install" / "Cancel" buttons
  - Execution progress and result display
- [ ] **T13.4** Model Manager page
  - Downloaded models list with status (active/stopped), size, performance
  - Start / Stop / Delete buttons per model
  - "Available Models" section with hardware-appropriate recommendations
  - Download progress bar
  - HuggingFace search
- [ ] **T13.5** Settings page
  - Cloud provider configuration (provider, API key, model)
  - Default inference backend (local/cloud)
  - Model parameters (temperature, max tokens)
  - Theme (light/dark)
- [ ] **T13.6** System tray integration
  - Minimize to tray
  - Quick-access from tray icon
  - Show active model status

### Phase 14 — Polish & Distribution

Ship-ready quality for KOOMPI OS.

- [ ] **T14.1** First-run onboarding flow (CLI + GUI)
  - Detect first run (no config file)
  - Hardware scan → model recommendation → download → ready
  - Total time from install to first conversation: < 10 minutes
- [ ] **T14.2** Error handling & recovery
  - Graceful model load failures (suggest alternatives)
  - Network failures during download (resume support)
  - Cloud API errors (rate limits, auth failures — clear messages)
  - LLM action parse failures (fall back to plain text display)
- [ ] **T14.3** Testing
  - Agent action parser unit tests
  - Action executor integration tests
  - Model manager tests (mock HF API)
  - Cloud provider client tests (mock HTTP)
  - End-to-end agent REPL test (scripted input/output)
- [ ] **T14.4** Documentation
  - Updated product-vision.md (this document)
  - User guide: getting started, first run, agent usage, model management
  - Architecture docs: agent core, inference backends, action system
  - API docs: cloud provider integration, tool registry
- [ ] **T14.5** KOOMPI OS integration
  - Pre-install koompi in KOOMPI OS image
  - Bundle recommended model (3B for ISO size, 7B as post-install recommendation)
  - Desktop shortcut for Tauri app
  - Systemd user service for model daemon mode
  - KOOMPI OS-specific system prompt additions
- [ ] **T14.6** AUR / packaging
  - Update AUR `PKGBUILD`
  - Man page and shell completions (bash, zsh, fish)
  - Binary release on GitHub

---

## 12. Implementation Priority & Dependencies

```
Phase 7: Model Manager (DONE) ───────────┐
  (download, load, swap, hardware detect) │
                                          ▼
Phase 8: Agent Core + Skills (DONE) ──────┐
  (prompt, actions, skills, executor,     │
   skill validation, REPL orchestration)  │
                                          │
Phase 9: Cloud Provider ◄────────────────┤
  (--local/--cloud, HTTP client)          │
                                          ▼
Phase 10: CLI REPL (MOSTLY DONE) ─────────┐
  (koompi bare, slash commands, testing)  │
                                          │
Phase 11: File Creation ◄────────────────┤ (can be parallel with 12)
  (DOCX, PDF, XLSX, Markdown)             │
                                          │
Phase 12: Tool Registry ◄────────────────┤ (can be parallel with 11)
  (FFmpeg, ImageMagick, services)         │
                                          ▼
Phase 13: Desktop App (Tauri) ────────────┐
  (Chat UI, Model Manager UI, Settings)   │
                                          ▼
Phase 14: Polish & Distribution
  (KOOMPI OS integration, testing, docs)
```

Phases 11 and 12 can be built in parallel once Phase 10 is working.
Phase 13 can begin UI scaffolding in parallel with Phases 11-12 but needs Phase 10 complete for full integration.

---

## 13. Success Criteria

| Criterion | Target |
|-----------|--------|
| Users can launch `koompi` and have a conversation with no prior setup | First-run wizard handles model download |
| Agent correctly parses and executes shell commands from natural language | ≥ 90% accuracy on common OS tasks |
| Model download, load, unload, swap all work reliably | Zero data loss, resume support |
| `--local` and `--cloud` both work with identical agent prompt | Seamless backend switching |
| Document creation (DOCX, PDF) works from natural language | At least 2 conversion backends supported |
| FFmpeg commands generated correctly from descriptions | Common video/audio tasks covered |
| Desktop app provides same functionality as CLI REPL | Feature parity, no CLI-only features |
| KOOMPI OS ships with koompi pre-installed and working | < 10 min from boot to first AI conversation |
| Single binary deployment for CLI | `cargo build --release` |
| All pacman operations work through koompi (existing) | ✓ Full mapping implemented |
| Compatible with OpenAI Python SDK (existing) | ✓ Streaming + non-streaming |

---

## 14. Competitive Positioning

| Tool | Scope | Language | koompi Advantage |
|------|-------|----------|------------------|
| Claude Code | AI coding agent | TypeScript | koompi: OS-native (not code-only), local-first, model-agnostic skill system, Rust binary, no cloud dependency |
| Ollama | LLM management | Go | koompi: agent that acts (not just inference), Skill System makes any model OS-aware, package management |
| llama.cpp | LLM inference | C++ | koompi: conversational agent, skill-augmented knowledge, document creation, system awareness |
| Open Interpreter | AI agent | Python | koompi: single binary (no Python), model-agnostic skills (not model-dependent), OS-native, KOOMPI OS integration |
| paru / yay | AUR helper | Rust / Go | koompi: adds AI agent, system health, skill-powered guidance, file creation, unified config |
| GNOME Assist / KDE Copilot | Desktop AI | Various | koompi: works in terminal AND GUI, local inference, Skill System for deep OS integration |

**koompi's unique position:** the only local-first, single-binary AI agent that deeply integrates with Linux at the OS level — combining conversational intelligence with a **model-agnostic Skill System** (structured domain knowledge injection), package management, system administration, document creation, and media control. Any LLM — from a 1.5B to 70B — gets expert-level Arch Linux knowledge through the skill layer. Ships as the native AI companion for KOOMPI OS.

---

*koompi v0.2.0 — Product Vision — March 2026*
