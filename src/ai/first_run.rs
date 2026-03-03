//! First-run experience — detect no models, guide users to download one.
//!
//! When users launch `koompi` for the first time with no models on disk,
//! the first-run wizard runs automatically:
//!   1. Detect hardware tier
//!   2. Show recommended models
//!   3. Let the user pick one to download
//!   4. Download and report success

use anyhow::Result;
use colored::Colorize;
use dialoguer::{Confirm, Select};

use crate::ai::model_manager::ModelManager;
use crate::utils::output;

/// Run the first-run wizard if no models are downloaded.
///
/// Returns `true` if a model was downloaded (or already present),
/// `false` if the user skipped.
pub async fn first_run_if_needed(mgr: &ModelManager) -> Result<bool> {
    if mgr.has_models()? {
        return Ok(true);
    }

    output::banner();
    output::header("Welcome to KOOMPI");

    let hw = mgr.hardware();
    println!("  Hardware detected:");
    output::kv("CPU", &hw.cpu_name);
    output::kv("Cores", &hw.cpu_cores.to_string());
    output::kv("RAM", &format!("{:.1} GiB", hw.ram_total_gib()));
    if let Some(ref gpu) = hw.gpu_name {
        output::kv("GPU", gpu);
    }
    output::kv("Tier", &format!("{}", hw.tier()));
    println!();

    let recs = mgr.recommend();
    if recs.is_empty() {
        output::warning("No models found for the current hardware tier.");
        output::info("Download a model manually: koompi models download <model>");
        return Ok(false);
    }

    println!(
        "  {} recommended models for this machine:\n",
        recs.len().to_string().cyan()
    );

    let items: Vec<String> = recs
        .iter()
        .map(|e| {
            format!(
                "{:<30} {:>6}  {}",
                e.name.green(),
                e.size_display().dimmed(),
                e.description.dimmed()
            )
        })
        .collect();

    for (i, item) in items.iter().enumerate() {
        println!("  {}. {}", i + 1, item);
    }
    println!();

    let proceed = Confirm::new()
        .with_prompt("Download a model now?")
        .default(true)
        .interact()?;

    if !proceed {
        output::info("Skipped. Download one later: koompi models download <model>");
        return Ok(false);
    }

    let labels: Vec<&str> = recs.iter().map(|e| e.name.as_str()).collect();
    let selection = Select::new()
        .with_prompt("Which model?")
        .items(&labels)
        .default(0)
        .interact()?;

    let entry = &recs[selection];
    output::separator();
    mgr.download(&entry.name).await?;
    output::separator();
    output::success("Setup complete. Run `koompi` to start.");

    Ok(true)
}
