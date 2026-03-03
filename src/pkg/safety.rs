/// Critical packages that should trigger a warning before removal.
const CRITICAL_PACKAGES: &[&str] = &[
    "base",
    "linux",
    "linux-firmware",
    "systemd",
    "glibc",
    "pacman",
    "bash",
    "coreutils",
    "filesystem",
    "gcc-libs",
    "grub",
    "mkinitcpio",
    "sudo",
    "shadow",
    "util-linux",
];

/// Check if a package is critical and should warn before removal
pub fn is_critical(package: &str) -> bool {
    CRITICAL_PACKAGES.contains(&package)
}

/// Get list of critical packages
pub fn critical_packages() -> &'static [&'static str] {
    CRITICAL_PACKAGES
}
