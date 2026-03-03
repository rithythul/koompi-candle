//! Arch Linux general knowledge skill.
//!
//! Provides structured knowledge about Arch Linux: directory layout,
//! configuration patterns, common troubleshooting, best practices.
//! This is injected into ANY model's prompt so it can answer Arch
//! questions correctly regardless of its training data.

use crate::agent::action::Action;
use crate::agent::skills::{keyword_score, CommandTemplate, Skill, ValidationResult};

pub struct ArchLinuxSkill;

impl Skill for ArchLinuxSkill {
    fn id(&self) -> &'static str {
        "archlinux"
    }

    fn name(&self) -> &'static str {
        "Arch Linux"
    }

    fn description(&self) -> &'static str {
        "General Arch Linux knowledge: directory layout, configuration, troubleshooting"
    }

    fn relevance(&self, input: &str) -> f32 {
        keyword_score(input, &[
            // Direct mentions
            ("arch", 0.5),
            ("archlinux", 0.8),
            ("pacman", 0.6),
            ("aur", 0.6),
            ("makepkg", 0.5),
            ("PKGBUILD", 0.5),
            ("paru", 0.5),
            ("yay", 0.5),
            // Config/system tasks that are Arch-specific
            ("mkinitcpio", 0.8),
            ("grub", 0.4),
            ("bootloader", 0.4),
            ("keyring", 0.7),
            ("mirrorlist", 0.7),
            ("reflector", 0.6),
            ("pacman.conf", 0.8),
            ("fstab", 0.4),
            ("locale", 0.3),
            ("timezone", 0.3),
            // General Linux that benefits from Arch context
            ("install", 0.2),
            ("update", 0.2),
            ("upgrade", 0.2),
            ("package", 0.2),
            ("driver", 0.2),
            ("kernel", 0.2),
            ("nvidia", 0.3),
            ("wifi", 0.2),
            ("sound", 0.2),
            ("bluetooth", 0.2),
        ])
    }

    fn knowledge_context(&self) -> &str {
        r#"Arch Linux is a rolling-release distribution using pacman as its package manager.

Key facts:
- Package manager: pacman. Config: /etc/pacman.conf
- AUR (Arch User Repository): community packages. Helpers: paru, yay
- Init system: systemd
- Default shell: bash (zsh common)
- Boot: systemd-boot or GRUB
- Network: NetworkManager or systemd-networkd
- Display: Xorg or Wayland (sway, hyprland, KDE Plasma)

Directory layout:
- /etc/pacman.conf — pacman configuration
- /etc/pacman.d/mirrorlist — mirror servers (use reflector to sort)
- /etc/mkinitcpio.conf — initramfs configuration
- /etc/fstab — filesystem mount table
- /etc/locale.gen & /etc/locale.conf — locale settings
- /etc/hostname — system hostname
- /etc/systemd/ — systemd unit overrides
- /var/cache/pacman/pkg/ — package cache (can grow large)
- /var/log/pacman.log — pacman transaction log

Common troubleshooting:
- "unable to lock database": Another pacman instance running. Fix: sudo rm /var/lib/pacman/db.lck (only if no pacman is running)
- "invalid or corrupted package": Fix: sudo pacman -Sy archlinux-keyring && sudo pacman -Syu
- "failed to commit transaction (conflicting files)": Fix: pacman -S --overwrite '*' <package>  or investigate manually
- "error: target not found": Check spelling, or package might be in AUR
- Broken keyring: sudo pacman-key --init && sudo pacman-key --populate archlinux
- Partial upgrade danger: NEVER run pacman -Sy <pkg> without -u. Always pacman -Syu first.

Best practices:
- Always do full system update: sudo pacman -Syu (never partial)
- Check Arch news before major updates: archlinux.org/news
- Use pacman -Qs to search installed packages
- Use pacman -Qo /path/to/file to find which package owns a file
- Use pacman -Si pkg to see package info before installing
- Clean cache periodically: sudo pacman -Sc or paccache -r
- Check orphans: pacman -Qdt

NVIDIA on Arch:
- For current kernel: sudo pacman -S nvidia nvidia-utils
- For LTS kernel: sudo pacman -S nvidia-lts
- For open-source: sudo pacman -S nvidia-open
- After install: reboot required
- Config: /etc/X11/xorg.conf.d/ or nvidia-settings

Audio:
- PipeWire (modern, recommended): sudo pacman -S pipewire pipewire-pulse wireplumber
- PulseAudio (legacy): sudo pacman -S pulseaudio pulseaudio-bluetooth
- ALSA is the kernel-level layer, always present

WiFi:
- NetworkManager (most common): nmcli, nmtui
- iwd (lightweight): iwctl
- wpa_supplicant (manual): wpa_cli
"#
    }

    fn command_templates(&self) -> &[CommandTemplate] {
        &ARCH_TEMPLATES
    }

    fn validate(&self, action: &Action) -> ValidationResult {
        match action {
            // Only warn if installing many packages at once (likely a big change)
            Action::PkgInstall { packages, .. } if packages.len() >= 5 => ValidationResult::Warn(
                "Installing many packages at once. Consider running pacman -Syu first to avoid partial upgrades.".into()
            ),
            _ => ValidationResult::Ok,
        }
    }

    fn post_action_hint(&self, action: &Action, output: &str) -> Option<String> {
        // After NVIDIA install, remind about reboot
        if let Action::PkgInstall { packages, .. } = action {
            if packages.iter().any(|p| p.contains("nvidia")) {
                return Some("Reboot required after NVIDIA driver installation.".into());
            }
        }

        // If output mentions key trust issues
        if output.contains("invalid or corrupted package") || output.contains("key") {
            return Some(
                "Try: sudo pacman-key --init && sudo pacman-key --populate archlinux".into(),
            );
        }

        None
    }
}

static ARCH_TEMPLATES: [CommandTemplate; 12] = [
    CommandTemplate {
        task: "Full system update",
        command: "sudo pacman -Syu",
        when: "User wants to update/upgrade the system",
        notes: "Always use -Syu, never -Sy alone",
    },
    CommandTemplate {
        task: "Install package",
        command: "sudo pacman -S {package}",
        when: "User wants to install a package from official repos",
        notes: "Do Syu first if system hasn't been updated recently",
    },
    CommandTemplate {
        task: "Install from AUR",
        command: "paru -S {package}",
        when: "Package is not in official repos, or user mentions AUR",
        notes: "Falls back to yay if paru not available",
    },
    CommandTemplate {
        task: "Remove package",
        command: "sudo pacman -Rns {package}",
        when: "User wants to remove a package and its dependencies",
        notes: "-Rns removes package + unneeded deps + config files",
    },
    CommandTemplate {
        task: "Search packages",
        command: "pacman -Ss {query}",
        when: "User wants to find a package",
        notes: "Use -Qs to search only installed packages",
    },
    CommandTemplate {
        task: "Package info",
        command: "pacman -Si {package}",
        when: "User wants details about a package",
        notes: "Use -Qi for installed package info",
    },
    CommandTemplate {
        task: "Find file owner",
        command: "pacman -Qo {path}",
        when: "User wants to know which package owns a file",
        notes: "",
    },
    CommandTemplate {
        task: "Clean package cache",
        command: "sudo pacman -Sc",
        when: "User wants to free disk space from old packages",
        notes: "Use paccache -r for finer control (keeps last 3 versions)",
    },
    CommandTemplate {
        task: "List orphan packages",
        command: "pacman -Qdt",
        when: "User wants to find unused dependency packages",
        notes: "Remove with: pacman -Rns $(pacman -Qdtq)",
    },
    CommandTemplate {
        task: "Fix broken keyring",
        command: "sudo pacman-key --init && sudo pacman-key --populate archlinux",
        when: "PGP signature errors during install/update",
        notes: "Followed by: sudo pacman -Sy archlinux-keyring",
    },
    CommandTemplate {
        task: "Refresh mirrors",
        command: "sudo reflector --latest 20 --sort rate --save /etc/pacman.d/mirrorlist",
        when: "Slow downloads or mirror issues",
        notes: "Install reflector first: sudo pacman -S reflector",
    },
    CommandTemplate {
        task: "Check pacman log",
        command: "grep -i '{query}' /var/log/pacman.log | tail -20",
        when: "User wants to check past package operations",
        notes: "",
    },
];
