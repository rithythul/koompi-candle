//! Pacman skill — deep knowledge of pacman flags, queries, and patterns.
//!
//! Separate from the general Arch skill because pacman knowledge is dense
//! enough to warrant its own context block. This skill activates when
//! users ask about installing, removing, querying, or troubleshooting packages.

use crate::agent::action::Action;
use crate::agent::skills::{keyword_score, CommandTemplate, Skill, ValidationResult};

pub struct PacmanSkill;

impl Skill for PacmanSkill {
    fn id(&self) -> &'static str {
        "pacman"
    }

    fn name(&self) -> &'static str {
        "Pacman Package Manager"
    }

    fn description(&self) -> &'static str {
        "Deep knowledge of pacman operations, flags, queries, and AUR helpers"
    }

    fn relevance(&self, input: &str) -> f32 {
        keyword_score(input, &[
            ("pacman", 0.9),
            ("install", 0.5),
            ("remove", 0.5),
            ("uninstall", 0.5),
            ("update", 0.4),
            ("upgrade", 0.4),
            ("package", 0.4),
            ("aur", 0.7),
            ("paru", 0.7),
            ("yay", 0.7),
            ("makepkg", 0.8),
            ("PKGBUILD", 0.8),
            ("dependency", 0.4),
            ("dependencies", 0.4),
            ("cache", 0.2),
            ("orphan", 0.6),
            ("downgrade", 0.7),
            ("repo", 0.2),
            ("mirror", 0.4),
        ])
    }

    fn knowledge_context(&self) -> &str {
        r#"pacman is Arch Linux's package manager. It handles binary packages from official repositories.

OPERATION FLAGS:
  -S (sync/install):
    pacman -S pkg          Install a package
    pacman -Syu            Full system update (sync + upgrade)
    pacman -Syyu           Force refresh + update
    pacman -Ss query       Search remote repos
    pacman -Si pkg         Remote package info
    pacman -Sc             Clean old cached packages
    pacman -Scc            Clean ALL cached packages
    pacman -Sg group       List packages in a group
    pacman -Sw pkg         Download without installing

  -R (remove):
    pacman -R pkg          Remove package only
    pacman -Rs pkg         Remove + unneeded dependencies
    pacman -Rns pkg        Remove + deps + config files (recommended)
    pacman -Rdd pkg        Force remove (skip dependency checks) — DANGEROUS

  -Q (query installed):
    pacman -Q              List all installed
    pacman -Qe             List explicitly installed
    pacman -Qm             List foreign (AUR) packages
    pacman -Qn             List repo packages
    pacman -Qs query       Search installed
    pacman -Qi pkg         Installed package info
    pacman -Ql pkg         List files in package
    pacman -Qo /path       Which package owns file
    pacman -Qdt            List orphan packages
    pacman -Qk pkg         Verify package files

  -U (local):
    pacman -U /path.pkg.tar.zst   Install local package
    pacman -U url                  Install from URL

  -F (files database):
    pacman -F filename     Search which package provides a file
    pacman -Fy             Refresh files database

CRITICAL RULES:
1. NEVER do partial upgrades: pacman -Sy pkg (without -u) is DANGEROUS
   because it syncs the database but doesn't upgrade existing packages,
   which can break shared library dependencies.
2. ALWAYS: pacman -Syu before installing new packages from repos.
3. To downgrade: find the package in /var/cache/pacman/pkg/ and use pacman -U
4. For held-back packages: use IgnorePkg in /etc/pacman.conf

AUR HELPERS (for community packages):
  paru -S pkg             Install from AUR (preferred helper)
  yay -S pkg              Alternative helper
  paru -Sua               Update AUR packages only
  paru -Gc pkg            Show AUR comments

CONFIGURATION (/etc/pacman.conf):
  [options]
  Color                   Enable colored output
  ParallelDownloads = 5   Download multiple packages at once
  ILoveCandy              Fun progress bar
  IgnorePkg = pkg1 pkg2   Skip specific packages during update

TROUBLESHOOTING:
  "unable to lock database" → rm /var/lib/pacman/db.lck (only if no pacman running)
  "invalid or corrupted package (PGP signature)" →
    sudo pacman-key --init && sudo pacman-key --populate archlinux && sudo pacman -Sy archlinux-keyring
  "file exists in filesystem" →
    Check which package owns it: pacman -Qo /path
    Then either remove the conflicting package or use --overwrite
  "target not found" → Package may be in AUR, or check spelling
  "could not resolve host" → Network issue, check DNS/connection
"#
    }

    fn command_templates(&self) -> &[CommandTemplate] {
        &PACMAN_TEMPLATES
    }

    fn validate(&self, action: &Action) -> ValidationResult {
        match action {
            // Catch dangerous shell commands containing pacman
            Action::Shell { cmd } => {
                let lower = cmd.to_lowercase();
                // Partial upgrade detection
                if lower.contains("pacman -sy ") && !lower.contains("-syu") {
                    return ValidationResult::Reject(
                        "DANGER: Partial upgrade detected (pacman -Sy without -u). \
                         This can break your system. Use 'pacman -Syu' instead."
                            .into(),
                    );
                }
                // Dangerous force-remove
                if lower.contains("pacman -rdd") {
                    return ValidationResult::Warn(
                        "pacman -Rdd skips dependency checks. \
                         This can break other packages that depend on it."
                            .into(),
                    );
                }
                ValidationResult::Ok
            }
            _ => ValidationResult::Ok,
        }
    }

    fn post_action_hint(&self, action: &Action, output: &str) -> Option<String> {
        // After failed installs, suggest solutions
        if output.contains("target not found") {
            return Some(
                "Package not in official repos. Try AUR: paru -S <package>".into(),
            );
        }
        if output.contains("could not resolve host") {
            return Some("Network issue. Check connection: ping archlinux.org".into());
        }
        if output.contains("unable to lock database") {
            return Some(
                "Another pacman is running, or stale lock. If nothing is running: sudo rm /var/lib/pacman/db.lck".into()
            );
        }
        // After system update, mention reboot if kernel was updated
        if let Action::PkgUpdate { .. } = action {
            if output.contains("linux ") || output.contains("linux-lts") {
                return Some("Kernel was updated. A reboot is recommended.".into());
            }
        }
        None
    }
}

static PACMAN_TEMPLATES: [CommandTemplate; 8] = [
    CommandTemplate {
        task: "Install from official repos",
        command: "sudo pacman -S {package}",
        when: "Package is in official repos",
        notes: "Run pacman -Syu first if not recently updated",
    },
    CommandTemplate {
        task: "Install from AUR",
        command: "paru -S {package}",
        when: "Package is in AUR (not found in official repos)",
        notes: "Review PKGBUILD before installing AUR packages",
    },
    CommandTemplate {
        task: "Remove cleanly",
        command: "sudo pacman -Rns {package}",
        when: "Remove package, its deps, and config files",
        notes: "This is the recommended removal method",
    },
    CommandTemplate {
        task: "Full system update",
        command: "sudo pacman -Syu",
        when: "Update everything",
        notes: "ALWAYS use -Syu, never -Sy alone",
    },
    CommandTemplate {
        task: "Search for package",
        command: "pacman -Ss {query}",
        when: "Find a package by name/description",
        notes: "Add -Q for installed only: pacman -Qs",
    },
    CommandTemplate {
        task: "List orphans",
        command: "pacman -Qdt",
        when: "Find unneeded dependency packages",
        notes: "Remove all: sudo pacman -Rns $(pacman -Qdtq)",
    },
    CommandTemplate {
        task: "Downgrade package",
        command: "sudo pacman -U /var/cache/pacman/pkg/{package}-{version}.pkg.tar.zst",
        when: "Revert to older version of a package",
        notes: "Find versions: ls /var/cache/pacman/pkg/ | grep {package}",
    },
    CommandTemplate {
        task: "Verify package integrity",
        command: "pacman -Qk {package}",
        when: "Check if package files are intact",
        notes: "Use -Qkk for more thorough check",
    },
];
