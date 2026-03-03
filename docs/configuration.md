# Configuration Reference

koompi uses a TOML configuration file at `~/.config/koompi/config.toml`.

## Initialize

```bash
koompi config init
```

Creates the config file with default values.

## Commands

```bash
koompi config set <key> <value>   # Set a value
koompi config get <key>           # Get a value
```

## Configuration Keys

### General

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `general.log_level` | string | `"info"` | Log level: trace, debug, info, warn, error |

### AI Settings

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `ai.default_model` | string | `""` | Default model for assistant/server |
| `ai.model_dir` | string | `""` | Custom models directory (default: `~/.config/koompi/models/`) |
| `ai.port` | int | `8000` | Default server port |
| `ai.host` | string | `"127.0.0.1"` | Default server host |
| `ai.context_length` | int | `4096` | Default context window size |
| `ai.gpu_layers` | int | `0` | Number of layers to offload to GPU |

### Package Settings

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `pkg.aur_helper` | string | `"paru"` | Preferred AUR helper (paru, yay) |
| `pkg.confirm` | bool | `true` | Ask for confirmation before operations |
| `pkg.color` | bool | `true` | Colorized output |

### System Settings

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `sys.monitor_interval` | int | `5` | Monitoring refresh interval (seconds) |

## Examples

```bash
# Change the default AI model
koompi config set ai.default_model "/home/user/models/llama.gguf"

# Change the models directory
koompi config set ai.model_dir "/mnt/data/ai-models"

# Switch AUR helper
koompi config set pkg.aur_helper yay

# Change default server port
koompi config set ai.port 8080
```

## File Locations

| Path | Purpose |
|------|---------|
| `~/.config/koompi/config.toml` | Main configuration |
| `~/.config/koompi/models/` | Downloaded AI models |
| `~/.config/koompi/` | Config directory root |
