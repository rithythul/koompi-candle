//! Token sampling strategies for autoregressive text generation.
//!
//! Supports temperature scaling, top-k filtering, top-p (nucleus) sampling,
//! and repetition penalty. These can be combined for high-quality generation.

use anyhow::{Context, Result};
use candle_core::{DType, IndexOp, Tensor, D};
use rand::distributions::Distribution;
use rand::SeedableRng;
use std::collections::HashSet;

/// Processes raw logits from the model into a sampled token ID.
///
/// Applies (in order):
/// 1. Repetition penalty on previously generated tokens
/// 2. Temperature scaling
/// 3. Top-K filtering (keep only K highest logits)
/// 4. Softmax → probabilities
/// 5. Top-P (nucleus) filtering
/// 6. Weighted random sampling
pub struct LogitsProcessor {
    rng: rand::rngs::StdRng,
    temperature: f64,
    top_p: Option<f64>,
    top_k: Option<usize>,
    repeat_penalty: f32,
    repeat_last_n: usize,
}

impl LogitsProcessor {
    /// Create a new LogitsProcessor.
    ///
    /// - `seed`: Random seed for reproducible sampling
    /// - `temperature`: Scaling factor (0 = greedy, 1 = neutral, >1 = creative)
    /// - `top_p`: Nucleus sampling threshold (e.g., 0.9)
    /// - `top_k`: Keep only top K tokens (e.g., 40)
    pub fn new(
        seed: u64,
        temperature: f64,
        top_p: Option<f64>,
        top_k: Option<usize>,
    ) -> Self {
        Self {
            rng: rand::rngs::StdRng::seed_from_u64(seed),
            temperature,
            top_p,
            top_k,
            repeat_penalty: 1.1,
            repeat_last_n: 64,
        }
    }

    /// Configure repetition penalty.
    ///
    /// - `penalty`: Multiplicative penalty (1.0 = no penalty, >1.0 = penalize)
    /// - `last_n`: How many recent tokens to check for repetition
    pub fn with_repeat_penalty(mut self, penalty: f32, last_n: usize) -> Self {
        self.repeat_penalty = penalty;
        self.repeat_last_n = last_n;
        self
    }

    /// Set temperature dynamically.
    pub fn set_temperature(&mut self, temperature: f64) {
        self.temperature = temperature;
    }

    /// Sample the next token from model logits.
    ///
    /// `logits` should be shape `[vocab_size]` or `[1, vocab_size]`.
    /// `tokens` is the list of previously generated token IDs.
    pub fn sample(&mut self, logits: &Tensor, tokens: &[u32]) -> Result<u32> {
        // Ensure logits are 1-D float
        let logits = logits.to_dtype(DType::F32)?;
        let logits = match logits.dims().len() {
            1 => logits,
            2 => logits.squeeze(0)?,
            3 => logits.i((.., logits.dim(1)? - 1, ..))?.squeeze(0)?,
            n => anyhow::bail!("Unexpected logits shape with {} dimensions", n),
        };

        // 1. Apply repetition penalty
        let logits = if self.repeat_penalty != 1.0 && !tokens.is_empty() {
            let start = tokens.len().saturating_sub(self.repeat_last_n);
            candle_transformers::utils::apply_repeat_penalty(
                &logits,
                self.repeat_penalty,
                &tokens[start..],
            )?
        } else {
            logits
        };

        // 2. Greedy decoding (temperature ≈ 0)
        if self.temperature < 1e-7 {
            let token = logits.argmax(D::Minus1)?.to_scalar::<u32>()?;
            return Ok(token);
        }

        // 3. Apply temperature
        let logits = (&logits / self.temperature)?;
        let mut logits_vec = logits.to_vec1::<f32>()?;

        // 4. Top-K filtering
        if let Some(top_k) = self.top_k {
            apply_top_k(&mut logits_vec, top_k);
        }

        // 5. Convert to probabilities (numerically stable softmax)
        let max_logit = logits_vec
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        let mut probs: Vec<f32> = logits_vec.iter().map(|&x| (x - max_logit).exp()).collect();
        let sum: f32 = probs.iter().sum();
        if sum <= 0.0 {
            // Fallback: uniform over non-neg-infinity tokens
            for p in probs.iter_mut() {
                *p = if *p > 0.0 { 1.0 } else { 0.0 };
            }
            let sum: f32 = probs.iter().sum();
            if sum <= 0.0 {
                anyhow::bail!("All logits are -infinity after filtering");
            }
            for p in probs.iter_mut() {
                *p /= sum;
            }
        } else {
            for p in probs.iter_mut() {
                *p /= sum;
            }
        }

        // 6. Top-P (nucleus) filtering
        if let Some(top_p) = self.top_p {
            apply_top_p(&mut probs, top_p as f32);
        }

        // 7. Sample from categorical distribution
        let dist = rand::distributions::WeightedIndex::new(&probs)
            .context("Failed to create sampling distribution from probabilities")?;
        Ok(dist.sample(&mut self.rng) as u32)
    }
}

/// Keep only the top-K logits, set the rest to -infinity.
fn apply_top_k(logits: &mut [f32], k: usize) {
    if k >= logits.len() {
        return;
    }

    // Find the K-th largest value
    let mut sorted: Vec<f32> = logits.to_vec();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let threshold = sorted[k.min(sorted.len() - 1)];

    for logit in logits.iter_mut() {
        if *logit < threshold {
            *logit = f32::NEG_INFINITY;
        }
    }
}

/// Apply nucleus (top-p) filtering: keep the smallest set of tokens whose
/// cumulative probability exceeds `p`, zero out the rest, and renormalize.
fn apply_top_p(probs: &mut [f32], p: f32) {
    if p >= 1.0 {
        return;
    }

    // Sort indices by probability (descending)
    let mut indexed: Vec<(usize, f32)> = probs.iter().copied().enumerate().collect();
    indexed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Find cutoff
    let mut cumsum = 0.0f32;
    let mut keep = HashSet::new();
    for (idx, prob) in &indexed {
        cumsum += prob;
        keep.insert(*idx);
        if cumsum >= p {
            break;
        }
    }

    // Zero out tokens outside the nucleus
    let mut sum = 0.0f32;
    for (i, prob) in probs.iter_mut().enumerate() {
        if !keep.contains(&i) {
            *prob = 0.0;
        } else {
            sum += *prob;
        }
    }

    // Renormalize
    if sum > 0.0 {
        for prob in probs.iter_mut() {
            *prob /= sum;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::Device;

    #[test]
    fn test_greedy_sampling() {
        let mut processor = LogitsProcessor::new(42, 0.0, None, None);
        // Create logits where token 3 is the highest
        let logits = Tensor::new(&[1.0f32, 2.0, 3.0, 10.0, 0.5], &Device::Cpu).unwrap();
        let token = processor.sample(&logits, &[]).unwrap();
        assert_eq!(token, 3); // Index of max value
    }

    #[test]
    fn test_temperature_sampling() {
        let mut processor = LogitsProcessor::new(42, 1.0, None, None);
        let logits = Tensor::new(&[1.0f32, 2.0, 3.0, 4.0, 5.0], &Device::Cpu).unwrap();
        // With temperature 1.0, sampling should be probabilistic
        let mut counts = [0u32; 5];
        for _ in 0..1000 {
            let token = processor.sample(&logits, &[]).unwrap();
            counts[token as usize] += 1;
        }
        // Token 4 (logit=5.0) should be sampled most often
        assert!(counts[4] > counts[0]);
    }

    #[test]
    fn test_top_k() {
        let mut logits = vec![1.0, 5.0, 3.0, 4.0, 2.0];
        apply_top_k(&mut logits, 2);
        // Only the top 2 (5.0 and 4.0) should remain
        assert!(logits[0] == f32::NEG_INFINITY); // 1.0 filtered
        assert!(logits[1] == 5.0); // kept
        assert!(logits[4] == f32::NEG_INFINITY); // 2.0 filtered
    }

    #[test]
    fn test_top_p() {
        let mut probs = vec![0.1, 0.5, 0.3, 0.05, 0.05];
        apply_top_p(&mut probs, 0.8);
        // Top-p 0.8: keep 0.5 + 0.3 = 0.8 which meets threshold
        assert!(probs[3] == 0.0 || probs[4] == 0.0); // Small probs zeroed
        let sum: f32 = probs.iter().sum();
        assert!((sum - 1.0).abs() < 0.01); // Renormalized
    }

    #[test]
    fn test_repeat_penalty() {
        let mut processor = LogitsProcessor::new(42, 0.0, None, None)
            .with_repeat_penalty(2.0, 64);
        // Token 3 was recently generated; it should be penalized
        let logits = Tensor::new(&[1.0f32, 1.0, 1.0, 5.0, 1.0], &Device::Cpu).unwrap();
        let _token = processor.sample(&logits, &[3]).unwrap();
        // With penalty 2.0, token 3's logit goes from 5.0 to 2.5 which may still be highest
        // But let's verify with stronger scenario
        let logits2 = Tensor::new(&[4.9f32, 1.0, 1.0, 5.0, 1.0], &Device::Cpu).unwrap();
        let token2 = processor.sample(&logits2, &[3]).unwrap();
        // Token 3 penalized: 5.0/2.0 = 2.5 < 4.9, so token 0 wins
        assert_eq!(token2, 0);
    }
}
