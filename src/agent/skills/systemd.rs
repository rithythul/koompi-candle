//! systemd skill — service management, journald, timers, targets.
//!
//! Provides structured knowledge so any model can help manage systemd
//! services, read logs, and configure timers correctly.

use crate::agent::action::Action;
use crate::agent::skills::{keyword_score, CommandTemplate, Skill, ValidationResult};

pub struct SystemdSkill;

impl Skill for SystemdSkill {
    fn id(&self) -> &'static str {
        "systemd"
    }

    fn name(&self) -> &'static str {
        "systemd Service Manager"
    }

    fn description(&self) -> &'static str {
        "systemd services, journalctl logs, timers, targets, and boot management"
    }

    fn relevance(&self, input: &str) -> f32 {
        keyword_score(input, &[
            ("systemd", 0.9),
            ("systemctl", 0.9),
            ("service", 0.5),
            ("journalctl", 0.8),
            ("journal", 0.4),
            ("log", 0.2),
            ("logs", 0.3),
            ("timer", 0.5),
            ("boot", 0.3),
            ("startup", 0.3),
            ("daemon", 0.4),
            ("enable", 0.2),
            ("disable", 0.2),
            ("restart", 0.4),
            ("status", 0.2),
            ("failed", 0.3),
            ("target", 0.3),
            ("unit", 0.2),
            ("cron", 0.4),
            ("autostart", 0.4),
        ])
    }

    fn knowledge_context(&self) -> &str {
        r#"systemd is the init system and service manager for Arch Linux.

SERVICE MANAGEMENT (systemctl):
  systemctl start name.service       Start a service now
  systemctl stop name.service        Stop a service
  systemctl restart name.service     Restart a service
  systemctl reload name.service      Reload config without restart
  systemctl enable name.service      Start on boot
  systemctl disable name.service     Don't start on boot
  systemctl enable --now name        Enable AND start immediately
  systemctl status name.service      Show service status
  systemctl is-active name           Check if running
  systemctl is-enabled name          Check if enabled on boot
  systemctl list-units --type=service --state=running    List running services
  systemctl list-units --failed      List failed units
  systemctl daemon-reload            Reload after editing unit files
  systemctl mask name.service        Completely prevent starting
  systemctl unmask name.service      Undo mask

LOGS (journalctl):
  journalctl -u name.service        Logs for a specific service
  journalctl -u name -f              Follow (tail) service logs
  journalctl -b                      Logs since last boot
  journalctl -b -1                   Logs from previous boot
  journalctl --since "1 hour ago"    Recent logs
  journalctl --since today           Today's logs
  journalctl -p err                  Only errors
  journalctl -p warning              Warnings and above
  journalctl --disk-usage            How much disk journals use
  journalctl --vacuum-size=500M      Limit journal to 500MB
  journalctl -k                      Kernel messages only
  journalctl -xe                     End of log with explanations

TIMERS (systemd replacement for cron):
  systemctl list-timers              Show all timers
  To create a timer:
    1. Create /etc/systemd/system/name.service (what to run)
    2. Create /etc/systemd/system/name.timer (when to run)
    3. systemctl enable --now name.timer

  Timer example (/etc/systemd/system/backup.timer):
    [Unit]
    Description=Daily backup

    [Timer]
    OnCalendar=daily
    Persistent=true

    [Install]
    WantedBy=timers.target

TARGETS (runlevels):
  graphical.target    — GUI (equivalent to runlevel 5)
  multi-user.target   — CLI only (equivalent to runlevel 3)
  rescue.target       — Single user (recovery)
  systemctl get-default               Show default target
  systemctl set-default TARGET        Set default target
  systemctl isolate multi-user.target Switch to CLI mode now

UNIT FILE LOCATIONS:
  /usr/lib/systemd/system/  — Package-installed unit files (don't edit)
  /etc/systemd/system/      — Admin overrides (edit here)
  ~/.config/systemd/user/   — User services (no sudo needed)

COMMON ISSUES:
  Service won't start → Check: journalctl -u name.service -xe
  Service starts but crashes → Check: systemctl status name && journalctl -u name
  High journal size → Fix: journalctl --vacuum-size=200M
  Boot slow → Analyze: systemd-analyze blame (shows slow services)
"#
    }

    fn command_templates(&self) -> &[CommandTemplate] {
        &SYSTEMD_TEMPLATES
    }

    fn validate(&self, action: &Action) -> ValidationResult {
        if let Action::Shell { cmd } = action {
            let lower = cmd.to_lowercase();
            // Warn about masking critical services
            if lower.contains("systemctl mask") {
                let critical = [
                    "systemd-logind",
                    "dbus",
                    "networkmanager",
                    "systemd-resolved",
                ];
                for svc in &critical {
                    if lower.contains(svc) {
                        return ValidationResult::Warn(format!(
                            "Masking {} could break the system. Proceed with caution.",
                            svc
                        ));
                    }
                }
            }
            // Remind about daemon-reload after editing units
            if lower.contains("nano /etc/systemd") || lower.contains("vim /etc/systemd") {
                return ValidationResult::Suggest(
                    "After editing unit files, run: sudo systemctl daemon-reload".into(),
                );
            }
        }
        ValidationResult::Ok
    }
}

static SYSTEMD_TEMPLATES: [CommandTemplate; 8] = [
    CommandTemplate {
        task: "Start a service",
        command: "sudo systemctl start {service}",
        when: "User wants to run a service now",
        notes: "Use enable --now to also start on boot",
    },
    CommandTemplate {
        task: "Enable on boot + start",
        command: "sudo systemctl enable --now {service}",
        when: "User wants service to persist across reboots",
        notes: "Combines enable + start",
    },
    CommandTemplate {
        task: "Check service status",
        command: "systemctl status {service}",
        when: "User wants to see if a service is running",
        notes: "No sudo needed for status",
    },
    CommandTemplate {
        task: "View service logs",
        command: "journalctl -u {service} -e --no-pager",
        when: "Troubleshoot a service",
        notes: "Add -f for live follow",
    },
    CommandTemplate {
        task: "List failed services",
        command: "systemctl --failed --no-pager",
        when: "User reports system problems or after boot",
        notes: "",
    },
    CommandTemplate {
        task: "Analyze slow boot",
        command: "systemd-analyze blame | head -20",
        when: "System boots slowly",
        notes: "Also try: systemd-analyze critical-chain",
    },
    CommandTemplate {
        task: "Clean old journals",
        command: "sudo journalctl --vacuum-size=200M",
        when: "Free disk space from logs",
        notes: "Or --vacuum-time=2weeks",
    },
    CommandTemplate {
        task: "Restart a service",
        command: "sudo systemctl restart {service}",
        when: "Service is misbehaving or config changed",
        notes: "Use reload if service supports it (less disruptive)",
    },
];
