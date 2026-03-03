# API Reference

koompi's AI server exposes an OpenAI-compatible REST API.

## Base URL

```
http://{host}:{port}
```

Default: `http://127.0.0.1:8000`

## Authentication

If the server was started with `--api-key`, all requests must include:

```
Authorization: Bearer <api-key>
```

## Endpoints

---

### POST `/v1/chat/completions`

Create a chat completion.

**Headers:**
| Header | Required | Description |
|--------|----------|-------------|
| `Content-Type` | Yes | `application/json` |
| `Authorization` | If key set | `Bearer <api-key>` |

**Request Body:**

| Field | Type | Required | Default | Description |
|-------|------|----------|---------|-------------|
| `model` | string | Yes | — | Model name (ignored, uses loaded model) |
| `messages` | array | Yes | — | Array of message objects |
| `temperature` | float | No | 0.7 | Sampling temperature (0–2) |
| `max_tokens` | int | No | 2048 | Maximum tokens to generate |
| `top_p` | float | No | — | Nucleus sampling threshold |
| `stream` | bool | No | false | Enable SSE streaming |
| `stop` | array | No | — | Stop sequences |
| `frequency_penalty` | float | No | — | Reserved |
| `presence_penalty` | float | No | — | Reserved |

**Message Object:**

| Field | Type | Description |
|-------|------|-------------|
| `role` | string | `system`, `user`, or `assistant` |
| `content` | string | Message content |

**Response (non-streaming):**

```json
{
  "id": "chatcmpl-<uuid>",
  "object": "chat.completion",
  "created": 1700000000,
  "model": "local-model",
  "choices": [
    {
      "index": 0,
      "message": {
        "role": "assistant",
        "content": "Generated response text..."
      },
      "finish_reason": "stop"
    }
  ],
  "usage": {
    "prompt_tokens": 42,
    "completion_tokens": 128,
    "total_tokens": 170
  }
}
```

**Response (streaming):**

Each Server-Sent Event contains a JSON chunk:

```
data: {"id":"chatcmpl-<uuid>","object":"chat.completion.chunk","created":1700000000,"model":"local-model","choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}

data: {"id":"chatcmpl-<uuid>","object":"chat.completion.chunk","created":1700000000,"model":"local-model","choices":[{"index":0,"delta":{"content":"Hello"},"finish_reason":null}]}

data: {"id":"chatcmpl-<uuid>","object":"chat.completion.chunk","created":1700000000,"model":"local-model","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}

data: [DONE]
```

**Finish Reasons:**

| Reason | Description |
|--------|-------------|
| `stop` | Model produced EOS token or hit a stop sequence |
| `length` | Reached `max_tokens` limit |

---

### GET `/v1/models`

List available models.

**Response:**

```json
{
  "object": "list",
  "data": [
    {
      "id": "local-model",
      "object": "model",
      "created": 1700000000,
      "owned_by": "local"
    }
  ]
}
```

---

### GET `/health`

Server health check.

**Response:**

```json
{
  "status": "ok",
  "model": "model-name",
  "uptime_seconds": 3600
}
```

---

### GET `/`

Server information.

**Response:**

```json
{
  "name": "koompi AI Inference Server",
  "version": "0.1.0",
  "endpoints": {
    "chat_completions": "/v1/chat/completions",
    "models": "/v1/models",
    "health": "/health"
  }
}
```

## Error Responses

All errors follow OpenAI's error format:

```json
{
  "error": {
    "message": "Descriptive error message",
    "type": "invalid_request_error",
    "code": "invalid_messages"
  }
}
```

**Error Types:**

| HTTP Status | Type | Description |
|-------------|------|-------------|
| 400 | `invalid_request_error` | Bad request (empty messages, etc.) |
| 401 | `authentication_error` | Invalid or missing API key |
| 500 | `internal_error` | Generation failure |

## Usage Examples

### Python (openai SDK)

```python
from openai import OpenAI

client = OpenAI(
    base_url="http://localhost:8000/v1",
    api_key="your-key",
)

# Non-streaming
response = client.chat.completions.create(
    model="local",
    messages=[
        {"role": "system", "content": "You are a helpful assistant."},
        {"role": "user", "content": "Explain btrfs snapshots"},
    ],
    temperature=0.7,
    max_tokens=512,
)
print(response.choices[0].message.content)

# Streaming
stream = client.chat.completions.create(
    model="local",
    messages=[{"role": "user", "content": "Hello"}],
    stream=True,
)
for chunk in stream:
    if chunk.choices[0].delta.content:
        print(chunk.choices[0].delta.content, end="", flush=True)
```

### curl

```bash
# Non-streaming
curl -s http://localhost:8000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer your-key" \
  -d '{
    "model": "local",
    "messages": [{"role": "user", "content": "What is Arch Linux?"}],
    "max_tokens": 256
  }' | jq '.choices[0].message.content'

# Streaming
curl -N http://localhost:8000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "local",
    "messages": [{"role": "user", "content": "Hello"}],
    "stream": true
  }'
```

### JavaScript / Node.js

```javascript
const response = await fetch("http://localhost:8000/v1/chat/completions", {
  method: "POST",
  headers: {
    "Content-Type": "application/json",
    "Authorization": "Bearer your-key",
  },
  body: JSON.stringify({
    model: "local",
    messages: [{ role: "user", content: "Hello" }],
    max_tokens: 256,
  }),
});

const data = await response.json();
console.log(data.choices[0].message.content);
```
