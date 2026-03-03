//! Networking skill — network diagnostics, configuration, troubleshooting.

use crate::agent::action::Action;
use crate::agent::skills::{keyword_score, CommandTemplate, Skill, ValidationResult};

pub struct NetworkingSkill;

impl Skill for NetworkingSkill {
    fn id(&self) -> &'static str {
        "networking"
    }

    fn name(&self) -> &'static str {
        "Linux Networking"
    }

    fn description(&self) -> &'static str {
        "Network configuration, diagnostics, WiFi, DNS, firewall"
    }

    fn relevance(&self, input: &str) -> f32 {
        keyword_score(input, &[
            ("network", 0.6),
            ("wifi", 0.7),
            ("ethernet", 0.5),
            ("internet", 0.5),
            ("ip", 0.3),
            ("ping", 0.5),
            ("dns", 0.6),
            ("dhcp", 0.5),
            ("gateway", 0.5),
            ("route", 0.3),
            ("firewall", 0.6),
            ("iptables", 0.7),
            ("nftables", 0.7),
            ("ufw", 0.6),
            ("port", 0.3),
            ("ssh", 0.4),
            ("vpn", 0.5),
            ("proxy", 0.4),
            ("curl", 0.3),
            ("wget", 0.3),
            ("download", 0.2),
            ("networkmanager", 0.8),
            ("nmcli", 0.8),
            ("iwd", 0.7),
            ("wpa_supplicant", 0.7),
            ("socket", 0.3),
            ("connect", 0.2),
            ("connection", 0.3),
            ("disconnect", 0.4),
            ("bridge", 0.4),
            ("hostname", 0.4),
        ])
    }

    fn knowledge_context(&self) -> &str {
        r#"Linux networking on Arch Linux.

NETWORKMANAGER (most common on Arch desktops):
  nmcli device status              Show interface status
  nmcli connection show            List saved connections
  nmcli device wifi list           Scan WiFi networks
  nmcli device wifi connect SSID password PASSWORD   Connect to WiFi
  nmcli connection up name         Activate a connection
  nmcli connection down name       Deactivate
  nmcli connection delete name     Remove saved connection
  nmcli general hostname newhostname   Set hostname
  nmtui                            Terminal UI for NetworkManager

IWD (lightweight alternative):
  iwctl                            Interactive mode
  iwctl station wlan0 scan
  iwctl station wlan0 get-networks
  iwctl station wlan0 connect SSID

IP COMMANDS (iproute2):
  ip addr                          Show IP addresses
  ip addr show dev eth0            Show specific interface
  ip link                          Show interfaces (up/down)
  ip link set eth0 up              Bring interface up
  ip link set eth0 down            Bring interface down
  ip route                         Show routing table
  ip route add default via 192.168.1.1  Set default gateway
  ip neigh                         Show ARP table (neighbor cache)

DNS:
  /etc/resolv.conf                 DNS resolver config (often managed by NM)
  resolvectl status                systemd-resolved status
  resolvectl query example.com     DNS lookup via systemd-resolved
  dig example.com                  DNS lookup (install: pacman -S bind)
  nslookup example.com             Simple DNS lookup

DIAGNOSTICS:
  ping -c 4 hostname               Test connectivity
  traceroute hostname              Show route to host (install: pacman -S traceroute)
  mtr hostname                     Better traceroute (install: pacman -S mtr)
  ss -tlnp                         Show listening TCP ports
  ss -ulnp                         Show listening UDP ports
  ss -tanp                         All TCP connections
  curl -I https://example.com      HTTP headers only
  curl ifconfig.me                 Show public IP

FIREWALL:
  Arch doesn't enable a firewall by default.
  nftables (modern):
    sudo nft list ruleset           Show current rules
    sudo systemctl enable nftables  Enable on boot
  ufw (simpler):
    sudo pacman -S ufw
    sudo ufw enable
    sudo ufw allow 22               Allow SSH
    sudo ufw status verbose

SSH:
  ssh user@host                    Connect
  ssh-keygen -t ed25519            Generate key pair
  ssh-copy-id user@host            Copy public key to server
  Config: ~/.ssh/config            Per-host settings

COMMON ISSUES:
  "No internet after install" → Enable & start NetworkManager:
    sudo systemctl enable --now NetworkManager
  "WiFi not detected" → Check: ip link (is wlan0 listed?)
    If not: check driver: lspci -k | grep -A3 Network
    May need firmware: linux-firmware package
  "DNS not resolving" → Check /etc/resolv.conf
    Quick fix: echo "nameserver 8.8.8.8" | sudo tee /etc/resolv.conf
  "Connection drops" → Check: journalctl -u NetworkManager -f
"#
    }

    fn command_templates(&self) -> &[CommandTemplate] {
        &NET_TEMPLATES
    }

    fn validate(&self, _action: &Action) -> ValidationResult {
        ValidationResult::Ok
    }
}

static NET_TEMPLATES: [CommandTemplate; 8] = [
    CommandTemplate {
        task: "Show network status",
        command: "ip -br addr && echo && nmcli device status 2>/dev/null",
        when: "User asks about network/connectivity",
        notes: "",
    },
    CommandTemplate {
        task: "Connect to WiFi",
        command: "nmcli device wifi connect '{ssid}' password '{password}'",
        when: "User wants to connect to WiFi",
        notes: "Scan first: nmcli device wifi list",
    },
    CommandTemplate {
        task: "Test connectivity",
        command: "ping -c 4 {host}",
        when: "User wants to test if a host is reachable",
        notes: "Use archlinux.org to test general internet",
    },
    CommandTemplate {
        task: "Show listening ports",
        command: "ss -tlnp",
        when: "User asks about open ports or what's listening",
        notes: "Add -u for UDP. Use -a for all connections",
    },
    CommandTemplate {
        task: "DNS lookup",
        command: "resolvectl query {hostname}",
        when: "Check DNS resolution",
        notes: "Alternative: dig {hostname} or nslookup {hostname}",
    },
    CommandTemplate {
        task: "Show public IP",
        command: "curl -s ifconfig.me",
        when: "User asks for public/external IP",
        notes: "",
    },
    CommandTemplate {
        task: "Restart networking",
        command: "sudo systemctl restart NetworkManager",
        when: "Network issues after config change",
        notes: "Or: nmcli networking off && nmcli networking on",
    },
    CommandTemplate {
        task: "Scan WiFi networks",
        command: "nmcli device wifi list --rescan yes",
        when: "User wants to see available WiFi networks",
        notes: "",
    },
];
