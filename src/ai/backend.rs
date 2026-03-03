//! Inference backend abstraction.
//!
//! Provides a unified interface over local (candle) and cloud (API) inference
//! so the REPL and other consumers can switch seamlessly.

use anyhow::Result;

use crate::agent::context::{Message, Role};
use crate::ai::cloud::CloudProvider;
use crate::ai::inference::{GenerationConfig, GenerationOutput};
use crate::ai::model_manager::ModelManager;

/// Which backend to prefer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendPreference {
    /// Use local model (default).
    Local,
    /// Use cloud API.
    Cloud,
}

impl Default for BackendPreference {
    fn default() -> Self {
        Self::Local
    }
}

/// Unified inference backend — local *or* cloud.
pub enum Backend {
    Local {
        manager: ModelManager,
    },
    Cloud {
        provider: CloudProvider,
    },
}

impl Backend {
    // ── Constructors ─────────────────────────────────────────────────

    /// Create a local backend with a loaded model.
    pub fn local(manager: ModelManager) -> Self {
        Backend::Local { manager }
    }

    /// Create a cloud backend from config.
    pub fn cloud(provider: CloudProvider) -> Self {
        Backend::Cloud { provider }
    }

    // ── Generation ───────────────────────────────────────────────────

    /// Generate from a raw prompt string (local models).
    ///
    /// For cloud backends this is a convenience that wraps the prompt
    /// in a single user message.
    pub fn generate(
        &mut self,
        prompt: &str,
        config: &GenerationConfig,
    ) -> Result<GenerationOutput> {
        match self {
            Backend::Local { manager } => {
                let engine = manager
                    .engine_mut()
                    .ok_or_else(|| anyhow::anyhow!("No model loaded"))?;
                engine.generate(prompt, config)
            }
            Backend::Cloud { provider } => {
                // Wrap raw prompt in a single user message
                let messages = vec![Message {
                    role: Role::User,
                    content: prompt.to_string(),
                }];
                // Cloud calls are blocking via tokio runtime
                tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current()
                        .block_on(provider.chat(&messages, config))
                })
            }
        }
    }

    /// Generate from structured chat messages (preferred for cloud).
    ///
    /// For local backends the messages are flattened into a prompt string.
    pub fn generate_chat(
        &mut self,
        messages: &[Message],
        config: &GenerationConfig,
    ) -> Result<GenerationOutput> {
        match self {
            Backend::Local { manager } => {
                let prompt = messages_to_prompt(messages);
                let engine = manager
                    .engine_mut()
                    .ok_or_else(|| anyhow::anyhow!("No model loaded"))?;
                engine.generate(&prompt, config)
            }
            Backend::Cloud { provider } => {
                tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current()
                        .block_on(provider.chat(messages, config))
                })
            }
        }
    }

    // ── Introspection ────────────────────────────────────────────────

    /// Human-readable backend name.
    pub fn name(&self) -> &str {
        match self {
            Backend::Local { .. } => "local",
            Backend::Cloud { provider } => provider.provider_label(),
        }
    }

    /// Whether this is a cloud backend.
    pub fn is_cloud(&self) -> bool {
        matches!(self, Backend::Cloud { .. })
    }

    /// Active model name (for display).
    pub fn model_name(&self) -> String {
        match self {
            Backend::Local { manager } => {
                manager.active_model_name().unwrap_or("unknown").to_string()
            }
            Backend::Cloud { provider } => provider.model().to_string(),
        }
    }

    // ── Local-only helpers ───────────────────────────────────────────

    /// Get a mutable reference to the model manager (local only).
    pub fn manager_mut(&mut self) -> Option<&mut ModelManager> {
        match self {
            Backend::Local { manager } => Some(manager),
            Backend::Cloud { .. } => None,
        }
    }

    /// Get a reference to the model manager (local only).
    pub fn manager(&self) -> Option<&ModelManager> {
        match self {
            Backend::Local { manager } => Some(manager),
            Backend::Cloud { .. } => None,
        }
    }

    /// Check if local model manager has models.
    pub fn has_models(&self) -> Result<bool> {
        match self {
            Backend::Local { manager } => manager.has_models(),
            Backend::Cloud { .. } => Ok(true), // Cloud always "has models"
        }
    }

    /// Unload the model (local) or disconnect (cloud).
    pub fn unload(&mut self) {
        match self {
            Backend::Local { manager } => manager.unload(),
            Backend::Cloud { .. } => {} // Nothing to unload
        }
    }
}

/// Convert structured messages to a prompt string for local models.
fn messages_to_prompt(messages: &[Message]) -> String {
    let mut prompt = String::new();
    for msg in messages {
        let tag = match msg.role {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        prompt.push_str(&format!("<|{}|>\n{}\n<|end|>\n", tag, msg.content));
    }
    prompt.push_str("<|assistant|>\n");
    prompt
}
