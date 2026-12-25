// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Flags whose value is optional must be given that value with an equals
//! sign. Without that, clap treats the next word as the value, so a shell
//! glob such as `lez --color *.md` is rejected outright and
//! `lez -T --absolute /some/path` never gets its tree root. As with
//! `ls --color always`, a word after a bare flag is a path.

use crate::common::{TempTestDir, lez_in, success_stdout};

const HINT_PREFIX: &str = "lez: optional values require '='; did you mean ";

/// A file named like a flag's value, beside one that only shows up if the
/// whole directory gets listed.
fn fixture() -> TempTestDir {
    let dir = TempTestDir::new("optional_values");
    dir.create_file("always", b"");
    dir.create_file("bystander.txt", b"");
    dir
}

const FLAGS: [&str; 10] = [
    "--color",
    "--colour",
    "--color-scale",
    "--icons",
    "--hyperlink",
    "--quotes",
    "--classify",
    "-F",
    "--loc",
    "--absolute",
];

/// Each flag takes its default and leaves `always` to be listed, alone;
/// the defaults are all off in a pipe but `--absolute`'s.
#[test]
fn the_word_after_a_bare_flag_is_a_path() {
    let dir = fixture();
    for flag in FLAGS {
        let listed = success_stdout(lez_in(dir.path()).args(["-1", flag, "always"]));
        if flag == "--absolute" {
            #[cfg(unix)]
            assert_eq!(
                listed,
                format!(
                    "{}\n",
                    std::fs::canonicalize(dir.path())
                        .expect("canonicalize")
                        .join("always")
                        .display()
                )
            );
        } else {
            assert_eq!(listed, "always\n", "{flag}");
        }
    }
    // `--code` takes the word as a path too, and finds no code in it.
    assert_eq!(
        success_stdout(lez_in(dir.path()).args(["--code", "always"])),
        "No recognised source code found.\n"
    );
}

/// The shape a shell hands over after expanding `lez --color *.md`.
#[test]
fn a_glob_after_a_bare_flag_is_listed() {
    let dir = TempTestDir::new("optional_values_glob");
    dir.create_file("alpha.md", b"");
    dir.create_file("beta.md", b"");
    for flag in &FLAGS[..9] {
        assert_eq!(
            success_stdout(lez_in(dir.path()).args(["-1", flag, "alpha.md", "beta.md"])),
            "alpha.md\nbeta.md\n",
            "{flag}"
        );
    }
}

/// Upstream eza#995: `--absolute` used to swallow the tree root, so this
/// printed a usage error instead of a tree. The root is already absolute,
/// and `--absolute=on` resolves no links in it (macOS's temporary directory
/// sits behind one), so it is printed as given.
#[cfg(unix)]
#[test]
fn an_absolute_tree_takes_the_root_after_the_flag() {
    let dir = TempTestDir::new("optional_values_tree");
    dir.create_file("root/nested/leaf.txt", b"");
    let root = dir.path().join("root");
    let root = root.display();
    assert_eq!(
        success_stdout(
            lez_in(dir.path())
                .args(["-T", "--absolute"])
                .arg(dir.path().join("root"))
        ),
        format!("{root}\n└── {root}/nested\n    └── {root}/nested/leaf.txt\n")
    );
}

/// With the equals sign the value is the flag's.
#[test]
fn an_attached_value_is_the_flags() {
    let dir = fixture();
    let run = |args: &[&str]| success_stdout(lez_in(dir.path()).args(args));
    assert_eq!(run(&["-1", "--absolute=off", "always"]), "always\n");
    assert_eq!(run(&["-1", "--color=always", "always"]), "always\n");
    assert_eq!(
        run(&["-1", "--color=always", "bystander.txt"]),
        "\x1b[32mbystander.txt\x1b[0m\n"
    );
    assert_eq!(run(&["-1", "--quotes=always", "always"]), "'always'\n");
    #[cfg(unix)]
    assert_eq!(
        run(&["-1", "--absolute=on", "always"]),
        format!(
            "{}\n",
            std::fs::canonicalize(dir.path())
                .expect("canonicalize")
                .join("always")
                .display()
        )
    );
}

#[test]
fn missing_path_after_bare_optional_flag_suggests_equals_syntax() {
    let dir = TempTestDir::new("optional_values_hints");
    let cases = [
        ("-F", "always"),
        ("--classify", "auto"),
        ("--classify", "automatic"),
        ("--color", "never"),
        ("--colour", "always"),
        ("--color-scale", "age"),
        ("--color-scale", "age,size"),
        ("--colour-scale", "size"),
        ("--icons", "always"),
        ("--hyperlink", "auto"),
        ("--quotes", "never"),
        ("--absolute", "on"),
        ("--absolute", "yes"),
        ("--absolute", "follow"),
        ("--code", "lines"),
        ("--code", "percent"),
        ("--code", "both"),
        ("--loc", "lines"),
        ("--loc", "percent"),
        ("--loc", "both"),
        ("--probe-empty-dirs", "always"),
        ("--probe-empty-dirs", "never"),
    ];

    for (flag, value) in cases {
        let output = lez_in(dir.path())
            .args([flag, value])
            .output()
            .expect("run lez");
        assert_eq!(output.status.code(), Some(2), "{flag} {value}");
        assert!(output.stdout.is_empty(), "{flag} {value}");
        let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
        assert!(
            stderr.contains(&format!("\"{value}\":")),
            "{flag} {value}: {stderr:?}"
        );
        let expected_hint = format!("{HINT_PREFIX}'{flag}={value}'?");
        assert!(
            stderr.contains(&expected_hint),
            "{flag} {value}: expected {expected_hint:?} in {stderr:?}"
        );
    }
}

#[test]
fn missing_path_after_short_cluster_suggests_valid_equals_syntax() {
    let dir = TempTestDir::new("optional_values_cluster_hints");

    let cluster = lez_in(dir.path())
        .args(["-lF", "always"])
        .output()
        .expect("run -lF always");
    assert_eq!(cluster.status.code(), Some(2));
    assert!(cluster.stdout.is_empty());
    let stderr = String::from_utf8(cluster.stderr).expect("utf8 stderr");
    assert!(
        stderr.contains(&format!("{HINT_PREFIX}'-lF=always'?")),
        "{stderr:?}"
    );

    // `normalize_args` splits `-ltF` into `-l`, `--sort=age`, `-F`, so the
    // hint names `-F=always` rather than an invalid `-ltF=always`.
    let split_cluster = lez_in(dir.path())
        .args(["-ltF", "always"])
        .output()
        .expect("run -ltF always");
    assert_eq!(split_cluster.status.code(), Some(2));
    assert!(split_cluster.stdout.is_empty());
    let stderr = String::from_utf8(split_cluster.stderr).expect("utf8 stderr");
    assert!(
        stderr.contains(&format!("{HINT_PREFIX}'-F=always'?")),
        "{stderr:?}"
    );

    // Confirm both suggested forms are accepted when listing an existing file.
    dir.create_file("sample.txt", b"ok");
    let _ = success_stdout(lez_in(dir.path()).args(["-lF=always", "sample.txt"]));
    let _ = success_stdout(lez_in(dir.path()).args(["-lt", "-F=always", "sample.txt"]));
}

#[test]
fn hint_preserves_stdout_for_mixed_and_json_listings() {
    let dir = TempTestDir::new("optional_values_mixed_hint");
    dir.create_file("bystander.txt", b"");

    let mixed = lez_in(dir.path())
        .args(["-1", "-F", "always", "bystander.txt"])
        .output()
        .expect("run mixed");
    assert_eq!(mixed.status.code(), Some(2));
    assert_eq!(String::from_utf8(mixed.stdout).unwrap(), "bystander.txt\n");
    let stderr = String::from_utf8(mixed.stderr).unwrap();
    assert!(stderr.contains("\"always\":"), "{stderr:?}");
    assert!(
        stderr.contains(&format!("{HINT_PREFIX}'-F=always'?")),
        "{stderr:?}"
    );

    let json = lez_in(dir.path())
        .args(["--json", "-F", "always"])
        .output()
        .expect("run json");
    assert_eq!(json.status.code(), Some(2));
    let parsed: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("stdout must remain valid JSON");
    assert!(parsed.is_object() || parsed.is_array(), "{parsed}");
    let stderr = String::from_utf8(json.stderr).unwrap();
    assert!(
        stderr.contains(&format!("{HINT_PREFIX}'-F=always'?")),
        "{stderr:?}"
    );
}

#[test]
fn no_hint_when_ambiguous_or_not_matching_optional_value() {
    let dir = TempTestDir::new("optional_values_no_hint");

    let negative_cases: &[&[&str]] = &[
        &["-F", "--", "always"],
        &["-F=auto", "always"],
        &["-F", "nonexistent"],
        &["--code", "always"],
        &["--color-scale", "always"],
        &["--color-scale", "age,"],
        &["--color-scale", ",size"],
        &["-IF", "always"],
        &["-Fl", "always"],
        &["-l", "always"],
    ];

    for args in negative_cases {
        let output = lez_in(dir.path()).args(*args).output().expect("run lez");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
        assert!(
            !stderr.contains("did you mean") && !stderr.contains("optional values require '='"),
            "{args:?}: unexpected hint in {stderr:?}"
        );
    }

    // Stdin paths must never inherit hints from unrelated CLI flags.
    let mut cmd = lez_in(dir.path());
    cmd.args(["-F", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("spawn lez");
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"always\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait lez");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    assert!(
        !stderr.contains("did you mean") && !stderr.contains("optional values require '='"),
        "stdin: unexpected hint in {stderr:?}"
    );

    // An existing file named `always` succeeds silently with no stderr.
    dir.create_file("always", b"");
    let existing = lez_in(dir.path())
        .args(["-1", "-F", "always"])
        .output()
        .expect("run existing");
    assert_eq!(existing.status.code(), Some(0));
    assert_eq!(String::from_utf8(existing.stdout).unwrap(), "always\n");
    assert!(existing.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn no_hint_for_broken_symlink_named_like_optional_value() {
    let dir = TempTestDir::new("optional_values_broken_link");
    std::os::unix::fs::symlink("missing_target", dir.path().join("always")).expect("symlink");

    let output = lez_in(dir.path())
        .args(["-XF", "always"])
        .output()
        .expect("run -XF always");
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    assert!(
        !stderr.contains("did you mean") && !stderr.contains("optional values require '='"),
        "broken symlink: unexpected hint in {stderr:?}"
    );
}
