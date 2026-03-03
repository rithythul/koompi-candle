//! AI module tests.

use koompi::ai::inference::GenerationConfig;
use koompi::ai::sampler::LogitsProcessor;
use koompi::ai::tokenizer::{self, ChatTemplate, ChatMessage};
use candle_core::{Device, Tensor};

// ─── GenerationConfig tests ──────────────────────────────────────────────────

#[test]
fn test_generation_config_defaults() {
    let config = GenerationConfig::default();
    assert_eq!(config.max_tokens, 2048);
    assert!((config.temperature - 0.7).abs() < 1e-6);
    assert_eq!(config.top_p, Some(0.9));
    assert_eq!(config.top_k, Some(40));
    assert!((config.repeat_penalty - 1.1).abs() < 1e-6);
    assert_eq!(config.repeat_last_n, 64);
    assert!(config.stop_sequences.is_empty());
}

#[test]
fn test_generation_config_greedy() {
    let config = GenerationConfig::greedy(512);
    assert_eq!(config.max_tokens, 512);
    assert!(config.temperature.abs() < 1e-6);
    assert_eq!(config.top_p, None);
    assert_eq!(config.top_k, None);
    assert!((config.repeat_penalty - 1.0).abs() < 1e-6);
}

#[test]
fn test_generation_config_from_api() {
    let config = GenerationConfig::from_api(
        1024, 0.5, Some(0.95), Some(vec!["STOP".to_string()]),
    );
    assert_eq!(config.max_tokens, 1024);
    assert!((config.temperature - 0.5).abs() < 1e-6);
    assert_eq!(config.top_p, Some(0.95));
    assert_eq!(config.stop_sequences, vec!["STOP".to_string()]);
}

// ─── Sampler tests ───────────────────────────────────────────────────────────

#[test]
fn test_greedy_sampling() {
    let mut processor = LogitsProcessor::new(42, 0.0, None, None);
    let logits = Tensor::new(&[1.0f32, 2.0, 3.0, 10.0, 0.5], &Device::Cpu).unwrap();
    let token = processor.sample(&logits, &[]).unwrap();
    assert_eq!(token, 3);
}

#[test]
fn test_greedy_sampling_deterministic() {
    let mut p1 = LogitsProcessor::new(0, 0.0, None, None);
    let mut p2 = LogitsProcessor::new(0, 0.0, None, None);
    let logits = Tensor::new(&[1.0f32, 5.0, 2.0, 0.5], &Device::Cpu).unwrap();
    assert_eq!(
        p1.sample(&logits, &[]).unwrap(),
        p2.sample(&logits, &[]).unwrap()
    );
}

#[test]
fn test_temperature_sampling() {
    let mut processor = LogitsProcessor::new(42, 1.0, None, None);
    let logits = Tensor::new(&[1.0f32, 1.0, 1.0, 1.0], &Device::Cpu).unwrap();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..100 {
        let token = processor.sample(&logits, &[]).unwrap();
        seen.insert(token);
    }
    assert!(seen.len() >= 2, "Expected diversity, got {:?}", seen);
}

#[test]
fn test_top_k_limits_candidates() {
    let mut processor = LogitsProcessor::new(42, 1.0, None, Some(2));
    let logits = Tensor::new(&[0.1f32, 10.0, 0.1, 9.0], &Device::Cpu).unwrap();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..100 {
        let token = processor.sample(&logits, &[]).unwrap();
        seen.insert(token);
    }
    for t in &seen {
        assert!(*t == 1 || *t == 3, "Token {} should not be sampled with top_k=2", t);
    }
}

#[test]
fn test_repeat_penalty() {
    let mut processor = LogitsProcessor::new(42, 0.0, None, None)
        .with_repeat_penalty(2.0, 64);
    let logits = Tensor::new(&[1.0f32, 1.0, 5.0, 4.9], &Device::Cpu).unwrap();
    let token = processor.sample(&logits, &[2]).unwrap();
    assert_eq!(token, 3, "Repeat penalty should have demoted token 2");
}

// ─── Chat Template tests ────────────────────────────────────────────────────

#[test]
fn test_chat_template_llama2() {
    let messages = vec![
        ChatMessage { role: "system".to_string(), content: "You are helpful.".to_string() },
        ChatMessage { role: "user".to_string(), content: "Hello".to_string() },
    ];
    let prompt = tokenizer::apply_chat_template(&messages, ChatTemplate::Llama2);
    assert!(prompt.contains("[INST]"));
    assert!(prompt.contains("<<SYS>>"));
    assert!(prompt.contains("You are helpful."));
    assert!(prompt.contains("Hello"));
}

#[test]
fn test_chat_template_llama3() {
    let messages = vec![
        ChatMessage { role: "system".to_string(), content: "Be concise.".to_string() },
        ChatMessage { role: "user".to_string(), content: "Hi".to_string() },
    ];
    let prompt = tokenizer::apply_chat_template(&messages, ChatTemplate::Llama3);
    assert!(prompt.contains("<|begin_of_text|>"));
    assert!(prompt.contains("<|start_header_id|>"));
    assert!(prompt.contains("Be concise."));
    assert!(prompt.contains("Hi"));
}

#[test]
fn test_chat_template_chatml() {
    let messages = vec![
        ChatMessage { role: "user".to_string(), content: "What is 2+2?".to_string() },
    ];
    let prompt = tokenizer::apply_chat_template(&messages, ChatTemplate::ChatML);
    assert!(prompt.contains("<|im_start|>user"));
    assert!(prompt.contains("What is 2+2?"));
    assert!(prompt.contains("<|im_end|>"));
    assert!(prompt.contains("<|im_start|>assistant"));
}

#[test]
fn test_chat_template_mistral() {
    let messages = vec![
        ChatMessage { role: "user".to_string(), content: "Test".to_string() },
    ];
    let prompt = tokenizer::apply_chat_template(&messages, ChatTemplate::Mistral);
    assert!(prompt.contains("[INST]"));
    assert!(prompt.contains("Test"));
    assert!(prompt.contains("[/INST]"));
}

#[test]
fn test_chat_template_raw() {
    let messages = vec![
        ChatMessage { role: "system".to_string(), content: "System".to_string() },
        ChatMessage { role: "user".to_string(), content: "User msg".to_string() },
    ];
    let prompt = tokenizer::apply_chat_template(&messages, ChatTemplate::Raw);
    assert!(prompt.contains("System"));
    assert!(prompt.contains("User: User msg"));
    assert!(prompt.contains("Assistant: "));
}

#[test]
fn test_chat_template_multi_turn() {
    let messages = vec![
        ChatMessage { role: "system".to_string(), content: "You are an AI.".to_string() },
        ChatMessage { role: "user".to_string(), content: "Hello".to_string() },
        ChatMessage { role: "assistant".to_string(), content: "Hi there!".to_string() },
        ChatMessage { role: "user".to_string(), content: "How are you?".to_string() },
    ];
    let prompt = tokenizer::apply_chat_template(&messages, ChatTemplate::Llama3);
    assert!(prompt.contains("You are an AI."));
    assert!(prompt.contains("Hello"));
    assert!(prompt.contains("Hi there!"));
    assert!(prompt.contains("How are you?"));
}

// ─── InferenceEngine error handling tests ────────────────────────────────────

#[test]
fn test_inference_engine_missing_model_fails() {
    let result = koompi::ai::inference::InferenceEngine::new(
        "nonexistent-model-abc123", 4096, 32, None,
    );
    assert!(result.is_err(), "Should fail when model does not exist");
}

#[test]
fn test_inference_engine_empty_model_id_fails() {
    let result = koompi::ai::inference::InferenceEngine::new("", 4096, 32, None);
    assert!(result.is_err(), "Empty model ID should fail");
}

// ─── Assistant tests ─────────────────────────────────────────────────────────

#[tokio::test]
async fn test_ask_empty_question_fails() {
    let result = koompi::ai::assistant::ask("", None, 256, false).await;
    assert!(result.is_err());
    let msg = result.unwrap_err().to_string();
    assert!(msg.contains("Please provide a question"));
}

#[tokio::test]
async fn test_ask_whitespace_question_fails() {
    let result = koompi::ai::assistant::ask("   ", None, 256, false).await;
    assert!(result.is_err());
}
