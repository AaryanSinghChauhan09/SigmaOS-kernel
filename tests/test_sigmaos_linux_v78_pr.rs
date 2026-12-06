// SPDX-License-Identifier: GPL-3.0-or-later
// Integration Test for SigmaOS Linux Missing Components V78 PR Gateway Engine
// (`tests/test_sigmaos_linux_v78_pr.rs`)

#[path = "../src/distro/sigmaos_linux_missing_components_v78_pr.rs"]
mod sigmaos_linux_missing_components_v78_pr;

use sigmaos_linux_missing_components_v78_pr::*;

#[test]
fn test_v78_sigmaos_linux_integration_full() {
    let suite = SigmaOSLinuxMissingComponentsV78MasterSuite::new();
    let prs = suite.collect_all_prs();
    assert_eq!(prs.len(), 10);
    assert_eq!(suite.calculate_parity_score(), 100.0);

    let mut hyprland = SigmaOSHyprlandCompositorLayoutEngineV78::new();
    assert!(hyprland.set_layout("dwindle").contains("dwindle"));

    let waybar = SigmaOSWaybarStatusHudEngineV78::new();
    assert!(waybar
        .reload_theme_css("/etc/waybar/style.css")
        .contains("style.css"));

    let mut ghostty = SigmaOSGhosttyPtyTerminalEngineV78::new();
    assert!(ghostty
        .tune_font("JetBrains Mono", 11.5)
        .contains("JetBrains Mono"));

    let walker = SigmaOSWalkerLauncherEngineV78::new();
    assert!(walker.search_query("terminal").contains("terminal"));

    let mut wallust = SigmaOSWallustThemeSyncEngineV78::new();
    assert!(wallust
        .sync_wallpaper_and_palette("/usr/share/bg.png", "catppuccin")
        .contains("catppuccin"));

    let mut hyprlock = SigmaOSHyprlockPamSecurityEngineV78::new();
    assert!(hyprlock.set_idle_timeout(300).contains("300s"));

    let mut ananicy = SigmaOSAnanicyGameModeEngineV78::new();
    assert!(ananicy.toggle_gamemode(true).contains("true"));

    let herdr = SigmaOSHerdrAiSchedulerEngineV78::new();
    assert!(herdr
        .trigger_ai_agent_workflow("launch session")
        .contains("launch session"));

    let shield = SigmaOSFailClosedSudoPrivilegeShieldEngineV78::new();
    assert!(shield.verify_sudo_request("user", "systemctl status"));

    let chord = SigmaOSWallustChordThemeNavigatorEngineV78::new();
    assert!(chord
        .trigger_chord_action("SUPER+ALT+ENTER")
        .contains("SUPER+ALT+ENTER"));
}
