//! SigmaOS Server Edition Engine & BBS Front Door Interface for SigmaOS
//!
//! Implements a headless SigmaOS Server edition with BBS front-door capabilities:
//! - `SigmaOSEdition`: `Server` vs `Desktop` edition enum & `SigmaOSEditionGuard` file reader (`/etc/sigmaos-edition`)
//! - `SigmaOSServerBbsMenuEngine`: BBS door system routing (`Status` -> btop, `Docker` -> lazydocker, `Logs` -> lazyjournal, `Update` -> sigmaos-update, `Backup`, `Network`, `Theme`, `Quit`)
//! - `SigmaOSServerLoginGreetingEngine`: Pre-login `/etc/issue` generator and login splash (`Splash`, `Menu`, `Off` greet modes, node callers, vitals summary, MOTD)
//! - `SigmaOSServerPackagesSpec`: Headless server package list filtering out Hyprland, Quickshell, audio, and GUI dependencies

use std::collections::BTreeMap;
use std::format;
use std::vec::Vec;

/// SigmaOS Edition
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigmaOSEdition {
    Server,
    Desktop,
}

impl SigmaOSEdition {
    pub fn as_str(&self) -> &'static str {
        match self {
            SigmaOSEdition::Server => "server",
            SigmaOSEdition::Desktop => "desktop",
        }
    }
}

/// Edition Gating Guard
#[derive(Debug, Clone)]
pub struct SigmaOSEditionGuard {
    pub current_edition: SigmaOSEdition,
    pub edition_file_path: String,
}

impl SigmaOSEditionGuard {
    pub fn new(edition: SigmaOSEdition) -> Self {
        Self {
            current_edition: edition,
            edition_file_path: "/etc/sigmaos-edition".to_string(),
        }
    }

    pub fn is_server(&self) -> bool {
        self.current_edition == SigmaOSEdition::Server
    }

    pub fn is_desktop(&self) -> bool {
        self.current_edition == SigmaOSEdition::Desktop
    }

    pub fn render_edition_file_content(&self) -> String {
        format!("SIGMAOS_EDITION={}\n", self.current_edition.as_str())
    }
}

impl Default for SigmaOSEditionGuard {
    fn default() -> Self {
        Self::new(SigmaOSEdition::Server)
    }
}

/// BBS Greeting Mode for SSH / Getty interactive logins
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbsGreetMode {
    Splash,
    Menu,
    Off,
}

/// BBS Door Menu Entry
#[derive(Debug, Clone)]
pub struct BbsDoorEntry {
    pub hotkey: char,
    pub label: String,
    pub target_command: String,
    pub description: String,
}

/// SigmaOS Server BBS Menu Engine
pub struct SigmaOSServerBbsMenuEngine {
    pub doors: BTreeMap<char, BbsDoorEntry>,
    pub node_number: u32,
    pub sysop_name: String,
}

impl SigmaOSServerBbsMenuEngine {
    pub fn new(node_num: u32, sysop: &str) -> Self {
        let mut engine = Self {
            doors: BTreeMap::new(),
            node_number: node_num,
            sysop_name: sysop.to_string(),
        };

        engine.add_door('S', "Status", "btop", "System vitals and process monitor");
        engine.add_door('D', "Docker", "lazydocker", "Container management console");
        engine.add_door('L', "Logs", "lazyjournal", "Journald log analyzer");
        engine.add_door(
            'U',
            "Update",
            "sigmaos-update",
            "System update with pre-flight snapshot",
        );
        engine.add_door(
            'B',
            "Backup",
            "sigmaos-backup status",
            "Btrfs/Snapper backup controls",
        );
        engine.add_door(
            'N',
            "Network",
            "ufw status verbose",
            "UFW firewall and interface status",
        );
        engine.add_door(
            'T',
            "Theme",
            "sigmaos-theme-set",
            "Switch system terminal theme",
        );
        engine.add_door('Q', "Quit", "exit", "Exit to interactive shell");
        engine
    }

    pub fn add_door(&mut self, key: char, label: &str, cmd: &str, desc: &str) {
        self.doors.insert(
            key,
            BbsDoorEntry {
                hotkey: key,
                label: label.to_string(),
                target_command: cmd.to_string(),
                description: desc.to_string(),
            },
        );
    }

    pub fn execute_door(&self, key: char) -> Result<String, &'static str> {
        if let Some(door) = self.doors.get(&key.to_ascii_uppercase()) {
            Ok(format!(
                "Launching BBS Door [{}]: {}",
                door.label, door.target_command
            ))
        } else {
            Err("Invalid BBS door selection")
        }
    }

    pub fn render_bbs_menu_art(&self) -> String {
        let mut art = format!(
            "=== SIGMAOS SERVER BBS (Node #{}) - Sysop: {} ===\n\n",
            self.node_number, self.sysop_name
        );
        for door in self.doors.values() {
            art.push_str(&format!(
                " [{}] {:<10} - {}\n",
                door.hotkey, door.label, door.description
            ));
        }
        art.push_str("\nSelect door [S/D/L/U/B/N/T/Q]: ");
        art
    }
}

impl Default for SigmaOSServerBbsMenuEngine {
    fn default() -> Self {
        Self::new(1, "sysop")
    }
}

/// Server Login Greeting Engine
pub struct SigmaOSServerLoginGreetingEngine {
    pub greet_mode: BbsGreetMode,
    pub callers_today: u32,
    pub motd_text: String,
}

impl SigmaOSServerLoginGreetingEngine {
    pub fn new(motd: &str) -> Self {
        Self {
            greet_mode: BbsGreetMode::Splash,
            callers_today: 1,
            motd_text: motd.to_string(),
        }
    }

    pub fn set_greet_mode(&mut self, mode: BbsGreetMode) {
        self.greet_mode = mode;
    }

    pub fn record_caller_login(&mut self) -> u32 {
        self.callers_today += 1;
        self.callers_today
    }

    pub fn render_etc_issue(&self, hostname: &str, ip_addr: &str) -> String {
        format!(
            "SigmaOS Server 4.0 ({})\nHost: {} | IP: {}\n\n",
            hostname, hostname, ip_addr
        )
    }

    pub fn render_login_splash(&self, hostname: &str, node_num: u32) -> String {
        match self.greet_mode {
            BbsGreetMode::Off => String::new(),
            BbsGreetMode::Splash | BbsGreetMode::Menu => {
                format!(
                    "====================================================\n\
                     Welcome to SIGMAOS SERVER [{}]\n\
                     Node: #{} | Callers Today: {}\n\
                     MOTD: {}\n\
                     ====================================================\n\
                     Press [ENTER] for BBS Menu, or any key for Shell...\n",
                    hostname, node_num, self.callers_today, self.motd_text
                )
            }
        }
    }
}

impl Default for SigmaOSServerLoginGreetingEngine {
    fn default() -> Self {
        Self::new("Welcome to SigmaOS Server edition!")
    }
}

/// SigmaOS Server Packages Specification
#[derive(Debug, Clone)]
pub struct SigmaOSServerPackagesSpec {
    pub included_packages: Vec<String>,
    pub excluded_gui_packages: Vec<String>,
}

impl SigmaOSServerPackagesSpec {
    pub fn new() -> Self {
        Self {
            included_packages: vec![
                "base".to_string(),
                "linux".to_string(),
                "linux-firmware".to_string(),
                "openssh".to_string(),
                "ufw".to_string(),
                "docker".to_string(),
                "docker-compose".to_string(),
                "snapper".to_string(),
                "btop".to_string(),
                "lazygit".to_string(),
                "lazydocker".to_string(),
                "lazyjournal".to_string(),
                "gum".to_string(),
                "starship".to_string(),
            ],
            excluded_gui_packages: vec![
                "hyprland".to_string(),
                "quickshell".to_string(),
                "waybar".to_string(),
                "pipewire".to_string(),
                "mako".to_string(),
                "walker".to_string(),
                "firefox".to_string(),
                "ghostty".to_string(),
            ],
        }
    }

    pub fn is_package_allowed(&self, pkg: &str) -> bool {
        !self.excluded_gui_packages.contains(&pkg.to_string())
    }

    pub fn filter_package_list(&self, raw_packages: &[&str]) -> Vec<String> {
        raw_packages
            .iter()
            .filter(|p| self.is_package_allowed(p))
            .map(|p| p.to_string())
            .collect()
    }
}

impl Default for SigmaOSServerPackagesSpec {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[cfg(test)]
mod sigmaos_server_tests {
    use super::*;

    #[test]
    fn test_edition_guard() {
        let guard = SigmaOSEditionGuard::new(SigmaOSEdition::Server);
        assert!(guard.is_server());
        assert!(!guard.is_desktop());
        assert!(guard
            .render_edition_file_content()
            .contains("SIGMAOS_EDITION=server"));
    }

    #[test]
    fn test_bbs_menu_engine() {
        let menu = SigmaOSServerBbsMenuEngine::new(1, "sysadmin");
        assert_eq!(menu.doors.len(), 8);
        let res = menu.execute_door('S').unwrap();
        assert!(res.contains("btop"));

        let art = menu.render_bbs_menu_art();
        assert!(art.contains("Node #1"));
        assert!(art.contains("Status"));
    }

    #[test]
    fn test_login_greeting_engine() {
        let mut greeting = SigmaOSServerLoginGreetingEngine::new("Server online");
        assert_eq!(greeting.record_caller_login(), 2);

        let splash = greeting.render_login_splash("homelab", 1);
        assert!(splash.contains("SIGMAOS SERVER [homelab]"));
        assert!(splash.contains("Callers Today: 2"));

        greeting.set_greet_mode(BbsGreetMode::Off);
        assert!(greeting.render_login_splash("homelab", 1).is_empty());
    }

    #[test]
    fn test_server_package_spec() {
        let spec = SigmaOSServerPackagesSpec::new();
        assert!(spec.is_package_allowed("docker"));
        assert!(!spec.is_package_allowed("hyprland"));

        let input = vec!["docker", "hyprland", "btop", "waybar"];
        let filtered = spec.filter_package_list(&input);
        assert_eq!(filtered, vec!["docker".to_string(), "btop".to_string()]);
    }
}
