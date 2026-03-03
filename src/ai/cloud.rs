//! Cloud inference provider — talk to remote LLM APIs.
//!
//! Supports:
//! - **OpenAI** (and any OpenAI-compatible endpoint)
//! - **Anthropic** (Claude)
//! - **Custom** (any endpoint that speaks the OpenAI chat format)

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::time::Instant;

use crate::agent::context::{Message, Role};
use crate::ai::inference::{GenerationConfig, GenerationOutput};

// ─── Provider enum ───────────────────────────────────────────────────────────

/// Supported cloud provider types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    OpenAI,
    Anthropic,
    /// Any OpenAI-compatible endpoint (e.g. Groq, Together, local vLLM).
    Custom,
}

impl ProviderKind {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "anthropic" | "claude" => ProviderKind::Anthropic,
            "custom" => ProviderKind::Custom,
            _ => ProviderKind::OpenAI, // default
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ProviderKind::OpenAI => "openai",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::Custom => "custom",
        }
    }
}

// ─── Cloud provider ──────────────────────────────────────────────────────────

/// A configured cloud inference provider.
pub struct CloudProvider {
    kind: ProviderKind,
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl CloudProvider {
    /// Create a new cloud provider.
    ///
    /// `api_key` can be empty for local endpoints that don't need auth.
    pub fn new(
        kind: ProviderKind,
        base_url: &str,
        api_key: &str,
        model: &str,
    ) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .context("Failed to build HTTP client")?;

        Ok(Self {
            kind,
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            model: model.to_string(),
        })
    }

    /// Create from config values (convenience).
    pub fn from_config(
        provider: &str,
        base_url: &str,
        api_key: &str,
        model: &str,
    ) -> Result<Self> {
        // Allow API key from environment if not in config
        let key = if api_key.is_empty() {
            std::env::var("KOOMPI_CLOUD_API_KEY")
                .or_else(|_| std::env::var("OPENAI_API_KEY"))
                .or_else(|_| std::env::var("ANTHROPIC_API_KEY"))
                .unwrap_or_default()
        } else {
            api_key.to_string()
        };

        Self::new(ProviderKind::from_str(provider), base_url, &key, model)
    }

    /// Send a chat completion request and return a GenerationOutput.
    pub async fn chat(
        &self,
        messages: &[Message],
        config: &GenerationConfig,
    ) -> Result<GenerationOutput> {
        match self.kind {
            ProviderKind::OpenAI | ProviderKind::Custom => {
                self.chat_openai(messages, config).await
            }
            ProviderKind::Anthropic => self.chat_anthropic(messages, config).await,
        }
    }

    /// Human-readable provider label.
    pub fn provider_label(&self) -> &str {
        self.kind.label()
    }

    /// The model being used.
    pub fn model(&self) -> &str {
        &self.model
    }

    // ── OpenAI-compatible chat completions ───────────────────────────

    async fn chat_openai(
        &self,
        messages: &[Message],
        config: &GenerationConfig,
    ) -> Result<GenerationOutput> {
        let url = format!("{}/chat/completions", self.base_url);

        // Build messages array
        let api_messages: Vec<OpenAIMessage> = messages
            .iter()
            .map(|m| OpenAIMessage {
                role: match m.role {
                    Role::System => "system".to_string(),
                    Role::User => "user".to_string(),
                    Role::Assistant => "assistant".to_string(),
                },
                content: m.content.clone(),
            })
            .collect();

        let mut body = serde_json::json!({
            "model": self.model,
            "messages": api_messages,
            "max_tokens": config.max_tokens,
            "temperature": config.temperature,
            "stream": false,
        });

        // Optional parameters
        if let Some(top_p) = config.top_p {
            body["top_p"] = serde_json::json!(top_p);
        }

        if !config.stop_sequences.is_empty() {
            body["stop"] = serde_json::json!(config.stop_sequences);
        }

        let start = Instant::now();

        let mut req = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            req = req.header("Authorization", format!("Bearer {}", self.api_key));
        }

        let resp = req
            .send()
            .await
            .context("Cloud API request failed")?;

        let status = resp.status();
        if !status.is_success() {
            let error_body = resp.text().await.unwrap_or_default();
            anyhow::bail!(
                "Cloud API returned {}: {}",
                status.as_u16(),
                truncate(&error_body, 500)
            );
        }

        let data: OpenAIResponse = resp
            .json()
            .await
            .context("Failed to parse cloud API response")?;

        let elapsed = start.elapsed();

        let text = data
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();

        let finish_reason = data
            .choices
            .first()
            .and_then(|c| c.finish_reason.clone())
            .unwrap_or_else(|| "unknown".to_string());

        let prompt_tokens = data.usage.as_ref().map(|u| u.prompt_tokens).unwrap_or(0);
        let completion_tokens = data
            .usage
            .as_ref()
            .map(|u| u.completion_tokens)
            .unwrap_or(0);

        let tokens_per_second = if elapsed.as_secs_f64() > 0.0 {
            completion_tokens as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        Ok(GenerationOutput {
            text,
            tokens_generated: completion_tokens,
            prompt_tokens,
            generation_time: elapsed,
            tokens_per_second,
            finish_reason,
        })
    }

    // ── Anthropic Messages API ───────────────────────────────────────

    async fn chat_anthropic(
        &self,
        messages: &[Message],
        config: &GenerationConfig,
    ) -> Result<GenerationOutput> {
        let url = format!("{}/messages", self.base_url);

        // Anthropic requires system as a top-level parameter, not in messages
        let mut system_text = String::new();
        let api_messages: Vec<OpenAIMessage> = messages
            .iter()
            .filter_map(|m| match m.role {
                Role::System => {
                    system_text.push_str(&m.content);
                    None
                }
                Role::User => Some(OpenAIMessage {
                    role: "user".to_string(),
                    content: m.content.clone(),
                }),
                Role::Assistant => Some(OpenAIMessage {
                    role: "assistant".to_string(),
                    content: m.content.clone(),
                }),
            })
            .collect();

        let mut body = serde_json::json!({
            "model": self.model,
            "messages": api_messages,
            "max_tokens": config.max_tokens,
        });

        if !system_text.is_empty() {
            body["system"] = serde_json::json!(system_text);
        }

        if config.temperature != 0.7 {
            body["temperature"] = serde_json::json!(config.temperature);
        }

        if let Some(top_p) = config.top_p {
            body["top_p"] = serde_json::json!(top_p);
        }

        if !config.stop_sequences.is_empty() {
            body["stop_sequences"] = serde_json::json!(config.stop_sequences);
        }

        let start = Instant::now();

        let mut req = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            req = req
                .header("x-api-key", &self.api_key)
                .header("anthropic-version", "2023-06-01");
        }

        let resp = req
            .send()
            .await
            .context("Anthropic API request failed")?;

        let status = resp.status();
        if !status.is_success() {
            let error_body = resp.text().await.unwrap_or_default();
            anyhow::bail!(
                "Anthropic API returned {}: {}",
                status.as_u16(),
                truncate(&error_body, 500)
            );
        }

        let data: AnthropicResponse = resp
            .json()
            .await
            .context("Failed to parse Anthropic response")?;

        let elapsed = start.elapsed();

        let text = data
            .content
            .iter()
            .filter_map(|c| {
                if c.content_type == "text" {
                    Some(c.text.as_str())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("");

        let finish_reason = data.stop_reason.unwrap_or_else(|| "unknown".to_string());

        let prompt_tokens = data.usage.as_ref().map(|u| u.input_tokens).unwrap_or(0);
        let completion_tokens = data.usage.as_ref().map(|u| u.output_tokens).unwrap_or(0);

        let tokens_per_second = if elapsed.as_secs_f64() > 0.0 {
            completion_tokens as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        Ok(GenerationOutput {
            text,
            tokens_generated: completion_tokens,
            prompt_tokens,
            generation_time: elapsed,
            tokens_per_second,
            finish_reason,
        })
    }
}

// ─── API request/response types ──────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
struct OpenAIMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct OpenAIResponse {
    choices: Vec<OpenAIChoice>,
    usage: Option<OpenAIUsage>,
}

#[derive(Debug, Deserialize)]
struct OpenAIChoice {
    message: OpenAIMessage,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAIUsage {
    prompt_tokens: usize,
    completion_tokens: usize,
}

#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    content: Vec<AnthropicContent>,
    stop_reason: Option<String>,
    usage: Option<AnthropicUsage>,
}

#[derive(Debug, Deserialize)]
struct AnthropicContent {
    #[serde(rename = "type")]
    content_type: String,
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
struct AnthropicUsage {
    input_tokens: usize,
    output_tokens: usize,
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn truncate(s: &str, max: usize) -> &str {
    if s.len() <= max {
        s
    } else {
        &s[..max]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_kind_from_str() {
        assert_eq!(ProviderKind::from_str("openai"), ProviderKind::OpenAI);
        assert_eq!(ProviderKind::from_str("OpenAI"), ProviderKind::OpenAI);
        assert_eq!(ProviderKind::from_str("anthropic"), ProviderKind::Anthropic);
        assert_eq!(ProviderKind::from_str("claude"), ProviderKind::Anthropic);
        assert_eq!(ProviderKind::from_str("custom"), ProviderKind::Custom);
        assert_eq!(ProviderKind::from_str("anything"), ProviderKind::OpenAI);
    }

    #[test]
    fn truncate_works() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello world", 5), "hello");
    }
}
