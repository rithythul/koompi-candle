//! # koompi - Unified Tool for Arch Linux
//!
//! A single, powerful command-line tool that combines:
//! - **AI Inference** — Local LLM server with real autoregressive generation
//!   (Llama, Mistral, Phi-3 via GGUF and SafeTensors)
//! - **Built-in AI Assistant** — Ask Arch Linux questions in natural language
//! - **Package Management** — Enhanced wrapper around pacman and AUR helpers
//! - **System Utilities** — Info, health checks, disk/memory analysis
//!
//! ## Quick Start
//!
//! ```bash
//! # Start an AI inference server (OpenAI-compatible API)
//! koompi server ./model.gguf
//!
//! # Ask the built-in assistant about Arch Linux
//! koompi ask "how to fix broken pacman keyring"
//!
//! # Install a package
//! koompi install firefox
//!
//! # Check system health
//! koompi sys health
//! ```

pub mod agent;
pub mod ai;
pub mod backup;
pub mod cli;
pub mod config;
pub mod dev;
pub mod monitor;
pub mod net;
pub mod pkg;
pub mod sys;
pub mod utils;
