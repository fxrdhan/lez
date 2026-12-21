// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Access Control List (`+`) indicator and extended ACL display.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use crate::common::{TempTestDir, lez_in, success_stdout};

#[test]
fn macos_acl_shows_plus_indicator_and_entries() {
    let dir = TempTestDir::new("macos_acl");
    let plain = dir.create_file("plain.txt", b"a");
    let granted = dir.create_file("granted.txt", b"b");
    std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o600)).expect("chmod plain");
    std::fs::set_permissions(&granted, std::fs::Permissions::from_mode(0o600))
        .expect("chmod granted");

    let status = Command::new("chmod")
        .args(["+a", "everyone allow read"])
        .arg(&granted)
        .status()
        .expect("run chmod +a");
    if !status.success() {
        eprintln!("skipped: filesystem refused chmod +a");
        return;
    }

    let long =
        success_stdout(lez_in(dir.path()).args(["-l", "--no-filesize", "--no-user", "--no-time"]));
    let plain_line = long
        .lines()
        .find(|l| l.ends_with("plain.txt"))
        .expect("plain line");
    let granted_line = long
        .lines()
        .find(|l| l.ends_with("granted.txt"))
        .expect("granted line");
    assert!(
        !plain_line.contains('+'),
        "unexpected '+' on plain: {plain_line}"
    );
    assert!(
        granted_line.contains('+'),
        "missing '+' on ACL file: {granted_line}"
    );

    let extended = success_stdout(lez_in(dir.path()).args([
        "-l@",
        "--no-filesize",
        "--no-user",
        "--no-time",
        "granted.txt",
    ]));
    assert!(extended.contains('+'), "extended missing '+':\n{extended}");
    assert!(
        extended.contains("acl:") && extended.contains("everyone") && extended.contains("read"),
        "extended missing ACL entry:\n{extended}"
    );

    let suppressed = success_stdout(lez_in(dir.path()).args([
        "-l",
        "--no-extended",
        "--no-filesize",
        "--no-user",
        "--no-time",
        "granted.txt",
    ]));
    assert!(
        !suppressed.contains('+') && !suppressed.contains('@'),
        "--no-extended must suppress both markers: {suppressed}"
    );

    let json = success_stdout(lez_in(dir.path()).args([
        "--json",
        "-l",
        "--no-filesize",
        "--no-user",
        "--no-time",
        "granted.txt",
    ]));
    assert!(
        json.contains("+\""),
        "JSON Permissions must end with '+': {json}"
    );
}
