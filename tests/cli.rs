// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::fs;
use std::process::Command;

#[test]
fn verify_reports_exact_file_size_and_fails_on_missing() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-live-usb-builder");
    let tmp = tempfile::tempdir().expect("tempdir");
    let img = tmp.path().join("sigmaos-test.iso");
    fs::write(&img, vec![0xAAu8; 4096]).expect("write test image");

    // Act
    let ok = Command::new(bin)
        .args(["verify", img.to_str().unwrap()])
        .output()
        .expect("verify ok");
    let bad = Command::new(bin)
        .args(["verify", "/nonexistent/sigmaos-missing.iso"])
        .output()
        .expect("verify missing");

    // Assert
    assert!(ok.status.success());
    let stdout = String::from_utf8_lossy(&ok.stdout);
    assert!(stdout.contains("4096 bytes"), "stdout={stdout}");
    assert_eq!(bad.status.code(), Some(1));
}

#[test]
fn unknown_command_exits_with_code_2() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-live-usb-builder");

    // Act
    let out = Command::new(bin).arg("bogus").output().expect("spawn bin");

    // Assert
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage:"));
}

#[test]
fn list_succeeds_in_isolated_state_home() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-live-usb-builder");
    let tmp = tempfile::tempdir().expect("tempdir");

    // Act
    let out = Command::new(bin)
        .env("XDG_STATE_HOME", tmp.path())
        .env("XDG_DATA_HOME", tmp.path())
        .arg("list")
        .output()
        .expect("list");

    // Assert
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}
