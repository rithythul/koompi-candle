//! Filesystem skill — Linux filesystem operations, permissions, disk management.

use crate::agent::action::Action;
use crate::agent::skills::{keyword_score, CommandTemplate, Skill, ValidationResult};

pub struct FilesystemSkill;

impl Skill for FilesystemSkill {
    fn id(&self) -> &'static str {
        "filesystem"
    }

    fn name(&self) -> &'static str {
        "Linux Filesystem"
    }

    fn description(&self) -> &'static str {
        "File operations, permissions, disk management, partitioning"
    }

    fn relevance(&self, input: &str) -> f32 {
        keyword_score(input, &[
            ("file", 0.3),
            ("directory", 0.3),
            ("folder", 0.3),
            ("permission", 0.6),
            ("chmod", 0.8),
            ("chown", 0.8),
            ("disk", 0.4),
            ("mount", 0.6),
            ("unmount", 0.6),
            ("umount", 0.7),
            ("partition", 0.7),
            ("format", 0.3),
            ("mkfs", 0.8),
            ("fdisk", 0.8),
            ("ext4", 0.6),
            ("btrfs", 0.6),
            ("ntfs", 0.5),
            ("fstab", 0.8),
            ("space", 0.2),
            ("storage", 0.3),
            ("symlink", 0.6),
            ("link", 0.3),
            ("delete", 0.2),
            ("copy", 0.2),
            ("move", 0.2),
            ("rename", 0.3),
            ("find", 0.3),
            ("du", 0.4),
            ("df", 0.4),
        ])
    }

    fn knowledge_context(&self) -> &str {
        r#"Linux filesystem knowledge for Arch Linux.

DISK USAGE:
  df -h                    Show mounted filesystem usage
  df -h /                  Show root partition usage
  du -sh /path             Size of a directory
  du -sh /* 2>/dev/null    Size of top-level directories
  ncdu /path               Interactive disk usage (install: pacman -S ncdu)
  lsblk                    List block devices and partitions
  lsblk -f                 Show filesystems and UUIDs
  blkid                    Show block device attributes

PERMISSIONS:
  Format: rwxrwxrwx = owner/group/other
  chmod 755 file           rwxr-xr-x (executable)
  chmod 644 file           rw-r--r-- (regular file)
  chmod 600 file           rw------- (private)
  chmod +x file            Add execute permission
  chmod -R 755 dir/        Recursive permission change
  chown user:group file    Change ownership
  chown -R user:group dir/ Recursive ownership change

COMMON FILE OPERATIONS:
  cp -r src/ dest/         Copy directory recursively
  mv old new               Move/rename
  rm -r dir/               Remove directory (DESTRUCTIVE)
  rm -rf dir/              Force remove (VERY DESTRUCTIVE — no prompt)
  ln -s target linkname    Create symbolic link
  find / -name "*.conf"    Find files by name
  find / -size +100M       Find files larger than 100MB
  find /path -mtime -7     Files modified in last 7 days
  locate filename          Fast search (needs: sudo updatedb)

MOUNTING:
  mount /dev/sdX1 /mnt     Mount partition
  umount /mnt              Unmount
  mount -o remount,rw /    Remount root as read-write (recovery)

  /etc/fstab format:
  <device>  <mountpoint>  <type>  <options>  <dump>  <pass>
  UUID=xxx  /home         ext4    defaults   0       2

  To find UUID: blkid | grep sdX

FILESYSTEM CREATION:
  mkfs.ext4 /dev/sdX1     Format as ext4
  mkfs.btrfs /dev/sdX1    Format as btrfs
  mkfs.fat -F32 /dev/sdX1 Format as FAT32 (EFI)

BTRFS specifics (common on Arch):
  btrfs subvolume list /           List subvolumes
  btrfs filesystem usage /         Show usage details
  btrfs scrub start /              Check data integrity
  btrfs balance start /            Balance data across devices
  snapper (for snapshots): snapper -c root create --description "backup"

IMPORTANT SAFETY:
  - NEVER run mkfs on a mounted partition
  - ALWAYS double-check device names before dd, mkfs, or fdisk
  - Use lsblk to verify which device is which
  - Back up /etc/fstab before editing
"#
    }

    fn command_templates(&self) -> &[CommandTemplate] {
        &FS_TEMPLATES
    }

    fn validate(&self, action: &Action) -> ValidationResult {
        if let Action::Shell { cmd } = action {
            let lower = cmd.to_lowercase();
            // Catch extremely dangerous patterns
            if lower.contains("rm -rf /") && !lower.contains("rm -rf /var/cache") {
                return ValidationResult::Reject(
                    "DANGER: 'rm -rf /' will destroy the entire filesystem. Rejecting.".into(),
                );
            }
            if lower.contains("dd if=") && lower.contains("of=/dev/sd") {
                return ValidationResult::Warn(
                    "dd writes directly to disk with no undo. Triple-check the device name.".into(),
                );
            }
            if lower.contains("mkfs") {
                return ValidationResult::Warn(
                    "mkfs will FORMAT the partition, destroying all data. Verify the device name.".into(),
                );
            }
            if lower.contains("chmod -r 777") || lower.contains("chmod 777 /") {
                return ValidationResult::Reject(
                    "Setting 777 permissions recursively on system directories is a security risk. Rejected.".into(),
                );
            }
        }
        ValidationResult::Ok
    }
}

static FS_TEMPLATES: [CommandTemplate; 6] = [
    CommandTemplate {
        task: "Check disk usage",
        command: "df -h",
        when: "User asks about disk space",
        notes: "Add path for specific filesystem: df -h /home",
    },
    CommandTemplate {
        task: "Find large files",
        command: "find {path} -type f -size +100M -exec ls -lh {} + 2>/dev/null | sort -k5 -h | tail -20",
        when: "User wants to find what's using disk space",
        notes: "Adjust size threshold as needed",
    },
    CommandTemplate {
        task: "Directory size",
        command: "du -sh {path}",
        when: "User wants to know folder size",
        notes: "Use du -sh */ to see subdirectory sizes",
    },
    CommandTemplate {
        task: "List partitions",
        command: "lsblk -f",
        when: "User asks about partitions or devices",
        notes: "Shows filesystem type and UUIDs",
    },
    CommandTemplate {
        task: "Fix permissions",
        command: "chmod {mode} {path}",
        when: "Permission denied errors or access issues",
        notes: "Common modes: 755 (dirs), 644 (files), 600 (private)",
    },
    CommandTemplate {
        task: "Find files",
        command: "find {path} -name '{pattern}'",
        when: "User is looking for a file",
        notes: "Use -iname for case-insensitive",
    },
];
