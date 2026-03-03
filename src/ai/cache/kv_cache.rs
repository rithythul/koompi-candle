use candle_core::{Device, DType, Tensor, Result as CandleResult};
use std::collections::HashMap;
use tracing::debug;

// ─── Constants ───────────────────────────────────────────────────────────────

/// Default block size for paged attention (number of tokens per block).
const DEFAULT_BLOCK_SIZE: usize = 16;

// ─── KvCache (layer-level, contiguous) ──────────────────────────────────────

/// KV Cache for transformer attention layers.
///
/// Implements a PagedAttention-inspired caching strategy to efficiently
/// manage key-value tensors across multiple inference requests.
pub struct KvCache {
    /// Cache entries indexed by layer
    layers: Vec<LayerCache>,
    /// Maximum sequence length
    max_seq_len: usize,
    /// Number of attention heads
    num_heads: usize,
    /// Head dimension
    head_dim: usize,
    /// Device to store tensors on
    device: Device,
}

/// Cache for a single transformer layer
struct LayerCache {
    /// Key cache tensor [batch, heads, seq_len, head_dim]
    key: Option<Tensor>,
    /// Value cache tensor [batch, heads, seq_len, head_dim]
    value: Option<Tensor>,
    /// Current sequence length stored
    current_len: usize,
}

impl KvCache {
    /// Create a new KV cache
    pub fn new(
        num_layers: usize,
        num_heads: usize,
        head_dim: usize,
        max_seq_len: usize,
        device: &Device,
    ) -> Self {
        let layers = (0..num_layers)
            .map(|_| LayerCache {
                key: None,
                value: None,
                current_len: 0,
            })
            .collect();

        Self {
            layers,
            max_seq_len,
            num_heads,
            head_dim,
            device: device.clone(),
        }
    }

    /// Append new key-value tensors to the cache for a given layer
    pub fn append(
        &mut self,
        layer_idx: usize,
        new_key: &Tensor,
        new_value: &Tensor,
    ) -> CandleResult<(Tensor, Tensor)> {
        let layer = &mut self.layers[layer_idx];

        let (full_key, full_value) = match (&layer.key, &layer.value) {
            (Some(existing_k), Some(existing_v)) => {
                // Concatenate along the sequence dimension (dim 2)
                let full_k = Tensor::cat(&[existing_k, new_key], 2)?;
                let full_v = Tensor::cat(&[existing_v, new_value], 2)?;
                (full_k, full_v)
            }
            _ => {
                // First entry
                (new_key.clone(), new_value.clone())
            }
        };

        // Update the cache
        layer.current_len = full_key.dim(2)?;
        layer.key = Some(full_key.clone());
        layer.value = Some(full_value.clone());

        Ok((full_key, full_value))
    }

    /// Clear all cache entries
    pub fn clear(&mut self) {
        for layer in &mut self.layers {
            layer.key = None;
            layer.value = None;
            layer.current_len = 0;
        }
    }

    /// Clear cache for a specific layer
    pub fn clear_layer(&mut self, layer_idx: usize) {
        if let Some(layer) = self.layers.get_mut(layer_idx) {
            layer.key = None;
            layer.value = None;
            layer.current_len = 0;
        }
    }

    /// Get the current sequence length in the cache
    pub fn current_seq_len(&self) -> usize {
        self.layers
            .first()
            .map(|l| l.current_len)
            .unwrap_or(0)
    }

    /// Check if the cache is full
    pub fn is_full(&self) -> bool {
        self.current_seq_len() >= self.max_seq_len
    }

    /// Get cache memory usage estimate in bytes
    pub fn memory_usage(&self) -> usize {
        let seq_len = self.current_seq_len();
        if seq_len == 0 {
            return 0;
        }
        // 2 (K+V) * num_layers * num_heads * seq_len * head_dim * sizeof(f32)
        2 * self.layers.len() * self.num_heads * seq_len * self.head_dim * 4
    }
}

// ─── PagedKvCache (block-based, PagedAttention-inspired) ─────────────────────

/// A single fixed-size block that stores KV data for `block_size` tokens.
struct KvBlock {
    /// Key tensor for this block: [num_heads, block_size, head_dim]
    key: Tensor,
    /// Value tensor for this block: [num_heads, block_size, head_dim]
    value: Tensor,
    /// Number of filled slots in this block (0..=block_size).
    filled: usize,
}

/// Block-based paged KV cache for a single transformer layer.
///
/// Instead of one contiguous tensor per sequence, the cache is split into
/// fixed-size blocks (inspired by vLLM's PagedAttention).  This avoids
/// large reallocation on every new token and enables future block-sharing
/// between sequences that share a common prefix.
struct PagedLayerCache {
    /// Ordered list of blocks for this layer.
    blocks: Vec<KvBlock>,
    /// Block size (tokens per block).
    block_size: usize,
}

impl PagedLayerCache {
    fn new(block_size: usize) -> Self {
        Self {
            blocks: Vec::new(),
            block_size,
        }
    }

    /// Total number of tokens currently cached.
    fn len(&self) -> usize {
        if self.blocks.is_empty() {
            return 0;
        }
        (self.blocks.len() - 1) * self.block_size + self.blocks.last().map_or(0, |b| b.filled)
    }

    /// Append a single-token K/V pair: [num_heads, 1, head_dim].
    fn append(
        &mut self,
        key: &Tensor,
        value: &Tensor,
        num_heads: usize,
        head_dim: usize,
        device: &Device,
        dtype: DType,
    ) -> CandleResult<()> {
        // Check if a new block is needed
        let need_new_block = self.blocks.is_empty()
            || self.blocks.last().map_or(true, |b| b.filled >= self.block_size);

        if need_new_block {
            // Allocate a new block filled with zeros
            let block_k = Tensor::zeros(
                (num_heads, self.block_size, head_dim),
                dtype,
                device,
            )?;
            let block_v = Tensor::zeros(
                (num_heads, self.block_size, head_dim),
                dtype,
                device,
            )?;
            self.blocks.push(KvBlock {
                key: block_k,
                value: block_v,
                filled: 0,
            });
        }

        // Write into the last block at slot `filled`
        let block = self.blocks.last_mut().unwrap();
        let slot = block.filled;

        // key / value are [num_heads, 1, head_dim]; squeeze the seq dim
        let k_squeezed = key.squeeze(1)?; // [num_heads, head_dim]
        let v_squeezed = value.squeeze(1)?;

        // Slice-assign into the block tensor at position `slot`
        block.key = block.key.slice_assign(
            &[0..num_heads, slot..slot + 1, 0..head_dim],
            &k_squeezed.unsqueeze(1)?,
        )?;
        block.value = block.value.slice_assign(
            &[0..num_heads, slot..slot + 1, 0..head_dim],
            &v_squeezed.unsqueeze(1)?,
        )?;

        block.filled += 1;
        Ok(())
    }

    /// Materialise the full K and V tensors by concatenating all blocks.
    ///
    /// Returns `(key, value)` each of shape `[num_heads, total_len, head_dim]`.
    fn materialise(&self) -> CandleResult<Option<(Tensor, Tensor)>> {
        if self.blocks.is_empty() {
            return Ok(None);
        }

        let mut key_parts: Vec<Tensor> = Vec::with_capacity(self.blocks.len());
        let mut val_parts: Vec<Tensor> = Vec::with_capacity(self.blocks.len());

        for (i, block) in self.blocks.iter().enumerate() {
            let len = if i == self.blocks.len() - 1 {
                block.filled
            } else {
                self.block_size
            };
            if len == 0 {
                continue;
            }
            // Narrow along the sequence dimension (dim 1)
            key_parts.push(block.key.narrow(1, 0, len)?);
            val_parts.push(block.value.narrow(1, 0, len)?);
        }

        if key_parts.is_empty() {
            return Ok(None);
        }

        let full_key = Tensor::cat(&key_parts, 1)?;
        let full_val = Tensor::cat(&val_parts, 1)?;
        Ok(Some((full_key, full_val)))
    }

    fn clear(&mut self) {
        self.blocks.clear();
    }

    /// Memory usage in bytes (approximate, assuming f32).
    fn memory_usage(&self, num_heads: usize, head_dim: usize) -> usize {
        self.blocks.len() * num_heads * self.block_size * head_dim * 4 * 2
    }
}

/// A full paged KV cache spanning all transformer layers.
pub struct PagedKvCache {
    layers: Vec<PagedLayerCache>,
    num_heads: usize,
    head_dim: usize,
    block_size: usize,
    device: Device,
    dtype: DType,
}

impl PagedKvCache {
    /// Create a paged KV cache.
    pub fn new(
        num_layers: usize,
        num_heads: usize,
        head_dim: usize,
        device: &Device,
        dtype: DType,
    ) -> Self {
        Self::with_block_size(num_layers, num_heads, head_dim, DEFAULT_BLOCK_SIZE, device, dtype)
    }

    /// Create a paged KV cache with a custom block size.
    pub fn with_block_size(
        num_layers: usize,
        num_heads: usize,
        head_dim: usize,
        block_size: usize,
        device: &Device,
        dtype: DType,
    ) -> Self {
        let layers = (0..num_layers)
            .map(|_| PagedLayerCache::new(block_size))
            .collect();

        Self {
            layers,
            num_heads,
            head_dim,
            block_size,
            device: device.clone(),
            dtype,
        }
    }

    /// Append a single-token KV pair for a given layer.
    ///
    /// `key` and `value` should be `[num_heads, 1, head_dim]`.
    pub fn append(
        &mut self,
        layer_idx: usize,
        key: &Tensor,
        value: &Tensor,
    ) -> CandleResult<()> {
        self.layers[layer_idx].append(
            key,
            value,
            self.num_heads,
            self.head_dim,
            &self.device,
            self.dtype,
        )
    }

    /// Materialise the full KV for a layer (for passing into attention).
    pub fn get_layer(&self, layer_idx: usize) -> CandleResult<Option<(Tensor, Tensor)>> {
        self.layers[layer_idx].materialise()
    }

    /// Current sequence length.
    pub fn seq_len(&self) -> usize {
        self.layers.first().map_or(0, |l| l.len())
    }

    /// Clear all layers.
    pub fn clear(&mut self) {
        for layer in &mut self.layers {
            layer.clear();
        }
    }

    /// Number of allocated blocks (across all layers).
    pub fn total_blocks(&self) -> usize {
        self.layers.iter().map(|l| l.blocks.len()).sum()
    }

    /// Memory usage in bytes (approximate).
    pub fn memory_usage(&self) -> usize {
        self.layers
            .iter()
            .map(|l| l.memory_usage(self.num_heads, self.head_dim))
            .sum()
    }

    /// Block size in tokens.
    pub fn block_size(&self) -> usize {
        self.block_size
    }
}

// ─── Cache Pool ──────────────────────────────────────────────────────────────

/// Pool of KV caches for managing multiple concurrent requests.
///
/// In a continuous-batching setup each in-flight request gets its own
/// cache entry. Completed requests are evicted immediately; if the pool
/// reaches capacity the oldest idle entry is evicted (LRU-style).
pub struct CachePool {
    caches: HashMap<String, KvCache>,
    max_caches: usize,
}

impl CachePool {
    /// Create a new cache pool
    pub fn new(max_caches: usize) -> Self {
        Self {
            caches: HashMap::new(),
            max_caches,
        }
    }

    /// Get or create a cache for a request
    pub fn get_or_create(
        &mut self,
        request_id: &str,
        num_layers: usize,
        num_heads: usize,
        head_dim: usize,
        max_seq_len: usize,
        device: &Device,
    ) -> &mut KvCache {
        if !self.caches.contains_key(request_id) {
            // Evict oldest if at capacity
            if self.caches.len() >= self.max_caches {
                if let Some(oldest_key) = self.caches.keys().next().cloned() {
                    debug!("CachePool: evicting entry '{}'", oldest_key);
                    self.caches.remove(&oldest_key);
                }
            }

            let cache = KvCache::new(num_layers, num_heads, head_dim, max_seq_len, device);
            self.caches.insert(request_id.to_string(), cache);
        }

        self.caches.get_mut(request_id).unwrap()
    }

    /// Remove a cache for a completed request
    pub fn remove(&mut self, request_id: &str) {
        self.caches.remove(request_id);
    }

    /// Clear all caches
    pub fn clear(&mut self) {
        self.caches.clear();
    }

    /// Number of active entries.
    pub fn len(&self) -> usize {
        self.caches.len()
    }

    /// Whether the pool is empty.
    pub fn is_empty(&self) -> bool {
        self.caches.is_empty()
    }

    /// Get total memory usage across all caches
    pub fn total_memory_usage(&self) -> usize {
        self.caches.values().map(|c| c.memory_usage()).sum()
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{Device, DType, Tensor};

    #[test]
    fn test_kv_cache_basic() {
        let mut cache = KvCache::new(2, 4, 64, 128, &Device::Cpu);
        assert_eq!(cache.current_seq_len(), 0);
        assert!(!cache.is_full());
        assert_eq!(cache.memory_usage(), 0);

        // Append a [1, 4, 3, 64] tensor (batch=1, heads=4, seq=3, dim=64)
        let key = Tensor::zeros((1, 4, 3, 64), DType::F32, &Device::Cpu).unwrap();
        let val = Tensor::zeros((1, 4, 3, 64), DType::F32, &Device::Cpu).unwrap();
        let (k, v) = cache.append(0, &key, &val).unwrap();
        assert_eq!(cache.current_seq_len(), 0); // layer 1 untouched
        assert_eq!(k.dims(), &[1, 4, 3, 64]);

        cache.clear();
        assert_eq!(cache.current_seq_len(), 0);
    }

    #[test]
    fn test_cache_pool() {
        let mut pool = CachePool::new(2);
        assert!(pool.is_empty());

        pool.get_or_create("req-1", 2, 4, 64, 128, &Device::Cpu);
        pool.get_or_create("req-2", 2, 4, 64, 128, &Device::Cpu);
        assert_eq!(pool.len(), 2);

        // Adding a third should evict the oldest
        pool.get_or_create("req-3", 2, 4, 64, 128, &Device::Cpu);
        assert_eq!(pool.len(), 2);
        assert!(!pool.caches.contains_key("req-1"));

        pool.remove("req-2");
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn test_paged_kv_cache_basic() {
        let mut cache = PagedKvCache::new(2, 4, 64, &Device::Cpu, DType::F32);
        assert_eq!(cache.seq_len(), 0);
        assert_eq!(cache.total_blocks(), 0);

        // Append single tokens
        for _ in 0..20 {
            let k = Tensor::zeros((4, 1, 64), DType::F32, &Device::Cpu).unwrap();
            let v = Tensor::zeros((4, 1, 64), DType::F32, &Device::Cpu).unwrap();
            cache.append(0, &k, &v).unwrap();
            cache.append(1, &k, &v).unwrap();
        }
        assert_eq!(cache.seq_len(), 20);
        // 20 tokens / 16 per block = 2 blocks per layer, 2 layers = 4
        assert_eq!(cache.total_blocks(), 4);

        // Materialise layer 0
        let (k, v) = cache.get_layer(0).unwrap().unwrap();
        assert_eq!(k.dim(1).unwrap(), 20);
        assert_eq!(v.dim(1).unwrap(), 20);

        cache.clear();
        assert_eq!(cache.seq_len(), 0);
        assert_eq!(cache.total_blocks(), 0);
    }

    #[test]
    fn test_paged_kv_cache_custom_block_size() {
        let mut cache = PagedKvCache::with_block_size(1, 2, 32, 4, &Device::Cpu, DType::F32);
        for _ in 0..5 {
            let k = Tensor::zeros((2, 1, 32), DType::F32, &Device::Cpu).unwrap();
            let v = Tensor::zeros((2, 1, 32), DType::F32, &Device::Cpu).unwrap();
            cache.append(0, &k, &v).unwrap();
        }
        // 5 tokens, block_size=4 → 2 blocks
        assert_eq!(cache.total_blocks(), 2);
        assert_eq!(cache.seq_len(), 5);
    }
}
