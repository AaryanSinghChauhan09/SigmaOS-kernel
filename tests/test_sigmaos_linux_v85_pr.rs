// SPDX-License-Identifier: GPL-3.0-or-later
// Integration Test for SigmaOS Linux Missing Components V85 PR Gateway Engine
// (`tests/test_sigmaos_linux_v85_pr.rs`)

#[path = "../src/distro/sigmaos_linux_missing_components_v85_pr.rs"]
mod sigmaos_linux_missing_components_v85_pr;

use sigmaos_linux_missing_components_v85_pr::*;

#[test]
fn test_sigmaos_linux_v85_integration_suite() {
    let suite = SigmaOSLinuxMissingComponentsV85MasterSuite::new();
    let prs = suite.collect_all_prs();
    assert_eq!(prs.len(), 10);
    assert_eq!(suite.calculate_parity_score(), 100.0);

    for pr in &prs {
        assert!(pr.pr_id >= 8501 && pr.pr_id <= 8510);
        assert!(!pr.title.is_empty());
        assert_eq!(pr.status, SigmaOSPrStatusV85::Validated);
    }

    // Verify individual component operations
    let mut hyprland = SigmaOSHyprlandCompositorLayoutEngineV85::new();
    assert!(hyprland.set_layout("dwindle").contains("dwindle"));

    let waybar = SigmaOSWaybarStatusHudEngineV85::new();
    assert!(waybar
        .reload_theme_css("/etc/waybar/style.css")
        .contains("24 modules"));

    let mut ghostty = SigmaOSGhosttyPtyTerminalEngineV85::new();
    assert!(ghostty.tune_font("JetBrains Mono", 13.0).contains("13.0pt"));

    let walker = SigmaOSWalkerLauncherEngineV85::new();
    assert!(walker
        .search_query("terminal")
        .contains("8192 cliphist entries"));

    let mut wallust = SigmaOSWallustThemeSyncEngineV85::new();
    assert!(wallust
        .sync_wallpaper_and_palette("/path/wall.png", "catppuccin")
        .contains("catppuccin"));

    let mut hyprlock = SigmaOSHyprlockPamSecurityEngineV85::new();
    assert!(hyprlock.set_idle_timeout(300).contains("300s"));

    let mut ananicy = SigmaOSAnanicyGameModeEngineV85::new();
    assert!(ananicy.toggle_gamemode(true).contains("true"));

    let herdr = SigmaOSHerdrAiSchedulerEngineV85::new();
    assert!(herdr
        .trigger_ai_agent_workflow("analyze logs")
        .contains("analyze logs"));

    let shield = SigmaOSFailClosedSudoPrivilegeShieldEngineV85::new();
    assert!(shield.verify_sudo_request("admin", "systemctl restart sshd"));

    let chord = SigmaOSWallustChordThemeNavigatorEngineV85::new();
    assert!(chord
        .trigger_chord_action("SUPER+ALT+L")
        .contains("SUPER+ALT+L"));
}
