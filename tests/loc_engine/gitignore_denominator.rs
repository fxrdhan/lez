// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! `--loc` percentage denominators and `--code` totals must stay aligned with
//! what `--git-ignore` lists:
//! - explicit git-ignored files and directories named on the CLI are listed,
//!   so they must also enter the denominator rather than reporting `900.0%`
//!   or `-`;
//! - a lone `*` allowlist in `.gitignore` (`*\n!*.rs\n`) must not treat the
//!   repository workdir root itself as ignored;
//! - files already tracked in Git are never hidden by `.gitignore`, even when
//!   a rule matches them or their parent directory.

#![cfg(feature = "git")]

use std::path::MAIN_SEPARATOR;

use crate::common::{TempGitRepo, lez_in, require_git, success_stdout};

const LOC_COLS: &[&str] = &[
    "-l",
    "--no-extended",
    "--no-permissions",
    "--no-filesize",
    "--no-user",
    "--no-time",
    "--loc",
];

fn joined(parent: &str, name: &str) -> String {
    format!("{parent}{MAIN_SEPARATOR}{name}")
}

fn nine_rust_lines() -> Vec<u8> {
    (1..=9)
        .map(|i| format!("fn f{i}() {{}}\n"))
        .collect::<String>()
        .into_bytes()
}

#[test]
fn explicit_gitignored_files_are_included_in_loc_denominator() {
    require_git();
    let repo = TempGitRepo::new("loc_explicit_ignored");
    repo.create_file(".gitignore", b"ignored.rs\nignored_dir/\n");
    repo.create_file("a.rs", b"fn a() {}\n");
    repo.create_file("ignored.rs", &nine_rust_lines());
    repo.create_file("ignored_dir/x.rs", b"fn x() {}\n");

    let run = |extra: &[&str]| success_stdout(lez_in(repo.path()).args(LOC_COLS).args(extra));

    // Details view: 1 line + 9 lines = 10 total -> 10.0% and 90.0%.
    assert_eq!(
        run(&["--git-ignore", "a.rs", "ignored.rs"]),
        "Rust 1 10.0% a.rs\nRust 9 90.0% ignored.rs\n"
    );

    // Grid-details view (`-lG`) with explicit width so piped stdout does not
    // fall back to plain details.
    assert_eq!(
        run(&["-G", "--width=110", "--git-ignore", "a.rs", "ignored.rs"]),
        "Rust 1 10.0% a.rs    Rust 9 90.0% ignored.rs\n"
    );

    // JSON view (`-l --json --loc`).
    let json_out = run(&["--json", "--git-ignore", "a.rs", "ignored.rs"]);
    let parsed: serde_json::Value = serde_json::from_str(&json_out).expect("valid JSON");
    assert_eq!(parsed["a.rs"]["Code %"], "10.0%");
    assert_eq!(parsed["ignored.rs"]["Code %"], "90.0%");

    // Explicit file inside a gitignored directory: 1 line + 1 line = 50.0% each.
    let nested_arg = joined("ignored_dir", "x.rs");
    assert_eq!(
        run(&["--git-ignore", "a.rs", &nested_arg]),
        format!("Rust 1 50.0% a.rs\nRust 1 50.0% {nested_arg}\n")
    );

    // `--code` counts explicitly named ignored files too.
    let code_out = success_stdout(lez_in(repo.path()).args([
        "--code=lines",
        "--git-ignore",
        "a.rs",
        "ignored.rs",
    ]));
    assert!(
        code_out.contains("Rust          2     10    10"),
        "expected 2 files / 10 code lines in --code output:\n{code_out}"
    );

    // Nearby case: listing `.` with `--git-ignore` still skips ignored entries.
    assert_eq!(run(&["--git-ignore", "."]), "Rust 1 100.0% a.rs\n");

    // Invoked from outside the repository with relative paths into it.
    let parent = repo.path().parent().expect("temp repo has parent");
    let dir_name = repo
        .path()
        .file_name()
        .expect("temp repo has dir name")
        .to_string_lossy();
    let rel_a = joined(&dir_name, "a.rs");
    let rel_ignored = joined(&dir_name, "ignored.rs");
    assert_eq!(
        success_stdout(
            lez_in(parent)
                .args(LOC_COLS)
                .args(["--git-ignore", &rel_a, &rel_ignored])
        ),
        format!("Rust 1 10.0% {rel_a}\nRust 9 90.0% {rel_ignored}\n")
    );
    // Listing the repository directory from outside still respects `.gitignore`.
    assert_eq!(
        success_stdout(
            lez_in(parent)
                .args(LOC_COLS)
                .args(["--git-ignore", &dir_name])
        ),
        "Rust 1 100.0% a.rs\n"
    );
}

#[test]
fn explicit_gitignored_directory_and_cwd_inside_it_compute_shares() {
    require_git();
    let repo = TempGitRepo::new("loc_ignored_dir");
    repo.create_file(".gitignore", b"ignored_dir/\n");
    repo.create_file("ignored_dir/x.rs", b"fn x() {}\n");
    repo.create_file("ignored_dir/y.rs", b"fn y1() {}\nfn y2() {}\nfn y3() {}\n");

    let expected = "Rust 1 25.0% x.rs\nRust 3 75.0% y.rs\n";
    assert_eq!(
        success_stdout(
            lez_in(repo.path())
                .args(LOC_COLS)
                .args(["--git-ignore", "ignored_dir"])
        ),
        expected
    );

    // Running from inside the ignored directory itself.
    assert_eq!(
        success_stdout(
            lez_in(&repo.path().join("ignored_dir"))
                .args(LOC_COLS)
                .arg("--git-ignore")
        ),
        expected
    );

    let code_out = success_stdout(lez_in(repo.path()).args(["--code=lines", "ignored_dir"]));
    assert!(
        code_out.contains("Rust          2      4     4"),
        "expected 2 files / 4 code lines for explicit ignored_dir:\n{code_out}"
    );
}

#[test]
fn lone_star_allowlist_gitignore_does_not_drop_repo_root() {
    require_git();
    let repo = TempGitRepo::new("loc_lone_star");
    repo.create_file(".gitignore", b"*\n!*.rs\n");
    repo.create_file("keep.rs", b"fn keep() {}\n");
    repo.create_file("drop.py", b"print(1)\nprint(2)\nprint(3)\n");

    assert_eq!(
        success_stdout(
            lez_in(repo.path())
                .args(LOC_COLS)
                .args(["--git-ignore", "."])
        ),
        "Rust 1 100.0% keep.rs\n"
    );

    let code_out = success_stdout(lez_in(repo.path()).args(["--code=lines", "."]));
    assert!(
        code_out.contains("Rust          1      1     1"),
        "expected Rust keep.rs in --code output:\n{code_out}"
    );
    assert!(
        !code_out.contains("Python"),
        "drop.py should stay gitignored in --code output:\n{code_out}"
    );
}

#[test]
fn tracked_files_matching_gitignore_are_counted_in_loc_and_code() {
    require_git();
    let repo = TempGitRepo::new("loc_tracked_ignored");
    repo.create_file(".gitignore", b"tracked.rs\nignored_dir/\n");
    repo.create_file("a.rs", b"fn a() {}\n");
    repo.create_file("tracked.rs", &nine_rust_lines());
    repo.create_file("ignored_dir/kept.rs", b"fn k1() {}\nfn k2() {}\n");
    repo.create_file("ignored_dir/untracked.rs", &nine_rust_lines());
    repo.git(&["add", "-f", "a.rs", "tracked.rs", "ignored_dir/kept.rs"]);
    repo.git(&["commit", "-m", "track force-added files"]);

    // Total tracked code = 1 (a.rs) + 9 (tracked.rs) + 2 (ignored_dir/kept.rs) = 12 lines.
    // ignored_dir/untracked.rs (9 lines) stays excluded.
    let index_path = repo.path().join(".git/index");
    let index_before = std::fs::read(&index_path).expect("read .git/index before");

    let listing = success_stdout(
        lez_in(repo.path())
            .args(LOC_COLS)
            .args(["--git-ignore", "."]),
    );
    assert_eq!(
        listing,
        "Rust 1  8.3% a.rs\n-    -     - ignored_dir\nRust 9 75.0% tracked.rs\n"
    );

    // Tree view lists `ignored_dir/kept.rs` (16.7%) and hides `untracked.rs`.
    let tree_listing =
        success_stdout(
            lez_in(repo.path())
                .args(LOC_COLS)
                .args(["-T", "--git-ignore", "."]),
        );
    assert_eq!(
        tree_listing,
        "-    -     - .\nRust 1  8.3% ├── a.rs\n-    -     - ├── ignored_dir\nRust 2 16.7% │   └── kept.rs\nRust 9 75.0% └── tracked.rs\n"
    );

    // Listing `ignored_dir` directly still hides `untracked.rs` because the
    // directory itself holds a tracked file and is therefore not ignored.
    assert_eq!(
        success_stdout(
            lez_in(repo.path())
                .args(LOC_COLS)
                .args(["--git-ignore", "ignored_dir"])
        ),
        "Rust 2 100.0% kept.rs\n"
    );

    let code_out = success_stdout(lez_in(repo.path()).args(["--code=lines", "."]));
    assert!(
        code_out.contains("Rust          3     12    12"),
        "expected 3 tracked Rust files (12 lines) in --code output:\n{code_out}"
    );

    // Inspecting `--loc` and `--code` must stay strictly read-only.
    let index_after = std::fs::read(&index_path).expect("read .git/index after");
    assert_eq!(index_before, index_after, ".git/index must not be mutated");
}

#[cfg(unix)]
#[test]
fn symlink_directory_aligns_gitignore_with_listing() {
    require_git();

    // Case 1: `.gitignore` matches the symlink path (`alias/drop.rs`).
    // Git status resolves the parent directory symlink (`reorient`), so
    // `alias/drop.rs` resolves to `real/drop.rs` and stays visible in listings;
    // LOC and `--code` must resolve the same way rather than reporting 900.0%.
    let repo_alias = TempGitRepo::new("loc_symlink_dir_alias_rule");
    repo_alias.create_file(".gitignore", b"alias/drop.rs\n");
    repo_alias.create_file("real/a.rs", b"fn a() {}\n");
    repo_alias.create_file("real/drop.rs", &nine_rust_lines());
    std::os::unix::fs::symlink("real", repo_alias.path().join("alias"))
        .expect("create symlink directory");

    assert_eq!(
        success_stdout(
            lez_in(repo_alias.path())
                .args(LOC_COLS)
                .args(["--git-ignore", "alias"])
        ),
        "Rust 1 10.0% a.rs\nRust 9 90.0% drop.rs\n"
    );
    let json_alias = success_stdout(lez_in(repo_alias.path()).args(LOC_COLS).args([
        "--json",
        "--git-ignore",
        "alias",
    ]));
    let parsed_alias: serde_json::Value = serde_json::from_str(&json_alias).expect("valid JSON");
    assert_eq!(parsed_alias["a.rs"]["Code %"], "10.0%");
    assert_eq!(parsed_alias["drop.rs"]["Code %"], "90.0%");

    let code_alias = success_stdout(lez_in(repo_alias.path()).args(["--code=lines", "alias"]));
    assert!(
        code_alias.contains("Rust          2     10    10"),
        "expected 2 files / 10 code lines under alias/drop.rs rule:\n{code_alias}"
    );

    // Case 2: `.gitignore` matches the real target path (`real/drop.rs`).
    // The listing hides `drop.rs`, so `a.rs` must be 100.0% (not 10.0%) and
    // `--code` must exclude `drop.rs`.
    let repo_real = TempGitRepo::new("loc_symlink_dir_real_rule");
    repo_real.create_file(".gitignore", b"real/drop.rs\n");
    repo_real.create_file("real/a.rs", b"fn a() {}\n");
    repo_real.create_file("real/drop.rs", &nine_rust_lines());
    std::os::unix::fs::symlink("real", repo_real.path().join("alias"))
        .expect("create symlink directory");

    assert_eq!(
        success_stdout(
            lez_in(repo_real.path())
                .args(LOC_COLS)
                .args(["--git-ignore", "alias"])
        ),
        "Rust 1 100.0% a.rs\n"
    );
    let json_real = success_stdout(lez_in(repo_real.path()).args(LOC_COLS).args([
        "--json",
        "--git-ignore",
        "alias",
    ]));
    let parsed_real: serde_json::Value = serde_json::from_str(&json_real).expect("valid JSON");
    assert_eq!(parsed_real["a.rs"]["Code %"], "100.0%");
    assert!(parsed_real.get("drop.rs").is_none());

    let code_real = success_stdout(lez_in(repo_real.path()).args(["--code=lines", "alias"]));
    assert!(
        code_real.contains("Rust          1      1     1"),
        "expected 1 file / 1 code line under real/drop.rs rule:\n{code_real}"
    );
}

#[test]
fn conflicted_file_matching_gitignore_is_counted_in_loc_and_code() {
    require_git();
    let repo = TempGitRepo::new("loc_conflicted_ignored");
    repo.create_file(".gitignore", b"conflict.rs\n");
    repo.create_file("a.rs", b"fn a() {}\n");
    repo.create_file("conflict.rs", b"fn base() {}\n");
    repo.git(&["add", "-f", ".gitignore", "a.rs", "conflict.rs"]);
    repo.git(&["commit", "-q", "-m", "base"]);

    repo.git(&["checkout", "-q", "-b", "theirs"]);
    repo.create_file("conflict.rs", b"fn theirs() {}\n");
    repo.git(&["commit", "-q", "-a", "-m", "theirs"]);

    repo.git(&["checkout", "-q", "main"]);
    repo.create_file("conflict.rs", b"fn ours() {}\n");
    repo.git(&["commit", "-q", "-a", "-m", "ours"]);

    let merge = repo.git_allow_failure(&["merge", "-q", "theirs"]);
    assert_eq!(merge.status.code(), Some(1), "merge should conflict");

    // `conflict.rs` has no stage-0 index entry (only conflict stages 1/2/3),
    // yet it is tracked and contains 5 lines (conflict markers + 2 fns).
    // Combined with `a.rs` (1 line), total is 6 lines -> 16.7% and 83.3%.
    assert_eq!(
        success_stdout(
            lez_in(repo.path())
                .args(LOC_COLS)
                .args(["--git-ignore", "."])
        ),
        "Rust 1 16.7% a.rs\nRust 5 83.3% conflict.rs\n"
    );

    let code_out = success_stdout(lez_in(repo.path()).args(["--code=lines", "."]));
    assert!(
        code_out.contains("Rust          2      6     6"),
        "expected 2 files / 6 code lines including conflicted file:\n{code_out}"
    );
}

#[cfg(unix)]
#[test]
fn ignored_alias_of_a_directory_with_a_tracked_child() {
    require_git();
    let repo = TempGitRepo::new("loc_ignored_alias_tracked_child");
    repo.create_file(".gitignore", b"*\n");
    repo.create_file("real/a.rs", b"fn a() {}\n");
    repo.create_file("real/drop.rs", &nine_rust_lines());
    repo.git(&["add", "-f", "real/a.rs"]);
    std::os::unix::fs::symlink("real", repo.path().join("alias")).expect("create directory link");

    for root in ["real", "alias"] {
        let out = success_stdout(
            lez_in(repo.path())
                .args(LOC_COLS)
                .args(["--git-ignore", root]),
        );
        assert_eq!(out, "Rust 1 100.0% a.rs\n", "listing of {root}");

        let grid = success_stdout(lez_in(repo.path()).args(LOC_COLS).args([
            "-G",
            "--width=110",
            "--git-ignore",
            root,
        ]));
        assert_eq!(grid, "Rust 1 100.0% a.rs\n", "grid listing of {root}");

        let json = success_stdout(lez_in(repo.path()).args(LOC_COLS).args([
            "--json",
            "--git-ignore",
            root,
        ]));
        let rows: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(rows["a.rs"]["Code %"], "100.0%");
        assert!(rows.get("drop.rs").is_none());
    }
}

#[cfg(unix)]
fn ignored_file_link(tag: &str) -> TempGitRepo {
    require_git();
    let repo = TempGitRepo::new(tag);
    repo.create_file(".gitignore", b"*.rs\n!a.rs\n");
    repo.create_file("a.rs", b"fn a() {}\n");
    repo.create_file("big.rs", &nine_rust_lines());
    std::os::unix::fs::symlink("big.rs", repo.path().join("link.rs")).expect("create file link");
    repo
}

#[cfg(unix)]
#[test]
fn explicit_ignored_file_link_contributes_only_when_dereferenced() {
    let repo = ignored_file_link("loc_ignored_link");

    // Details view without `-X`: `link.rs` is not dereferenced, so `a.rs` is 100.0%.
    assert_eq!(
        success_stdout(lez_in(repo.path()).args(LOC_COLS).args([
            "--git-ignore",
            "a.rs",
            "link.rs"
        ])),
        "Rust 1 100.0% a.rs\nRust -      - link.rs -> big.rs\n"
    );

    // Grid-details view without `-X`: same 100.0% share for `a.rs`.
    assert_eq!(
        success_stdout(lez_in(repo.path()).args(LOC_COLS).args([
            "-G",
            "--width=110",
            "--git-ignore",
            "a.rs",
            "link.rs",
        ])),
        "Rust 1 100.0% a.rs    Rust -      - link.rs\n"
    );

    let rows = |flags: &[&str]| {
        let json = success_stdout(lez_in(repo.path()).args(LOC_COLS).args(flags).args([
            "--json",
            "--git-ignore",
            "a.rs",
            "link.rs",
        ]));
        serde_json::from_str::<serde_json::Value>(&json).expect("valid JSON")
    };

    let followed = rows(&["-X"]);
    assert_eq!(followed["a.rs"]["Code %"], "10.0%");
    assert_eq!(followed["link.rs"]["Code %"], "90.0%");

    let plain = rows(&[]);
    assert_eq!(plain["link.rs"]["Target"], "big.rs");
    assert!(plain["link.rs"].get("Code").is_none());
    assert_eq!(plain["a.rs"]["Code %"], "100.0%");
}

#[cfg(unix)]
#[test]
fn code_no_symlinks_excludes_an_explicit_ignored_file_link() {
    let repo = ignored_file_link("code_ignored_link");
    let summary = |flags: &[&str]| {
        success_stdout(
            lez_in(repo.path())
                .args(["--code=lines", "--git-ignore"])
                .args(flags)
                .args(["a.rs", "link.rs"]),
        )
    };
    let plain = summary(&[]);
    assert!(
        plain.contains("Rust          1      1     1"),
        "without -X, explicit file link should not be counted:\n{plain}"
    );
    let followed = summary(&["-X"]);
    assert!(
        followed.contains("Rust          2     10    10"),
        "{followed}"
    );
    let excluded = summary(&["-X", "--no-symlinks"]);
    assert!(
        excluded.contains("Rust          1      1     1"),
        "{excluded}"
    );
}
