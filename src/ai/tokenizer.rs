//! Tokenizer wrapper with chat template support.
//!
//! Wraps the HuggingFace `tokenizers` crate and adds:
//! - Multiple loading sources (file, directory, HuggingFace Hub)
//! - Chat template formatting for different model families
//! - EOS token detection

use anyhow::Result;
use std::path::{Path, PathBuf};
use tracing::{debug, warn};

/// Tokenizer wrapper for HuggingFace tokenizers.
pub struct TokenizerWrapper {
    inner: tokenizers::Tokenizer,
}

impl TokenizerWrapper {
    /// Load a tokenizer from a specific JSON file.
    pub fn from_file(path: &Path) -> Result<Self> {
        let inner = tokenizers::Tokenizer::from_file(path)
            .map_err(|e| anyhow::anyhow!("Failed to load tokenizer from {}: {}", path.display(), e))?;
        debug!("Tokenizer loaded from {}", path.display());
        Ok(Self { inner })
    }

    /// Load a tokenizer from a model directory (expects tokenizer.json inside).
    pub fn from_model_dir(model_dir: &PathBuf) -> Result<Self> {
        let tokenizer_path = model_dir.join("tokenizer.json");
        if !tokenizer_path.exists() {
            anyhow::bail!(
                "tokenizer.json not found in {}",
                model_dir.display()
            );
        }
        Self::from_file(&tokenizer_path)
    }

    /// Load a tokenizer from a HuggingFace model ID (downloads or uses cache).
    pub fn from_pretrained(model_id: &str) -> Result<Self> {
        let inner = tokenizers::Tokenizer::from_pretrained(model_id, None)
            .map_err(|e| anyhow::anyhow!("Failed to load tokenizer for {}: {}", model_id, e))?;
        debug!("Tokenizer loaded from HuggingFace: {}", model_id);
        Ok(Self { inner })
    }

    /// Encode text into token IDs.
    pub fn encode(&self, text: &str) -> Result<Vec<u32>> {
        let encoding = self
            .inner
            .encode(text, true)
            .map_err(|e| anyhow::anyhow!("Tokenization failed: {}", e))?;
        Ok(encoding.get_ids().to_vec())
    }

    /// Decode token IDs back to text.
    pub fn decode(&self, ids: &[u32]) -> Result<String> {
        let text = self
            .inner
            .decode(ids, true)
            .map_err(|e| anyhow::anyhow!("Decoding failed: {}", e))?;
        Ok(text)
    }

    /// Get the vocabulary size.
    pub fn vocab_size(&self) -> usize {
        self.inner.get_vocab_size(true)
    }

    /// Get the underlying tokenizer reference.
    pub fn inner(&self) -> &tokenizers::Tokenizer {
        &self.inner
    }

    /// Get all recognized EOS token IDs.
    ///
    /// Checks common EOS token strings across model families.
    pub fn eos_token_ids(&self) -> Vec<u32> {
        let candidates = [
            "</s>",
            "<|endoftext|>",
            "<|end|>",
            "[EOS]",
            "<|eot_id|>",
            "<|im_end|>",
            "<eos>",
            "<|end_of_text|>",
        ];
        let mut ids = Vec::new();
        for token in &candidates {
            if let Some(id) = self.inner.token_to_id(token) {
                ids.push(id);
            }
        }
        // If no known EOS found, add BOS token ID + 1 as a heuristic
        // (many tokenizers place EOS right after BOS)
        if ids.is_empty() {
            warn!("No standard EOS token found in tokenizer vocabulary");
        }
        ids
    }

    /// Get the EOS token ID (first one found), if available.
    pub fn eos_token_id(&self) -> Option<u32> {
        self.eos_token_ids().into_iter().next()
    }

    /// Get the BOS token ID, if available.
    pub fn bos_token_id(&self) -> Option<u32> {
        let candidates = ["<s>", "<|begin_of_text|>", "<|startoftext|>", "[BOS]"];
        for token in &candidates {
            if let Some(id) = self.inner.token_to_id(token) {
                return Some(id);
            }
        }
        None
    }
}

// ─── Chat Templates ──────────────────────────────────────────────────────────

/// Supported chat template formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatTemplate {
    /// Llama 2 format: `[INST] <<SYS>>\n{system}\n<</SYS>>\n\n{user} [/INST]`
    Llama2,
    /// Llama 3 format using special header tokens
    Llama3,
    /// Mistral instruct format
    Mistral,
    /// ChatML format: `<|im_start|>role\ncontent<|im_end|>`
    ChatML,
    /// Raw concatenation (no template)
    Raw,
}

impl ChatTemplate {
    /// Auto-detect the best chat template from the tokenizer vocabulary.
    pub fn detect(tokenizer: &TokenizerWrapper) -> Self {
        // Check for Llama 3 special tokens
        if tokenizer.inner().token_to_id("<|start_header_id|>").is_some() {
            return Self::Llama3;
        }
        // Check for ChatML tokens
        if tokenizer.inner().token_to_id("<|im_start|>").is_some() {
            return Self::ChatML;
        }
        // Check for Llama 2 / Mistral tokens
        if tokenizer.inner().token_to_id("[INST]").is_some() {
            // Both Llama 2 and Mistral use [INST], but Mistral doesn't use <<SYS>>
            if tokenizer.inner().token_to_id("<<SYS>>").is_some() {
                return Self::Llama2;
            }
            return Self::Mistral;
        }
        // Default
        Self::Raw
    }
}

/// A single message in a chat conversation.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// Format a list of chat messages using the specified template.
pub fn apply_chat_template(
    messages: &[ChatMessage],
    template: ChatTemplate,
) -> String {
    match template {
        ChatTemplate::Llama2 => format_llama2(messages),
        ChatTemplate::Llama3 => format_llama3(messages),
        ChatTemplate::Mistral => format_mistral(messages),
        ChatTemplate::ChatML => format_chatml(messages),
        ChatTemplate::Raw => format_raw(messages),
    }
}

fn format_llama2(messages: &[ChatMessage]) -> String {
    let mut prompt = String::new();
    let mut system_prompt = String::new();
    let mut conversation = Vec::new();

    for msg in messages {
        match msg.role.as_str() {
            "system" => system_prompt = msg.content.clone(),
            _ => conversation.push(msg),
        }
    }

    for (i, msg) in conversation.iter().enumerate() {
        if msg.role == "user" {
            if i == 0 && !system_prompt.is_empty() {
                prompt.push_str(&format!(
                    "[INST] <<SYS>>\n{}\n<</SYS>>\n\n{} [/INST]\n",
                    system_prompt, msg.content
                ));
            } else {
                prompt.push_str(&format!("[INST] {} [/INST]\n", msg.content));
            }
        } else if msg.role == "assistant" {
            prompt.push_str(&format!("{}\n", msg.content));
        }
    }

    prompt
}

fn format_llama3(messages: &[ChatMessage]) -> String {
    let mut prompt = String::from("<|begin_of_text|>");
    for msg in messages {
        prompt.push_str(&format!(
            "<|start_header_id|>{}<|end_header_id|>\n\n{}<|eot_id|>",
            msg.role, msg.content
        ));
    }
    prompt.push_str("<|start_header_id|>assistant<|end_header_id|>\n\n");
    prompt
}

fn format_mistral(messages: &[ChatMessage]) -> String {
    let mut prompt = String::new();
    for msg in messages {
        if msg.role == "user" {
            prompt.push_str(&format!("[INST] {} [/INST]\n", msg.content));
        } else if msg.role == "assistant" {
            prompt.push_str(&format!("{}</s>\n", msg.content));
        }
        // System messages are prepended to the first user message by convention
    }
    prompt
}

fn format_chatml(messages: &[ChatMessage]) -> String {
    let mut prompt = String::new();
    for msg in messages {
        prompt.push_str(&format!(
            "<|im_start|>{}\n{}<|im_end|>\n",
            msg.role, msg.content
        ));
    }
    prompt.push_str("<|im_start|>assistant\n");
    prompt
}

fn format_raw(messages: &[ChatMessage]) -> String {
    let mut prompt = String::new();
    for msg in messages {
        if msg.role == "system" {
            prompt.push_str(&format!("{}\n\n", msg.content));
        } else if msg.role == "user" {
            prompt.push_str(&format!("User: {}\n", msg.content));
        } else if msg.role == "assistant" {
            prompt.push_str(&format!("Assistant: {}\n", msg.content));
        }
    }
    prompt.push_str("Assistant: ");
    prompt
}
