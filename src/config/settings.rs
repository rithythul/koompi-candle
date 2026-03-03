use anyhow::{Context, Result};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Global koompi configuration
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KoompiConfig {
    pub general: GeneralConfig,
    pub ai: AiConfig,
    pub pkg: PkgConfig,
    pub sys: SysConfig,
    #[serde(default)]
    pub cloud: CloudConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GeneralConfig {
    pub log_level: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AiConfig {
    pub host: String,
    pub port: u16,
    pub context_length: usize,
    pub max_tokens: usize,
    pub temperature: f64,
    pub batch_size: usize,
    pub model_dir: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PkgConfig {
    pub aur_enabled: bool,
    pub aur_helper: String,
    pub confirm: bool,
    pub color: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SysConfig {
    pub health_warnings: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CloudConfig {
    /// Cloud provider: "openai", "anthropic", or "custom".
    pub provider: String,
    /// API key (can also use KOOMPI_CLOUD_API_KEY env var).
    pub api_key: String,
    /// Base URL for the provider API.
    pub base_url: String,
    /// Model name to use (e.g. "gpt-4o-mini", "claude-sonnet-4-20250514").
    pub model: String,
    /// Maximum tokens to generate per response.
    pub max_tokens: usize,
}

impl Default for KoompiConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig {
                log_level: "info".to_string(),
            },
            ai: AiConfig {
                host: "127.0.0.1".to_string(),
                port: 8000,
                context_length: 4096,
                max_tokens: 2048,
                temperature: 0.7,
                batch_size: 32,
                model_dir: String::new(),
            },
            pkg: PkgConfig {
                aur_enabled: true,
                aur_helper: "auto".to_string(),
                confirm: true,
                color: true,
            },
            sys: SysConfig {
                health_warnings: true,
            },
            cloud: CloudConfig::default(),
        }
    }
}

impl Default for CloudConfig {
    fn default() -> Self {
        Self {
            provider: "openai".to_string(),
            api_key: String::new(),
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-4o-mini".to_string(),
            max_tokens: 4096,
        }
    }
}

/// Get the koompi config directory path
pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("koompi")
}

/// Get the config file path
pub fn config_file() -> PathBuf {
    config_dir().join("config.toml")
}

/// Get the models directory path
pub fn models_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("~/.local/share"))
        .join("koompi")
        .join("models")
}

/// Load configuration from file, falling back to defaults
pub fn load_config() -> Result<KoompiConfig> {
    let config_path = config_file();
    if config_path.exists() {
        let content = fs::read_to_string(&config_path)
            .with_context(|| format!("Failed to read config file: {}", config_path.display()))?;
        let config: KoompiConfig = toml::from_str(&content)
            .with_context(|| "Failed to parse config file")?;
        Ok(config)
    } else {
        Ok(KoompiConfig::default())
    }
}

/// Save configuration to file
pub fn save_config(config: &KoompiConfig) -> Result<()> {
    let config_path = config_file();
    let dir = config_dir();

    if !dir.exists() {
        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create config directory: {}", dir.display()))?;
    }

    let content = toml::to_string_pretty(config)
        .with_context(|| "Failed to serialize config")?;
    fs::write(&config_path, content)
        .with_context(|| format!("Failed to write config file: {}", config_path.display()))?;

    Ok(())
}

/// Set a config value by dotted key path (e.g., "ai.port")
pub fn set_config(key: &str, value: &str) -> Result<()> {
    let mut config = load_config()?;

    match key {
        "general.log_level" => config.general.log_level = value.to_string(),
        "ai.host" => config.ai.host = value.to_string(),
        "ai.port" => config.ai.port = value.parse().context("Invalid port number")?,
        "ai.context_length" => {
            config.ai.context_length = value.parse().context("Invalid context length")?
        }
        "ai.max_tokens" => {
            config.ai.max_tokens = value.parse().context("Invalid max tokens")?
        }
        "ai.temperature" => {
            config.ai.temperature = value.parse().context("Invalid temperature")?
        }
        "ai.batch_size" => {
            config.ai.batch_size = value.parse().context("Invalid batch size")?
        }
        "ai.model_dir" => config.ai.model_dir = value.to_string(),
        "pkg.aur_enabled" => {
            config.pkg.aur_enabled = value.parse().context("Invalid boolean")?
        }
        "pkg.aur_helper" => config.pkg.aur_helper = value.to_string(),
        "pkg.confirm" => config.pkg.confirm = value.parse().context("Invalid boolean")?,
        "pkg.color" => config.pkg.color = value.parse().context("Invalid boolean")?,
        "sys.health_warnings" => {
            config.sys.health_warnings = value.parse().context("Invalid boolean")?
        }
        "cloud.provider" => config.cloud.provider = value.to_string(),
        "cloud.api_key" => config.cloud.api_key = value.to_string(),
        "cloud.base_url" => config.cloud.base_url = value.to_string(),
        "cloud.model" => config.cloud.model = value.to_string(),
        "cloud.max_tokens" => {
            config.cloud.max_tokens = value.parse().context("Invalid max tokens")?
        }
        _ => anyhow::bail!("Unknown config key: {key}"),
    }

    save_config(&config)?;
    println!("{} Set {} = {}", "✓".green(), key.cyan(), value.yellow());
    Ok(())
}

/// Get a config value by dotted key path
pub fn get_config(key: &str) -> Result<()> {
    let config = load_config()?;

    let value = match key {
        "general.log_level" => config.general.log_level,
        "ai.host" => config.ai.host,
        "ai.port" => config.ai.port.to_string(),
        "ai.context_length" => config.ai.context_length.to_string(),
        "ai.max_tokens" => config.ai.max_tokens.to_string(),
        "ai.temperature" => config.ai.temperature.to_string(),
        "ai.batch_size" => config.ai.batch_size.to_string(),
        "ai.model_dir" => config.ai.model_dir,
        "pkg.aur_enabled" => config.pkg.aur_enabled.to_string(),
        "pkg.aur_helper" => config.pkg.aur_helper,
        "pkg.confirm" => config.pkg.confirm.to_string(),
        "pkg.color" => config.pkg.color.to_string(),
        "sys.health_warnings" => config.sys.health_warnings.to_string(),
        "cloud.provider" => config.cloud.provider,
        "cloud.api_key" => {
            if config.cloud.api_key.is_empty() {
                "(not set)".to_string()
            } else {
                "****".to_string()
            }
        }
        "cloud.base_url" => config.cloud.base_url,
        "cloud.model" => config.cloud.model,
        "cloud.max_tokens" => config.cloud.max_tokens.to_string(),
        _ => anyhow::bail!("Unknown config key: {key}"),
    };

    println!("{} = {}", key.cyan(), value.yellow());
    Ok(())
}

/// Initialize koompi configuration with defaults
pub fn init_config() -> Result<()> {
    let config = KoompiConfig::default();
    save_config(&config)?;

    // Ensure models directory exists
    let models = models_dir();
    if !models.exists() {
        fs::create_dir_all(&models)
            .with_context(|| format!("Failed to create models directory: {}", models.display()))?;
    }

    println!("{}", "koompi configuration initialized!".green().bold());
    println!("  Config: {}", config_file().display().to_string().cyan());
    println!("  Models: {}", models.display().to_string().cyan());
    Ok(())
}
