# Getting Started with koompi

## Installation

### Build from Source

```bash
git clone https://github.com/koompi/koompi-candle.git
cd koompi-candle
cargo build --release
```

The binary is at `target/release/koompi`. Copy it to your PATH:

```bash
sudo cp target/release/koompi /usr/local/bin/
```

### GPU Support

```bash
# NVIDIA GPU (requires CUDA toolkit)
cargo build --release --features cuda

# Apple Silicon / macOS (Metal)
cargo build --release --features metal
```

### Initialize Configuration

```bash
koompi config init
```

This creates `~/.config/koompi/config.toml` with sensible defaults.

## First Steps

### 1. System Check

```bash
koompi sys info       # See your CPU, RAM, GPU
koompi info --ai      # Check AI capability (memory, SIMD, GPU)
```

### 2. Download an AI Model

For CPU inference, GGUF quantized models are recommended (smaller size, fast on CPU):

```bash
# Download a quantized Llama 2 model
koompi download TheBloke/Llama-2-7B-Chat-GGUF
```

The model is cached in `~/.config/koompi/models/` (configurable).

### 3. Ask a Question

```bash
koompi ask "how to update my Arch Linux system"
```

koompi auto-detects the best available model and uses it to answer.

### 4. Start the Server

```bash
koompi server ./path/to/model.gguf --port 8000
```

The server provides an OpenAI-compatible API at `http://localhost:8000/v1/`.

### 5. Manage Packages

```bash
koompi install firefox        # Install a package
koompi search brave --aur     # Search AUR
koompi update                 # Full system update
```

## Memory Requirements

| Model Size | Quantization | RAM Needed | Quality |
|-----------|-------------|-----------|---------|
| 3B params | Q4_K_M | ~2 GB | Good for basic tasks |
| 7B params | Q4_K_M | ~4 GB | Recommended for most use |
| 13B params | Q4_K_M | ~8 GB | Better quality |
| 70B params | Q4_K_M | ~40 GB | Best quality |

Quantized (GGUF) models use significantly less RAM than full-precision SafeTensors.

## Supported Model Architectures

| Architecture | GGUF | SafeTensors | Examples |
|-------------|------|-------------|----------|
| Llama 2/3 | Yes | Yes | Llama-2-7B-Chat, Llama-3.2-3B-Instruct |
| Mistral | Yes | Yes | Mistral-7B-Instruct-v0.2 |
| Phi-3 | Yes | — | Phi-3-mini-4k-instruct |
| CodeLlama | Yes | Yes | CodeLlama-7b-Instruct |

## Next Steps

- [AI Inference Guide](ai-inference.md) — Server setup, API usage, model selection
- [Package Management Guide](package-management.md) — Full pacman wrapper reference
- [System Utilities Guide](system-utilities.md) — Health checks and optimization
- [Configuration Reference](configuration.md) — All settings
- [API Reference](api-reference.md) — OpenAI-compatible endpoint docs
