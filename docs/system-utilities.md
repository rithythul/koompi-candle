# System Utilities Guide

koompi includes built-in system diagnostics for Arch Linux.

## Commands

All system commands are under `koompi sys`:

### System Info

```bash
koompi sys info
```

Displays:
- **OS**: Arch Linux, kernel version
- **CPU**: Brand, cores, frequency
- **Memory**: Total, used, available
- **Disk**: Partition layout and usage
- **Network**: Hostname, interfaces

### Health Check

```bash
koompi sys health
```

Checks:
- **Disk space**: Warns if any partition is >90% full
- **Memory**: Warns if available RAM is low
- **Failed services**: Lists failed systemd units
- **pacman DB**: Checks database lock files and integrity
- **Orphan packages**: Counts unneeded dependencies

### Disk Analysis

```bash
koompi sys disk
```

Shows disk usage by partition with visual bars and highlights partitions that need attention.

### Memory Analysis

```bash
koompi sys memory
```

Detailed memory breakdown including swap usage and top memory-consuming processes.

### Optimization Tips

```bash
koompi sys optimize
```

Provides actionable suggestions:
- Clean package cache if large
- Remove orphan packages
- Optimize pacman mirrors
- Enable periodic TRIM for SSDs
- Adjust swappiness
- Review failed services

## AI System Info

```bash
koompi info --ai
```

Specific to AI inference capabilities:
- **CPU features**: AVX2, AVX-512, FMA, NEON support
- **GPU detection**: NVIDIA, AMD, Intel via lspci
- **CUDA/Metal**: Whether compiled with GPU support
- **Memory assessment**: What model sizes your system can run
- **Downloaded models**: Count and storage location
