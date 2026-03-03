//! Comprehensive benchmarking suite for koompi AI inference.
//!
//! Run with:
//!   cargo bench
//!   cargo bench -- --output-format bencher
//!
//! These benchmarks require a model to be available. Set the
//! environment variable `KOOMPI_BENCH_MODEL` to a GGUF file path
//! or the benchmarks will be skipped gracefully.

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use std::time::Duration;

/// Helper: try to load an inference engine from env or skip.
fn try_engine() -> Option<koompi::ai::inference::InferenceEngine> {
    let model_path = std::env::var("KOOMPI_BENCH_MODEL").ok()?;
    koompi::ai::inference::InferenceEngine::new(&model_path, 2048, 1, None).ok()
}

// ─── Sampler micro-benchmarks (always runnable, no model needed) ─────────────

fn bench_sampler(c: &mut Criterion) {
    use candle_core::{Device, Tensor};
    use koompi::ai::sampler::LogitsProcessor;

    let vocab_size = 32000; // typical Llama vocab
    let logits_data: Vec<f32> = (0..vocab_size).map(|i| (i as f32) * 0.001).collect();
    let logits = Tensor::new(logits_data.as_slice(), &Device::Cpu).unwrap();

    let mut group = c.benchmark_group("sampler");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(3));

    group.bench_function("greedy_32k_vocab", |b| {
        let mut proc = LogitsProcessor::new(42, 0.0, None, None);
        b.iter(|| {
            proc.sample(black_box(&logits), &[]).unwrap();
        })
    });

    group.bench_function("temp0.7_topk40_topp0.9", |b| {
        let mut proc = LogitsProcessor::new(42, 0.7, Some(0.9), Some(40));
        b.iter(|| {
            proc.sample(black_box(&logits), &[]).unwrap();
        })
    });

    group.bench_function("temp1.0_topk100_repeat", |b| {
        let mut proc = LogitsProcessor::new(42, 1.0, Some(0.95), Some(100))
            .with_repeat_penalty(1.3, 64);
        let prev: Vec<u32> = (0..64).collect();
        b.iter(|| {
            proc.sample(black_box(&logits), black_box(&prev)).unwrap();
        })
    });

    group.finish();
}

// ─── KV cache benchmarks ────────────────────────────────────────────────────

fn bench_kv_cache(c: &mut Criterion) {
    use candle_core::{DType, Device, Tensor};
    use koompi::ai::cache::kv_cache::{KvCache, PagedKvCache};

    let mut group = c.benchmark_group("kv_cache");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(3));

    let num_heads = 32;
    let head_dim = 128;
    let num_layers = 1;

    // Contiguous cache: append single tokens
    group.bench_function("contiguous_append_100", |b| {
        b.iter(|| {
            let mut cache = KvCache::new(num_layers, num_heads, head_dim, 4096, &Device::Cpu);
            for _ in 0..100 {
                let k = Tensor::zeros((1, num_heads, 1, head_dim), DType::F32, &Device::Cpu).unwrap();
                let v = Tensor::zeros((1, num_heads, 1, head_dim), DType::F32, &Device::Cpu).unwrap();
                let _ = cache.append(0, &k, &v);
            }
        })
    });

    // Paged cache: append single tokens
    for &seq_len in &[100usize, 512, 1024] {
        group.bench_with_input(
            BenchmarkId::new("paged_append", seq_len),
            &seq_len,
            |b, &n| {
                b.iter(|| {
                    let mut cache = PagedKvCache::new(
                        num_layers, num_heads, head_dim, &Device::Cpu, DType::F32,
                    );
                    for _ in 0..n {
                        let k = Tensor::zeros((num_heads, 1, head_dim), DType::F32, &Device::Cpu).unwrap();
                        let v = Tensor::zeros((num_heads, 1, head_dim), DType::F32, &Device::Cpu).unwrap();
                        let _ = cache.append(0, &k, &v);
                    }
                })
            },
        );
    }

    // Paged cache: materialise
    group.bench_function("paged_materialise_512", |b| {
        let mut cache = PagedKvCache::new(
            num_layers, num_heads, head_dim, &Device::Cpu, DType::F32,
        );
        for _ in 0..512 {
            let k = Tensor::zeros((num_heads, 1, head_dim), DType::F32, &Device::Cpu).unwrap();
            let v = Tensor::zeros((num_heads, 1, head_dim), DType::F32, &Device::Cpu).unwrap();
            let _ = cache.append(0, &k, &v);
        }
        b.iter(|| {
            let _ = cache.get_layer(0);
        })
    });

    group.finish();
}

// ─── Tokenizer benchmarks (if available) ─────────────────────────────────────

fn bench_chat_template(c: &mut Criterion) {
    use koompi::ai::tokenizer::{apply_chat_template, ChatMessage, ChatTemplate};

    let messages: Vec<ChatMessage> = vec![
        ChatMessage { role: "system".into(), content: "You are a helpful assistant.".into() },
        ChatMessage { role: "user".into(), content: "Tell me about Arch Linux package management and how to resolve dependency conflicts when performing a full system update.".into() },
        ChatMessage { role: "assistant".into(), content: "When running pacman -Syu you might encounter dependency conflicts...".into() },
        ChatMessage { role: "user".into(), content: "Can you give me specific commands?".into() },
    ];

    let mut group = c.benchmark_group("chat_template");
    group.warm_up_time(Duration::from_millis(300));

    for template in &[
        ChatTemplate::Llama2,
        ChatTemplate::Llama3,
        ChatTemplate::Mistral,
        ChatTemplate::ChatML,
        ChatTemplate::Raw,
    ] {
        group.bench_with_input(
            BenchmarkId::new("format", format!("{:?}", template)),
            template,
            |b, t| {
                b.iter(|| {
                    apply_chat_template(black_box(&messages), *t);
                })
            },
        );
    }

    group.finish();
}

// ─── End-to-end inference benchmarks (model required) ────────────────────────

fn bench_inference(c: &mut Criterion) {
    let engine = match try_engine() {
        Some(e) => e,
        None => {
            eprintln!(
                "Skipping inference benchmarks: set KOOMPI_BENCH_MODEL=/path/to/model.gguf"
            );
            return;
        }
    };

    // We need interior mutability for criterion's closure
    let engine = std::sync::Mutex::new(engine);

    let mut group = c.benchmark_group("inference");
    group.sample_size(10);
    group.measurement_time(Duration::from_secs(30));

    let short_prompt = "What is Rust?";
    let medium_prompt =
        "Explain the benefits of using Rust for systems programming in exactly three paragraphs.";
    let long_prompt = "Write a detailed tutorial on how to set up an Arch Linux system from scratch, including disk partitioning, base install, bootloader configuration, and post-install steps. Be thorough.";

    for (label, prompt, max_tokens) in &[
        ("short_32tok", short_prompt, 32usize),
        ("medium_128tok", medium_prompt, 128),
        ("long_256tok", long_prompt, 256),
    ] {
        group.bench_function(*label, |b| {
            let config = koompi::ai::inference::GenerationConfig {
                max_tokens: *max_tokens,
                temperature: 0.0, // greedy for reproducibility
                top_p: None,
                top_k: None,
                repeat_penalty: 1.0,
                repeat_last_n: 0,
                seed: 42,
                stop_sequences: Vec::new(),
            };
            b.iter(|| {
                let mut eng = engine.lock().unwrap();
                eng.clear_cache();
                let _ = eng.generate(black_box(prompt), black_box(&config));
            })
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_sampler,
    bench_kv_cache,
    bench_chat_template,
    bench_inference,
);
criterion_main!(benches);
