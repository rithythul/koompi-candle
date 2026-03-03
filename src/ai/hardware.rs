//! Hardware profiling for model recommendations.
//!
//! Detects system RAM, GPU capabilities, and CPU features to recommend
//! models that will run well on the current machine.

use serde::{Deserialize, Serialize};
use tracing::debug;

// ─── Hardware Profile ────────────────────────────────────────────────────────

/// Snapshot of the machine's hardware relevant to AI inference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    /// Total system RAM in bytes.
    pub ram_total: u64,
    /// Available (free + reclaimable) RAM in bytes.
    pub ram_available: u64,
    /// Number of logical CPU cores.
    pub cpu_cores: usize,
    /// CPU model name (e.g., "AMD Ryzen 9 7950X").
    pub cpu_name: String,
    /// Whether an NVIDIA GPU was detected.
    pub has_nvidia: bool,
    /// Whether an AMD GPU was detected.
    pub has_amd_gpu: bool,
    /// GPU name (from `lspci` or `nvidia-smi`).
    pub gpu_name: Option<String>,
    /// GPU VRAM in bytes (NVIDIA only, via `nvidia-smi`).
    pub vram_bytes: Option<u64>,
    /// Whether the binary was compiled with CUDA.
    pub cuda_compiled: bool,
    /// Whether the binary was compiled with Metal.
    pub metal_compiled: bool,
}

impl HardwareProfile {
    /// Total RAM in GiB (floating point for display).
    pub fn ram_total_gib(&self) -> f64 {
        self.ram_total as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    /// Available RAM in GiB.
    pub fn ram_available_gib(&self) -> f64 {
        self.ram_available as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    /// VRAM in GiB (if known).
    pub fn vram_gib(&self) -> Option<f64> {
        self.vram_bytes.map(|v| v as f64 / (1024.0 * 1024.0 * 1024.0))
    }

    /// The maximum model size in GiB that can reasonably fit in RAM.
    /// Rule of thumb: allow the model to use ~80% of available RAM.
    pub fn max_model_gib(&self) -> f64 {
        self.ram_available_gib() * 0.80
    }

    /// Hardware tier for model recommendations.
    pub fn tier(&self) -> HardwareTier {
        let avail = self.ram_available_gib();
        if avail >= 48.0 {
            HardwareTier::Server
        } else if avail >= 24.0 {
            HardwareTier::High
        } else if avail >= 12.0 {
            HardwareTier::Mid
        } else if avail >= 5.0 {
            HardwareTier::Low
        } else {
            HardwareTier::Minimal
        }
    }
}

/// Rough hardware tier for model selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HardwareTier {
    /// < 5 GB available — 1-3B models only
    Minimal,
    /// 5-12 GB available — 3-7B models
    Low,
    /// 12-24 GB available — 7-14B models
    Mid,
    /// 24-48 GB available — 14-34B models
    High,
    /// 48+ GB available — 70B+ models
    Server,
}

impl std::fmt::Display for HardwareTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Minimal => write!(f, "Minimal (< 5 GB)"),
            Self::Low => write!(f, "Low (5-12 GB)"),
            Self::Mid => write!(f, "Mid (12-24 GB)"),
            Self::High => write!(f, "High (24-48 GB)"),
            Self::Server => write!(f, "Server (48+ GB)"),
        }
    }
}

// ─── Detection ───────────────────────────────────────────────────────────────

/// Detect the current machine's hardware profile.
pub fn detect() -> HardwareProfile {
    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    let ram_total = sys.total_memory();
    let ram_available = ram_total.saturating_sub(sys.used_memory());
    let cpu_cores = sys.cpus().len();
    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    // GPU detection via lspci
    let (has_nvidia, has_amd_gpu, gpu_name_lspci) = detect_gpu_lspci();

    // NVIDIA VRAM via nvidia-smi
    let (nvidia_name, vram_bytes) = if has_nvidia {
        (read_nvidia_gpu_name(), read_nvidia_vram())
    } else {
        (None, None)
    };

    let gpu_name = nvidia_name.or(gpu_name_lspci);

    let profile = HardwareProfile {
        ram_total,
        ram_available,
        cpu_cores,
        cpu_name,
        has_nvidia,
        has_amd_gpu,
        gpu_name,
        vram_bytes,
        cuda_compiled: cfg!(feature = "cuda"),
        metal_compiled: cfg!(feature = "metal"),
    };

    debug!("Hardware profile: {:?}", profile);
    profile
}

/// Detect GPUs via `lspci`.
fn detect_gpu_lspci() -> (bool, bool, Option<String>) {
    let output = match std::process::Command::new("lspci").output() {
        Ok(o) if o.status.success() => o,
        _ => return (false, false, None),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut has_nvidia = false;
    let mut has_amd = false;
    let mut gpu_name = None;

    for line in stdout.lines() {
        let dominated = line.contains("VGA")
            || line.contains("3D controller")
            || line.contains("Display controller");
        if !dominated {
            continue;
        }

        if line.contains("NVIDIA") {
            has_nvidia = true;
            if gpu_name.is_none() {
                gpu_name = extract_device_name(line);
            }
        } else if line.contains("AMD") || line.contains("ATI") {
            has_amd = true;
            if gpu_name.is_none() {
                gpu_name = extract_device_name(line);
            }
        }
    }

    (has_nvidia, has_amd, gpu_name)
}

fn extract_device_name(lspci_line: &str) -> Option<String> {
    lspci_line.find(": ").map(|idx| lspci_line[idx + 2..].trim().to_string())
}

fn read_nvidia_gpu_name() -> Option<String> {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
        .ok()?;
    if out.status.success() {
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

fn read_nvidia_vram() -> Option<u64> {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        // nvidia-smi reports in MiB
        return s.parse::<u64>().ok().map(|mib| mib * 1024 * 1024);
    }
    None
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_does_not_panic() {
        let hw = detect();
        assert!(hw.ram_total > 0);
        assert!(hw.cpu_cores > 0);
        assert!(!hw.cpu_name.is_empty());
    }

    #[test]
    fn test_tier_classification() {
        let make = |avail_gb: f64| {
            let bytes = (avail_gb * 1024.0 * 1024.0 * 1024.0) as u64;
            HardwareProfile {
                ram_total: bytes * 2,
                ram_available: bytes,
                cpu_cores: 8,
                cpu_name: "Test".into(),
                has_nvidia: false,
                has_amd_gpu: false,
                gpu_name: None,
                vram_bytes: None,
                cuda_compiled: false,
                metal_compiled: false,
            }
        };

        assert_eq!(make(3.0).tier(), HardwareTier::Minimal);
        assert_eq!(make(8.0).tier(), HardwareTier::Low);
        assert_eq!(make(16.0).tier(), HardwareTier::Mid);
        assert_eq!(make(32.0).tier(), HardwareTier::High);
        assert_eq!(make(64.0).tier(), HardwareTier::Server);
    }
}
