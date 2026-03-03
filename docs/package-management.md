# Package Management Guide

koompi provides an intuitive wrapper around pacman and AUR helpers, with safety checks, colored output, and progress bars.

## Commands

### Install

```bash
koompi install <packages...> [--aur] [--verbose]
```

Install one or more packages from the official repositories:

```bash
koompi install firefox
koompi install firefox vlc htop
koompi install google-chrome --aur    # Install from AUR
koompi install -v firefox             # Verbose output
```

Alias: `koompi i firefox`

### Remove

```bash
koompi remove <packages...> [--with-deps] [--purge]
```

Remove packages safely:

```bash
koompi remove firefox
koompi remove firefox --with-deps     # Remove with orphaned deps (pacman -Rns)
koompi remove firefox --purge         # Also remove config files
```

**Safety checks:** koompi prevents accidental removal of critical system packages (base, linux, glibc, systemd, pacman, etc.). If you try to remove a critical package, you'll get a clear warning.

Alias: `koompi r firefox`

### Update

```bash
koompi update [packages...] [--aur] [--dry-run]
```

```bash
koompi update                 # Full system update (pacman -Syu)
koompi update firefox         # Update specific package
koompi update --aur           # Include AUR packages
koompi update --dry-run       # Preview what would be updated
```

Alias: `koompi u`

### Search

```bash
koompi search <query> [--aur] [--all] [--models] [--verbose]
```

```bash
koompi search firefox         # Search official repos
koompi search brave --aur     # Search AUR only
koompi search chrome --all    # Search everywhere
koompi search llama --models  # Search AI models on HuggingFace
```

Alias: `koompi s firefox`

### Info

```bash
koompi info [name] [--installed] [--deps] [--ai]
```

```bash
koompi info firefox           # Package info from repos
koompi info firefox --installed   # Installed version info
koompi info firefox --deps    # Show dependency tree
koompi info                   # System info (no package name)
koompi info --ai              # AI capability info
```

### List

```bash
koompi list [--models] [--verbose] [--explicit] [--size] [--export FILE]
```

```bash
koompi list                   # List installed packages
koompi list --explicit        # Only explicitly installed
koompi list --size            # Sort by installed size
koompi list --models          # List downloaded AI models
koompi list --export pkgs.txt # Export package list
```

Alias: `koompi ls`

### Clean

```bash
koompi clean [--aggressive] [--dry-run]
```

```bash
koompi clean                  # Clean old cached packages
koompi clean --aggressive     # Keep only current versions
koompi clean --dry-run        # Preview what would be cleaned
```

### Orphan

```bash
koompi orphan [--remove] [--confirm]
```

```bash
koompi orphan                 # List orphan packages
koompi orphan --remove        # Remove all orphans
koompi orphan --remove --confirm  # Confirm before removing each
```

## AUR Support

koompi auto-detects your AUR helper:

1. **paru** (preferred)
2. **yay** (fallback)

If neither is installed, AUR operations will suggest installing one.

## Safety Features

- **Critical package protection**: Cannot remove base system packages
- **Dependency awareness**: `--with-deps` flag for clean removal
- **Dry run mode**: Preview changes before applying
- **Colored output**: Clear visual feedback with progress bars
