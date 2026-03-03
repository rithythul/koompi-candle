//! Conversation context — manages chat history for multi-turn dialogue.

use serde::{Deserialize, Serialize};

/// A single message in the conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

/// Message role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// Manages conversation history with a sliding window to fit context limits.
#[derive(Debug, Clone)]
pub struct ConversationContext {
    /// System prompt (always included).
    system_prompt: String,
    /// Chat history (user + assistant turns).
    messages: Vec<Message>,
    /// Maximum number of non-system messages to keep.
    max_turns: usize,
}

impl ConversationContext {
    /// Create a new context with the given system prompt.
    pub fn new(system_prompt: String, max_turns: usize) -> Self {
        Self {
            system_prompt,
            messages: Vec::new(),
            max_turns,
        }
    }

    /// Add a user message.
    pub fn add_user(&mut self, content: &str) {
        self.messages.push(Message {
            role: Role::User,
            content: content.to_string(),
        });
        self.prune();
    }

    /// Add an assistant message.
    pub fn add_assistant(&mut self, content: &str) {
        self.messages.push(Message {
            role: Role::Assistant,
            content: content.to_string(),
        });
        self.prune();
    }

    /// Build the full message list for sending to the LLM.
    pub fn build_messages(&self) -> Vec<Message> {
        let mut msgs = Vec::with_capacity(1 + self.messages.len());
        msgs.push(Message {
            role: Role::System,
            content: self.system_prompt.clone(),
        });
        msgs.extend(self.messages.clone());
        msgs
    }

    /// Format as a single prompt string (for models without chat template).
    pub fn build_prompt(&self) -> String {
        let mut prompt = String::new();
        prompt.push_str("<|system|>\n");
        prompt.push_str(&self.system_prompt);
        prompt.push_str("\n<|end|>\n");

        for msg in &self.messages {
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

    /// Number of conversation turns.
    pub fn turn_count(&self) -> usize {
        self.messages.len() / 2
    }

    /// Clear all history (keep system prompt).
    pub fn clear(&mut self) {
        self.messages.clear();
    }

    /// Prune old messages to stay within `max_turns`.
    fn prune(&mut self) {
        let max_messages = self.max_turns * 2; // user + assistant per turn
        if self.messages.len() > max_messages {
            let excess = self.messages.len() - max_messages;
            self.messages.drain(..excess);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_prunes_old_turns() {
        let mut ctx = ConversationContext::new("system".into(), 2);
        for i in 0..5 {
            ctx.add_user(&format!("question {}", i));
            ctx.add_assistant(&format!("answer {}", i));
        }
        // Should keep only last 2 turns (4 messages)
        assert_eq!(ctx.messages.len(), 4);
        assert!(ctx.messages[0].content.contains('3'));
    }

    #[test]
    fn build_messages_includes_system() {
        let ctx = ConversationContext::new("test system prompt".into(), 10);
        let msgs = ctx.build_messages();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].role, Role::System);
    }
}
