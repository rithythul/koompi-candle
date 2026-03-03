//! GPU acceleration detection, validation, and diagnostics.
//!
//! Provides compile-time and runtime checks for CUDA and Metal support,
//! surfaces useful diagnostics via `koompi info --ai`, and exposes a
//! helper that the inference engine calls on startup.

use anyhow::Result;
use candle_core::{DType, Device, Tensor};
use colored::Colorize;
use tracing::{debug, info, warn};

use crate::utils::output;

// ─── Compile-time feature detection ─────────────────────────────────────────

/// Whether the binary was compiled with CUDA support.
pub const HAS_CUDA: bool = cfg!(feature = "cuda");

/// Whether the binary was compiled with Metal support.
pub const HAS_METAL: bool = cfg!(feature = "metal");

// ─── GPU Info ────────────────────────────────────────────────────────────────

/// Summary of a detected GPU device.
#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub backend: GpuBackend,
    pub name: String,
    pub memory_bytes: Option<u64>,
    pub compute_capability: Option<String>,
}

/// Which GPU backend is in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuBackend {
    Cuda,
    Metal,
    None,
}

impl std::fmt::Display for GpuBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cuda => write!(f, "CUDA"),
            Self::Metal => write!(f, "Metal"),
            Self::None => write!(f, "CPU-only"),
        }
    }
}

// ─── Runtime probing ────────────────────────────────────────────────────────

/// Probe the system for a usable GPU and return its info.
///
/// This performs a lightweight tensor operation to verify the backend
/// actually works, not just that the feature flag was set.
pub fn probe_gpu() -> GpuInfo {
    // Try CUDA
    #[cfg(feature = "cuda")]
    {
        match try_cuda() {
            Ok(info) => return info,
            Err(e) => {
                warn!("CUDA feature enabled but probe failed: {}", e);
            }
        }
    }

    // Try Metal
    #[cfg(feature = "metal")]
    {
        match try_metal() {
            Ok(info) => return info,
            Err(e) => {
                warn!("Metal feature enabled but probe failed: {}", e);
            }
        }
    }

    GpuInfo {
        backend: GpuBackend::None,
        name: "CPU".to_string(),
        memory_bytes: None,
        compute_capability: None,
    }
}

#[cfg(feature = "cuda")]
fn try_cuda() -> Result<GpuInfo> {
    let device = Device::new_cuda(0)?;

    // Run a small matmul to verify the device works
    let a = Tensor::randn(0f32, 1.0, (16, 16), &device)?;
    let b = Tensor::randn(0f32, 1.0, (16, 16), &device)?;
    let _c = a.matmul(&b)?;

    info!("CUDA device 0 validated with 16×16 matmul");

    // Try to read GPU name from nvidia-smi
    let name = read_nvidia_gpu_name().unwrap_or_else(|| "CUDA GPU".to_string());
    let mem = read_nvidia_gpu_memory();

    Ok(GpuInfo {
        backend: GpuBackend::Cuda,
        name,
        memory_bytes: mem,
        compute_capability: None,
    })
}

#[cfg(feature = "metal")]
fn try_metal() -> Result<GpuInfo> {
    let device = Device::new_metal(0)?;

    let a = Tensor::randn(0f32, 1.0, (16, 16), &device)?;
    let b = Tensor::randn(0f32, 1.0, (16, 16), &device)?;
    let _c = a.matmul(&b)?;

    info!("Metal device 0 validated with 16×16 matmul");

    Ok(GpuInfo {
        backend: GpuBackend::Metal,
        name: "Apple Metal GPU".to_string(),
        memory_bytes: None, // Metal doesn't easily expose VRAM
        compute_capability: None,
    })
}

/// Select the best available device and dtype.
///
/// Called by [`InferenceEngine::new`]. Returns `(Device, DType)`.
pub fn select_device() -> Result<(Device, DType)> {
    let gpu = probe_gpu();
    match gpu.backend {
        GpuBackend::Cuda => {
            let device = Device::new_cuda(0)?;
            info!("Using CUDA: {}", gpu.name);
            Ok((device, DType::BF16))
        }
        GpuBackend::Metal => {
            let device = Device::new_metal(0)?;
            info!("Using Metal: {}", gpu.name);
            Ok((device, DType::F16))
        }
        GpuBackend::None => {
            info!("No GPU detected — using CPU (F32)");
            Ok((Device::Cpu, DType::F32))
        }
    }
}

/// Run a comprehensive GPU validation and print results.
///
/// Used by `koompi info --ai`.
pub fn validate_and_print() {
    output::header("GPU Acceleration");

    // Compile-time flags
    output::kv("Compiled with CUDA", if HAS_CUDA { "yes" } else { "no" });
    output::kv("Compiled with Metal", if HAS_METAL { "yes" } else { "no" });

    let gpu = probe_gpu();
    match gpu.backend {
        GpuBackend::Cuda => {
            println!("  {} CUDA runtime validated", "✓".green().bold());
            output::kv("GPU Name", &gpu.name);
            if let Some(mem) = gpu.memory_bytes {
                output::kv("VRAM", &output::format_bytes(mem));
            }
        }
        GpuBackend::Metal => {
            println!("  {} Metal runtime validated", "✓".green().bold());
            output::kv("GPU", &gpu.name);
        }
        GpuBackend::None => {
            println!(
                "  {} No GPU acceleration available",
                "ℹ".blue().bold()
            );
            if !HAS_CUDA && !HAS_METAL {
                println!(
                    "    Compile with {} or {} for GPU support",
                    "--features cuda".cyan(),
                    "--features metal".cyan()
                );
            }
        }
    }

    // SIMD features (useful for CPU inference)
    output::header("CPU SIMD Features");
    #[cfg(target_arch = "x86_64")]
    {
        let features = [
            ("AVX2", is_x86_feature_detected!("avx2")),
            ("AVX-512F", is_x86_feature_detected!("avx512f")),
            ("FMA", is_x86_feature_detected!("fma")),
            ("SSE4.1", is_x86_feature_detected!("sse4.1")),
            ("F16C", is_x86_feature_detected!("f16c")),
        ];
        for (name, detected) in &features {
            output::kv_colored(name, if *detected { "yes" } else { "no" }, *detected);
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        output::kv_colored("NEON", "yes (aarch64)", true);
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        output::kv("SIMD", "unknown architecture");
    }
}

// ─── Helper utilities ───────────────────────────────────────────────────────

/// Try to read the NVIDIA GPU name from `nvidia-smi`.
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

/// Try to read NVIDIA GPU memory (in bytes) from `nvidia-smi`.
fn read_nvidia_gpu_memory() -> Option<u64> {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        // nvidia-smi reports in MiB
        s.parse::<u64>().ok().map(|mib| mib * 1024 * 1024)
    } else {
        None
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_probe_returns_something() {
        let info = probe_gpu();
        // On CI/test machines this will likely be None, but it should not panic
        assert!(!info.name.is_empty());
    }

    #[test]
    fn test_select_device_does_not_panic() {
        let (device, dtype) = select_device().expect("select_device failed");
        // On CPU machines:
        if !HAS_CUDA && !HAS_METAL {
            assert!(matches!(device, Device::Cpu));
            assert_eq!(dtype, DType::F32);
        }
    }

    #[test]
    fn test_gpu_backend_display() {
        assert_eq!(format!("{}", GpuBackend::Cuda), "CUDA");
        assert_eq!(format!("{}", GpuBackend::Metal), "Metal");
        assert_eq!(format!("{}", GpuBackend::None), "CPU-only");
    }
}
