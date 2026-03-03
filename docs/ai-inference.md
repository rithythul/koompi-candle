# AI Inference Guide

koompi includes a production-grade local LLM inference engine built on the [candle](https://github.com/huggingface/candle) framework. It runs entirely offline on your machine — no cloud API needed.

## How It Works

```
User Prompt
    ↓
Tokenizer (HuggingFace tokenizers)     encode → token IDs
    ↓
Chat Template (auto-detected)          format conversation
    ↓
Model Backend (candle)                 prefill prompt → logits
    ↓
Sampler (temperature, top-k, top-p)    select next token
    ↓
  ┌─────────────────────────────────────┐
  │  Autoregressive Loop                │
  │  forward(token, position) → logits  │
  │  sample(logits) → next token        │
  │  check EOS / stop sequences         │
  │  emit token                         │
  └─────────────┬───────────────────────┘
                ↓
Tokenizer                             decode → generated text
```

## Model Formats

### GGUF (Recommended for CPU)

GGUF is a quantized format that dramatically reduces memory usage and runs fast on CPU. Most community models on HuggingFace are available in GGUF.

```bash
# Download a GGUF model
koompi download TheBloke/Llama-2-7B-Chat-GGUF

# Or use a local GGUF file directly
koompi server ./llama-2-7b-chat.Q4_K_M.gguf
```

Quantization levels (from smallest/fastest to largest/best):

| Level | Size (7B) | Quality | Speed |
|-------|----------|---------|-------|
| Q2_K | ~2.7 GB | Noticeably degraded | Fastest |
| Q4_K_M | ~4.1 GB | Good (recommended) | Fast |
| Q5_K_M | ~4.8 GB | Very good | Moderate |
| Q6_K | ~5.5 GB | Near full-precision | Slower |
| Q8_0 | ~7.2 GB | Excellent | Slowest quantized |

### SafeTensors (Full Precision)

SafeTensors is the standard HuggingFace format. Requires more memory but provides full model fidelity.

```bash
# Use a local SafeTensors directory
koompi server ./path/to/model-dir/

# Or a HuggingFace model ID (auto-downloads)
koompi server meta-llama/Llama-3.2-3B-Instruct
```

A SafeTensors directory should contain:
- `config.json` (model configuration)
- `tokenizer.json` (tokenizer)
- `model.safetensors` or sharded `model-00001-of-*.safetensors`

## Starting the Server

```bash
koompi server <model> [options]
```

### Options

| Option | Default | Description |
|--------|---------|-------------|
| `--host`, `-H` | `127.0.0.1` | Host to bind |
| `--port`, `-p` | `8000` | Port to listen on |
| `--context-length`, `-c` | `4096` | Maximum context window |
| `--max-tokens`, `-t` | `2048` | Maximum tokens to generate |
| `--temperature` | `0.7` | Default sampling temperature |
| `--batch-size`, `-b` | `32` | Batch size (reserved) |
| `--memory` | auto | Memory limit (e.g., `8GB`) |
| `--api-key`, `-k` | none | API key for authentication |
| `--gpu`, `-g` | auto | GPU utilization (0.0–1.0) |

### Examples

```bash
# Basic local server
koompi server ./model.gguf

# Production setup with auth and binding
koompi server ./model.gguf \
  --host 0.0.0.0 \
  --port 8080 \
  --api-key sk-my-secret-key-123 \
  --context-length 8192 \
  --max-tokens 4096
```

## API Endpoints

### POST `/v1/chat/completions`

OpenAI-compatible chat completion endpoint.

**Request:**
```json
{
  "model": "local",
  "messages": [
    {"role": "system", "content": "You are a helpful assistant."},
    {"role": "user", "content": "What is Arch Linux?"}
  ],
  "temperature": 0.7,
  "max_tokens": 512,
  "top_p": 0.9,
  "stream": false,
  "stop": ["User:"]
}
```

**Response:**
```json
{
  "id": "chatcmpl-abc123",
  "object": "chat.completion",
  "created": 1700000000,
  "model": "local",
  "choices": [{
    "index": 0,
    "message": {
      "role": "assistant",
      "content": "Arch Linux is a lightweight, rolling-release Linux distribution..."
    },
    "finish_reason": "stop"
  }],
  "usage": {
    "prompt_tokens": 25,
    "completion_tokens": 150,
    "total_tokens": 175
  }
}
```

### Streaming

Set `"stream": true` to receive Server-Sent Events:

```bash
curl http://localhost:8000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer your-api-key" \
  -d '{
    "model": "local",
    "messages": [{"role": "user", "content": "Hello"}],
    "stream": true
  }'
```

Each SSE event contains a chunk:
```json
data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":"Hello"},"finish_reason":null}]}

data: [DONE]
```

### GET `/v1/models`

List available models.

### GET `/health`

Health check with uptime.

## Chat Templates

koompi auto-detects the correct chat template from the tokenizer vocabulary:

| Template | Token Marker | Models |
|----------|-------------|--------|
| **Llama 2** | `[INST]`, `<<SYS>>` | Llama-2-Chat, CodeLlama-Instruct |
| **Llama 3** | `<\|start_header_id\|>` | Llama-3-Instruct, Llama-3.1/3.2 |
| **ChatML** | `<\|im_start\|>` | Phi-3, Qwen, some fine-tunes |
| **Mistral** | `[INST]` (no `<<SYS>>`) | Mistral-Instruct, Mixtral |
| **Raw** | fallback | Base models, unknown formats |

No manual configuration needed — the engine inspects the tokenizer and applies the right format automatically.

## Sampling Parameters

| Parameter | Type | Default | Description |
|-----------|------|---------|-------------|
| `temperature` | float | 0.7 | Controls randomness (0 = greedy, >1 = creative) |
| `top_p` | float | 0.9 | Nucleus sampling threshold |
| `top_k` | int | 40 | Keep only top K tokens |
| `repeat_penalty` | float | 1.1 | Penalize repeated tokens (1.0 = off) |
| `repeat_last_n` | int | 64 | How many recent tokens to check for repetition |
| `seed` | int | 42 | Random seed for reproducible output |

## Built-in AI Assistant

The assistant wraps the inference engine with an Arch Linux expert system prompt:

```bash
# Quick question
koompi ask "how to fix pacman keyring"

# With live system context
koompi ask "why is my disk full" --with-context

# Interactive chat
koompi chat

# Chat commands
/clear     # Reset conversation
/context   # Show system info
/help      # Show help
quit       # Exit
```

The `--with-context` flag gathers real-time system info (memory, disk, kernel version, installed packages, failed services) and includes it in the prompt for context-aware answers.

## Troubleshooting

### "Model not found"

Make sure the model path is correct:
```bash
# Direct file
koompi server /home/user/models/model.gguf

# Or download first
koompi download TheBloke/Llama-2-7B-Chat-GGUF
koompi list --models  # See downloaded models
```

### "Could not find tokenizer"

For GGUF models, place a `tokenizer.json` in the same directory as the `.gguf` file. koompi will also try to download the tokenizer from HuggingFace automatically.

### Out of Memory

Use a smaller quantization or a smaller model:
```bash
# Use Q4_K_M instead of Q8_0
# Use 3B instead of 7B params
```

### Slow Generation

- Use GGUF (quantized) instead of SafeTensors
- Compile with CPU SIMD optimizations: `RUSTFLAGS="-C target-cpu=native" cargo build --release`
- Enable GPU: `cargo build --release --features cuda`
