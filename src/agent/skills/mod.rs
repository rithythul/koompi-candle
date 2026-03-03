//! Skill system — model-agnostic knowledge injection.
//!
//! Skills are curated knowledge packs that the orchestrator injects into
//! the LLM prompt so ANY model (even a tiny 1.5B) can perform domain-specific
//! tasks correctly. The model doesn't need to "know" Arch Linux — the skill
//! tells it exactly what commands to use, what flags mean, and how to
//! troubleshoot common problems.
//!
//! # Architecture
//!
//! ```text
//! User Input
//!     │
//!     ▼
//! Orchestrator ──► Skill Selection (keyword matching, no LLM)
//!     │
//!     ▼
//! Inject relevant skill context into system prompt
//!     │
//!     ▼
//! LLM generates with full domain knowledge
//!     │
//!     ▼
//! Skill validates the proposed action
//!     │
//!     ▼
//! Execute
//! ```
//!
//! # Adding new skills
//!
//! 1. Create a new file in `src/agent/skills/`
//! 2. Implement the `Skill` trait
//! 3. Register it in `SkillRegistry::default_skills()`

pub mod archlinux;
pub mod filesystem;
pub mod networking;
pub mod pacman;
pub mod systemd;

use crate::agent::action::Action;

// ─── Skill Trait ─────────────────────────────────────────────────────────────

/// A skill is a curated knowledge pack that provides domain expertise
/// to any LLM model through prompt injection.
pub trait Skill: Send + Sync {
    /// Unique identifier (e.g., "archlinux", "systemd").
    fn id(&self) -> &'static str;

    /// Human-readable name.
    fn name(&self) -> &'static str;

    /// Short description.
    fn description(&self) -> &'static str;

    /// Score how relevant this skill is for a given user input.
    ///
    /// Returns 0.0 (not relevant) to 1.0 (highly relevant).
    /// This uses keyword matching, NOT the LLM — it must be fast.
    fn relevance(&self, input: &str) -> f32;

    /// The knowledge context to inject into the system prompt.
    ///
    /// This is the core of the skill: structured information about
    /// commands, syntax, common patterns, troubleshooting steps, etc.
    /// that the LLM will use to generate correct responses.
    fn knowledge_context(&self) -> &str;

    /// Optional: command templates for common tasks.
    ///
    /// These are pre-validated command patterns the LLM can reference.
    fn command_templates(&self) -> &[CommandTemplate] {
        &[]
    }

    /// Optional: validate a proposed action before execution.
    ///
    /// Skills can reject or modify actions that look wrong.
    fn validate(&self, _action: &Action) -> ValidationResult {
        ValidationResult::Ok
    }

    /// Optional: post-execution advice.
    ///
    /// After an action runs, the skill can provide follow-up guidance.
    fn post_action_hint(&self, _action: &Action, _output: &str) -> Option<String> {
        None
    }
}

// ─── Command Template ────────────────────────────────────────────────────────

/// A pre-validated command pattern.
#[derive(Debug, Clone)]
pub struct CommandTemplate {
    /// What this template does (e.g., "Install a package").
    pub task: &'static str,
    /// The command pattern with placeholders (e.g., "pacman -S {package}").
    pub command: &'static str,
    /// When to use this template.
    pub when: &'static str,
    /// Important notes or warnings.
    pub notes: &'static str,
}

// ─── Validation Result ───────────────────────────────────────────────────────

/// Result of a skill validating a proposed action.
#[derive(Debug, Clone)]
pub enum ValidationResult {
    /// Action is valid, proceed.
    Ok,
    /// Action is valid but adds a warning.
    Warn(String),
    /// Action should be modified (returns corrected action description).
    Suggest(String),
    /// Action is rejected — should not execute.
    Reject(String),
}

// ─── Skill Registry ──────────────────────────────────────────────────────────

/// Manages all available skills and selects relevant ones for each query.
pub struct SkillRegistry {
    skills: Vec<Box<dyn Skill>>,
    /// Minimum relevance score to include a skill (0.0–1.0).
    threshold: f32,
}

impl SkillRegistry {
    /// Create the registry with all built-in skills.
    pub fn new() -> Self {
        Self {
            skills: default_skills(),
            threshold: 0.1,
        }
    }

    /// Select skills relevant to the given user input.
    ///
    /// Returns skills sorted by relevance (highest first).
    pub fn select(&self, input: &str) -> Vec<&dyn Skill> {
        let mut scored: Vec<(&dyn Skill, f32)> = self
            .skills
            .iter()
            .map(|s| (s.as_ref(), s.relevance(input)))
            .filter(|(_, score)| *score >= self.threshold)
            .collect();

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.into_iter().map(|(s, _)| s).collect()
    }

    /// Build the combined knowledge context for all relevant skills.
    ///
    /// This is what gets injected into the LLM system prompt.
    pub fn build_context(&self, input: &str) -> String {
        let skills = self.select(input);
        if skills.is_empty() {
            return String::new();
        }

        let mut ctx = String::from("\n--- SKILL KNOWLEDGE (use this to answer correctly) ---\n\n");

        for skill in &skills {
            ctx.push_str(&format!("[{}]\n", skill.name()));
            ctx.push_str(skill.knowledge_context());
            ctx.push('\n');

            let templates = skill.command_templates();
            if !templates.is_empty() {
                ctx.push_str("\nCommand reference:\n");
                for t in templates {
                    ctx.push_str(&format!("  {} → {}", t.task, t.command));
                    if !t.notes.is_empty() {
                        ctx.push_str(&format!("  ({})", t.notes));
                    }
                    ctx.push('\n');
                }
            }
            ctx.push('\n');
        }

        ctx.push_str("--- END SKILL KNOWLEDGE ---\n");
        ctx
    }

    /// Validate an action against all relevant skills.
    pub fn validate(&self, input: &str, action: &Action) -> ValidationResult {
        let skills = self.select(input);
        for skill in &skills {
            match skill.validate(action) {
                ValidationResult::Ok => continue,
                other => return other,
            }
        }
        ValidationResult::Ok
    }

    /// Get post-action hints from relevant skills.
    pub fn post_action_hints(&self, input: &str, action: &Action, output: &str) -> Vec<String> {
        self.select(input)
            .iter()
            .filter_map(|s| s.post_action_hint(action, output))
            .collect()
    }

    /// List all registered skill IDs.
    pub fn list_ids(&self) -> Vec<&'static str> {
        self.skills.iter().map(|s| s.id()).collect()
    }
}

/// Create all built-in skills.
fn default_skills() -> Vec<Box<dyn Skill>> {
    vec![
        Box::new(archlinux::ArchLinuxSkill),
        Box::new(pacman::PacmanSkill),
        Box::new(systemd::SystemdSkill),
        Box::new(filesystem::FilesystemSkill),
        Box::new(networking::NetworkingSkill),
    ]
}

// ─── Utility: keyword matcher ────────────────────────────────────────────────

/// Score relevance by counting keyword matches in the input.
///
/// Each keyword that appears adds `weight` to the score.
/// Returns clamped to 0.0–1.0.
pub(crate) fn keyword_score(input: &str, keywords: &[(&str, f32)]) -> f32 {
    let lower = input.to_lowercase();
    let mut total: f32 = 0.0;
    for (kw, weight) in keywords {
        if lower.contains(&kw.to_lowercase()) {
            total += weight;
        }
    }
    total.min(1.0)
}
