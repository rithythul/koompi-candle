//! Curated model registry with hardware-aware recommendations.
//!
//! Ships an embedded catalog of tested GGUF models. Each entry knows
//! its HuggingFace repo, filename, approximate size, and minimum RAM
//! so the first-run wizard can recommend models that fit the machine.

use serde::{Deserialize, Serialize};

use crate::ai::hardware::{HardwareProfile, HardwareTier};

// ─── Catalog Entry ───────────────────────────────────────────────────────────

/// A single model entry in the curated catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// Short human-readable name (e.g., "Qwen2.5-7B-Instruct").
    pub name: String,
    /// HuggingFace repository ID (e.g., "Qwen/Qwen2.5-7B-Instruct-GGUF").
    pub repo_id: String,
    /// Filename within the repo (e.g., "qwen2.5-7b-instruct-q5_k_m.gguf").
    pub filename: String,
    /// Approximate download size in bytes.
    pub size_bytes: u64,
    /// Minimum available RAM in GiB to run this model.
    pub min_ram_gib: f64,
    /// Parameter count label (e.g., "7B", "3B", "70B").
    pub params: String,
    /// Quantization method (e.g., "Q5_K_M", "Q4_K_M").
    pub quant: String,
    /// Short description of the model's strength.
    pub description: String,
    /// Tags for filtering (e.g., "general", "coding", "fast").
    pub tags: Vec<String>,
    /// Minimum hardware tier required.
    pub min_tier: HardwareTier,
}

impl CatalogEntry {
    /// Download size in GiB for display.
    pub fn size_gib(&self) -> f64 {
        self.size_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    /// Human-readable size string (e.g., "5.3 GB").
    pub fn size_display(&self) -> String {
        format!("{:.1} GB", self.size_gib())
    }
}

// ─── Registry ────────────────────────────────────────────────────────────────

/// The model registry — holds the curated catalog and recommends models.
pub struct ModelRegistry {
    catalog: Vec<CatalogEntry>,
}

impl ModelRegistry {
    /// Create a registry with the built-in catalog.
    pub fn new() -> Self {
        Self {
            catalog: built_in_catalog(),
        }
    }

    /// All catalog entries.
    pub fn all(&self) -> &[CatalogEntry] {
        &self.catalog
    }

    /// Alias for `all()`.
    pub fn catalog(&self) -> &[CatalogEntry] {
        &self.catalog
    }

    /// Recommend models that fit the given hardware profile.
    ///
    /// Returns entries sorted by preference (best fit first).
    pub fn recommend(&self, hw: &HardwareProfile) -> Vec<&CatalogEntry> {
        let tier = hw.tier();
        let max_gib = hw.max_model_gib();

        let mut suitable: Vec<&CatalogEntry> = self
            .catalog
            .iter()
            .filter(|e| e.min_ram_gib <= max_gib)
            .filter(|e| e.min_tier <= tier)
            .collect();

        // Sort: prefer larger models that still fit (better quality),
        // but put "general" tagged models first.
        suitable.sort_by(|a, b| {
            let a_general = a.tags.contains(&"general".to_string());
            let b_general = b.tags.contains(&"general".to_string());
            // General first, then by size (larger = better quality)
            b_general
                .cmp(&a_general)
                .then_with(|| b.size_bytes.cmp(&a.size_bytes))
        });

        suitable
    }

    /// Find a catalog entry by short name (case-insensitive partial match).
    pub fn find_by_name(&self, query: &str) -> Option<&CatalogEntry> {
        let q = query.to_lowercase();
        self.catalog
            .iter()
            .find(|e| e.name.to_lowercase().contains(&q))
    }

    /// Find a catalog entry by exact repo ID.
    pub fn find_by_repo(&self, repo_id: &str) -> Option<&CatalogEntry> {
        self.catalog.iter().find(|e| e.repo_id == repo_id)
    }
}

impl Default for ModelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Built-in Catalog ────────────────────────────────────────────────────────

/// The curated list of recommended models, tested with koompi.
fn built_in_catalog() -> Vec<CatalogEntry> {
    vec![
        // ── Minimal tier (< 5 GB) ───────────────────────────────────
        CatalogEntry {
            name: "Qwen2.5-1.5B-Instruct".into(),
            repo_id: "Qwen/Qwen2.5-1.5B-Instruct-GGUF".into(),
            filename: "qwen2.5-1.5b-instruct-q5_k_m.gguf".into(),
            size_bytes: 1_200_000_000,
            min_ram_gib: 2.0,
            params: "1.5B".into(),
            quant: "Q5_K_M".into(),
            description: "Tiny but capable. Good for simple tasks on low-RAM systems.".into(),
            tags: vec!["general".into(), "fast".into()],
            min_tier: HardwareTier::Minimal,
        },
        CatalogEntry {
            name: "Llama-3.2-3B-Instruct".into(),
            repo_id: "bartowski/Llama-3.2-3B-Instruct-GGUF".into(),
            filename: "Llama-3.2-3B-Instruct-Q5_K_M.gguf".into(),
            size_bytes: 2_300_000_000,
            min_ram_gib: 3.5,
            params: "3B".into(),
            quant: "Q5_K_M".into(),
            description: "Fast and lightweight. Good balance for basic tasks.".into(),
            tags: vec!["general".into(), "fast".into()],
            min_tier: HardwareTier::Minimal,
        },

        // ── Low tier (5-12 GB) ───────────────────────────────────────
        CatalogEntry {
            name: "Qwen2.5-7B-Instruct".into(),
            repo_id: "Qwen/Qwen2.5-7B-Instruct-GGUF".into(),
            filename: "qwen2.5-7b-instruct-q5_k_m.gguf".into(),
            size_bytes: 5_500_000_000,
            min_ram_gib: 6.5,
            params: "7B".into(),
            quant: "Q5_K_M".into(),
            description: "Recommended default. Strong general assistant.".into(),
            tags: vec!["general".into(), "recommended".into()],
            min_tier: HardwareTier::Low,
        },
        CatalogEntry {
            name: "Mistral-7B-Instruct-v0.3".into(),
            repo_id: "bartowski/Mistral-7B-Instruct-v0.3-GGUF".into(),
            filename: "Mistral-7B-Instruct-v0.3-Q5_K_M.gguf".into(),
            size_bytes: 5_100_000_000,
            min_ram_gib: 6.0,
            params: "7B".into(),
            quant: "Q5_K_M".into(),
            description: "Balanced quality and speed. Good instruction following.".into(),
            tags: vec!["general".into()],
            min_tier: HardwareTier::Low,
        },
        CatalogEntry {
            name: "DeepSeek-Coder-V2-Lite".into(),
            repo_id: "bartowski/DeepSeek-Coder-V2-Lite-Instruct-GGUF".into(),
            filename: "DeepSeek-Coder-V2-Lite-Instruct-Q5_K_M.gguf".into(),
            size_bytes: 4_700_000_000,
            min_ram_gib: 5.5,
            params: "6.7B".into(),
            quant: "Q5_K_M".into(),
            description: "Best coding model in the lightweight class.".into(),
            tags: vec!["coding".into()],
            min_tier: HardwareTier::Low,
        },
        CatalogEntry {
            name: "Qwen2.5-Coder-7B-Instruct".into(),
            repo_id: "Qwen/Qwen2.5-Coder-7B-Instruct-GGUF".into(),
            filename: "qwen2.5-coder-7b-instruct-q5_k_m.gguf".into(),
            size_bytes: 5_500_000_000,
            min_ram_gib: 6.5,
            params: "7B".into(),
            quant: "Q5_K_M".into(),
            description: "Strong coding model with multilingual support.".into(),
            tags: vec!["coding".into()],
            min_tier: HardwareTier::Low,
        },

        // ── Mid tier (12-24 GB) ──────────────────────────────────────
        CatalogEntry {
            name: "Qwen2.5-14B-Instruct".into(),
            repo_id: "Qwen/Qwen2.5-14B-Instruct-GGUF".into(),
            filename: "qwen2.5-14b-instruct-q5_k_m.gguf".into(),
            size_bytes: 10_500_000_000,
            min_ram_gib: 12.0,
            params: "14B".into(),
            quant: "Q5_K_M".into(),
            description: "Excellent reasoning. Best quality in the mid-tier.".into(),
            tags: vec!["general".into(), "recommended".into()],
            min_tier: HardwareTier::Mid,
        },
        CatalogEntry {
            name: "CodeLlama-13B-Instruct".into(),
            repo_id: "bartowski/CodeLlama-13B-Instruct-GGUF".into(),
            filename: "CodeLlama-13B-Instruct-Q5_K_M.gguf".into(),
            size_bytes: 9_300_000_000,
            min_ram_gib: 11.0,
            params: "13B".into(),
            quant: "Q5_K_M".into(),
            description: "Strong code generation and understanding.".into(),
            tags: vec!["coding".into()],
            min_tier: HardwareTier::Mid,
        },

        // ── High tier (24-48 GB) ─────────────────────────────────────
        CatalogEntry {
            name: "Qwen2.5-32B-Instruct".into(),
            repo_id: "Qwen/Qwen2.5-32B-Instruct-GGUF".into(),
            filename: "qwen2.5-32b-instruct-q4_k_m.gguf".into(),
            size_bytes: 20_000_000_000,
            min_ram_gib: 24.0,
            params: "32B".into(),
            quant: "Q4_K_M".into(),
            description: "Near-frontier quality. Excellent for complex tasks.".into(),
            tags: vec!["general".into(), "recommended".into()],
            min_tier: HardwareTier::High,
        },

        // ── Server tier (48+ GB) ─────────────────────────────────────
        CatalogEntry {
            name: "Qwen2.5-72B-Instruct".into(),
            repo_id: "Qwen/Qwen2.5-72B-Instruct-GGUF".into(),
            filename: "qwen2.5-72b-instruct-q4_k_m.gguf".into(),
            size_bytes: 42_000_000_000,
            min_ram_gib: 48.0,
            params: "72B".into(),
            quant: "Q4_K_M".into(),
            description: "Frontier-class local model. Outstanding reasoning.".into(),
            tags: vec!["general".into(), "recommended".into()],
            min_tier: HardwareTier::Server,
        },
        CatalogEntry {
            name: "Llama-3-70B-Instruct".into(),
            repo_id: "bartowski/Meta-Llama-3-70B-Instruct-GGUF".into(),
            filename: "Meta-Llama-3-70B-Instruct-Q4_K_M.gguf".into(),
            size_bytes: 40_000_000_000,
            min_ram_gib: 46.0,
            params: "70B".into(),
            quant: "Q4_K_M".into(),
            description: "Meta's flagship. Excellent across all tasks.".into(),
            tags: vec!["general".into()],
            min_tier: HardwareTier::Server,
        },
    ]
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_has_entries() {
        let reg = ModelRegistry::new();
        assert!(!reg.all().is_empty());
    }

    #[test]
    fn test_recommend_filters_by_ram() {
        let reg = ModelRegistry::new();

        // 4 GB available — should only get small models
        let hw = HardwareProfile {
            ram_total: 8 * 1024 * 1024 * 1024,
            ram_available: 4 * 1024 * 1024 * 1024,
            cpu_cores: 4,
            cpu_name: "Test".into(),
            has_nvidia: false,
            has_amd_gpu: false,
            gpu_name: None,
            vram_bytes: None,
            cuda_compiled: false,
            metal_compiled: false,
        };

        let recs = reg.recommend(&hw);
        // All recommended models should fit in ~3.2 GB (80% of 4GB)
        for entry in &recs {
            assert!(entry.min_ram_gib <= hw.max_model_gib());
        }
    }

    #[test]
    fn test_find_by_name() {
        let reg = ModelRegistry::new();
        assert!(reg.find_by_name("qwen2.5-7b").is_some());
        assert!(reg.find_by_name("MISTRAL").is_some());
        assert!(reg.find_by_name("nonexistent-xyz").is_none());
    }
}
