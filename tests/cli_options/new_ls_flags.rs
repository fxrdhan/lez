// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Integration tests for `--zero`, `--one-file-system`, and `--no-git-ignore`.

use std::collections::BTreeSet;

use crate::common::{TempTestDir, lez_in, success_stdout};

fn split_nul(bytes: &[u8]) -> Vec<Vec<u8>> {
    assert_eq!(
        bytes.last(),
        Some(&0),
        "expected NUL-terminated output, got: {bytes:?}"
    );
    bytes[..bytes.len() - 1]
        .split(|&b| b == 0)
        .map(<[u8]>::to_vec)
        .collect()
}

#[test]
fn zero_emits_raw_unquoted_nul_delimited_entries() {
    let dir = TempTestDir::new("zero_raw");
    #[cfg(unix)]
    let tricky = "a 'q' b\nc\u{202E}txt";
    #[cfg(not(unix))]
    let tricky = "a 'q' b c\u{202E}txt";
    dir.create_file("plain.txt", b"1");
    dir.create_file(tricky, b"2");

    let out = lez_in(dir.path()).arg("--zero").output().unwrap();
    assert!(out.status.success(), "{:?}", out);
    assert!(!out.stdout.contains(&0x1b), "unexpected ANSI escape");

    let entries = split_nul(&out.stdout);
    let set: BTreeSet<Vec<u8>> = entries.into_iter().collect();
    assert!(set.contains(b"plain.txt".as_slice()), "{set:?}");
    assert!(set.contains(tricky.as_bytes()), "{set:?}");
    assert_eq!(set.len(), 2);

    // Streaming fast path (`--sort=none`) must emit identical raw entries.
    let streamed = lez_in(dir.path())
        .args(["--zero", "--sort=none"])
        .output()
        .unwrap();
    assert!(streamed.status.success(), "{:?}", streamed);
    let streamed_set: BTreeSet<Vec<u8>> = split_nul(&streamed.stdout).into_iter().collect();
    assert_eq!(streamed_set, set);

    // `--color=always` must still produce plain raw bytes with `--zero`.
    let colored = lez_in(dir.path())
        .args(["--zero", "--color=always"])
        .output()
        .unwrap();
    assert!(colored.status.success(), "{:?}", colored);
    assert!(!colored.stdout.contains(&0x1b), "unexpected ANSI escape");
    assert_eq!(colored.stdout, out.stdout);
}

#[test]
fn zero_multiple_dirs_and_strict_conflict() {
    let dir = TempTestDir::new("zero_multi");
    dir.create_dir("d1");
    dir.create_dir("d2");
    dir.create_file("d1/f1", b"a");
    dir.create_file("d2/f2", b"b");

    let out = lez_in(dir.path())
        .args(["--zero", "d1", "d2"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out);
    assert_eq!(out.stdout, b"d1:\0f1\0\0d2:\0f2\0");

    let conflict = lez_in(dir.path())
        .env("LEZ_STRICT", "1")
        .args(["--zero", "--long"])
        .output()
        .unwrap();
    assert_eq!(conflict.status.code(), Some(3), "{:?}", conflict);
}

#[cfg(feature = "git")]
#[test]
fn no_git_ignore_overrides_flag_and_config_while_keeping_git_column() {
    let dir = TempTestDir::new("no_git_ignore");
    let init = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir.path())
        .status();
    if !init.is_ok_and(|s| s.success()) {
        return;
    }

    dir.create_file(".gitignore", b"secret.log\n");
    dir.create_file("secret.log", b"ignored");
    dir.create_file("visible.txt", b"shown");

    let cfg_dir = TempTestDir::new("no_git_ignore_cfg");
    let cfg_path = cfg_dir.create_file("lez.toml", b"[filter]\ngit_ignore = true\n");

    let ignored = success_stdout(
        lez_in(dir.path())
            .args(["--config"])
            .arg(&cfg_path)
            .args(["-1"]),
    );
    assert!(!ignored.contains("secret.log"), "{ignored:?}");
    assert!(ignored.contains("visible.txt"), "{ignored:?}");

    let via_config = success_stdout(lez_in(dir.path()).args(["--config"]).arg(&cfg_path).args([
        "--no-git-ignore",
        "-l",
        "--no-extended",
        "--git",
    ]));
    assert!(via_config.contains("secret.log"), "{via_config:?}");
    assert!(
        via_config.contains("-I secret.log"),
        "expected ignored git status: {via_config:?}"
    );

    let via_flag = success_stdout(lez_in(dir.path()).args([
        "--no-config",
        "--git-ignore",
        "--no-git-ignore",
        "-1",
    ]));
    assert!(via_flag.contains("secret.log"), "{via_flag:?}");
}

#[test]
fn one_file_system_lists_same_filesystem_across_views() {
    let dir = TempTestDir::new("one_fs");
    dir.create_dir("sub");
    dir.create_file("root.txt", b"hello");
    dir.create_file("sub/nested.txt", b"world");

    let rec = success_stdout(lez_in(dir.path()).args(["-R", "--one-file-system"]));
    assert!(rec.contains("root.txt"), "{rec:?}");
    assert!(rec.contains("nested.txt"), "{rec:?}");

    let tree = success_stdout(lez_in(dir.path()).args(["-T", "--one-file-system"]));
    assert!(tree.contains("root.txt"), "{tree:?}");
    assert!(tree.contains("nested.txt"), "{tree:?}");

    let total = success_stdout(lez_in(dir.path()).args([
        "-l",
        "--no-extended",
        "--total-size",
        "--one-file-system",
    ]));
    assert!(total.contains("sub"), "{total:?}");
    assert!(total.contains('5'), "{total:?}");

    let json = success_stdout(lez_in(dir.path()).args(["--json", "-R", "--one-file-system"]));
    assert!(json.contains("root.txt"), "{json:?}");
    assert!(json.contains("nested.txt"), "{json:?}");
}
