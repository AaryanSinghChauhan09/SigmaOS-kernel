// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn cli_info_features_json_and_version_aaa() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-kernel");

    // Act
    let ver = Command::new(bin).arg("--version").output().unwrap();
    let info = Command::new(bin).args(["info", "--json"]).output().unwrap();
    let feats = Command::new(bin)
        .args(["features", "--json"])
        .output()
        .unwrap();
    let bad = Command::new(bin)
        .args(["sysctl", "../etc/passwd"])
        .output()
        .unwrap();

    // Assert
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains("sigmaos-kernel"));
    assert!(info.status.success());
    assert!(String::from_utf8_lossy(&info.stdout).contains("\"release\":"));
    assert!(feats.status.success());
    assert!(String::from_utf8_lossy(&feats.stdout).contains("\"features\":["));
    assert!(!bad.status.success());
}
