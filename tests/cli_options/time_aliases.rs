// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! `-t` selects a timestamp in `-lt acc` and sorts newest first in `-lt`.
//! Use different access and modification times so a successful listing
//! with the wrong timestamp also fails the test.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::common::{TempTestDir, lez_in, success_stdout};

/// 2020-01-01 12:00 and 2021-06-01 12:00 UTC.
const JAN_2020: u64 = 1_577_880_000;
const JUN_2021: u64 = 1_622_548_800;

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn set_times(path: &std::path::Path, modified: SystemTime, accessed: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|file| {
            file.set_times(
                std::fs::FileTimes::new()
                    .set_modified(modified)
                    .set_accessed(accessed),
            )
        })
        .expect("set the file times");
}

fn rows(dir: &TempTestDir, args: &[&str]) -> String {
    dated_listing(dir, &[&["-l"][..], args].concat())
}

fn dated_listing(dir: &TempTestDir, args: &[&str]) -> String {
    success_stdout(
        lez_in(dir.path())
            .env("TZ", "UTC")
            .args([
                "--no-extended",
                "--no-permissions",
                "--no-filesize",
                "--no-user",
                "--time-style=long-iso",
            ])
            .args(args),
    )
}

#[test]
fn a_spaced_time_field_works_at_the_end_of_a_short_flag_group() {
    let dir = TempTestDir::new("time_spaced");
    let file = dir.create_file("foo", b"x");
    set_times(&file, at(JAN_2020), at(JUN_2021));
    for args in [
        &["-lt", "acc"][..],
        &["-lt", "accessed"],
        &["-l", "-t", "acc"],
        &["--long", "-t", "acc"],
        &["-lat", "acc", "foo"],
        &["-lFt", "acc", "foo"],
        &["-t", "acc", "-l", "foo"],
        &["-lt=acc"],
        &["-ltacc"],
        &["-l", "--time", "acc"],
    ] {
        assert_eq!(
            dated_listing(&dir, args),
            "2021-06-01 12:00 foo\n",
            "{args:?}"
        );
    }

    for field in ["m", "mod", "modified", "ch", "changed", "cr", "created"] {
        assert_eq!(
            dated_listing(&dir, &["-lt", field, "foo"]),
            rows(&dir, &["--time", field, "foo"]),
            "{field}"
        );
    }
}

#[test]
fn only_an_explicit_long_view_can_take_a_separate_field() {
    let dir = TempTestDir::new("time_layout");
    dir.create_file("-l", b"x");
    for (args, missing) in [
        (&["-t", "acc"][..], "acc"),
        (&["-t", "accessed"], "accessed"),
        (&["-1t", "acc"], "acc"),
        (&["-1t", "accessed"], "accessed"),
        (&["-lt", "acc", "-1"], "acc"),
        (&["-lt", "accessed", "-1"], "accessed"),
        (&["-slex", "-t", "acc"], "acc"),
        (&["-t", "acc", "--", "-l"], "acc"),
        (&["-lt", "--", "acc"], "acc"),
        (&["-lt", "--", "accessed"], "accessed"),
    ] {
        let out = lez_in(dir.path()).args(args).output().expect("run lez");
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(&format!("\"{missing}\"")),
            "{args:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_dangling_link_named_like_an_alias_is_still_a_path() {
    let dir = TempTestDir::new("time_link");
    dir.create_file("other", b"x");
    std::os::unix::fs::symlink("missing", dir.path().join("acc")).expect("create symlink");
    assert_eq!(
        dated_listing(&dir, &["-lt", "acc", "--no-time", "--no-symlink-targets"]),
        "acc\n"
    );
}

#[test]
fn an_existing_field_name_is_a_path_even_in_a_list_of_paths() {
    let dir = TempTestDir::new("time_alias_paths");
    let file = dir.create_file("foo", b"x");
    set_times(&file, at(JAN_2020), at(JUN_2021));
    for name in [
        "acc", "accessed", "mod", "m", "modified", "ch", "changed", "cr", "created",
    ] {
        let entry = dir.create_file(name, b"x");
        set_times(&entry, at(JUN_2021), at(JAN_2020));
        let first = format!("2021-06-01 12:00 {name}\n");
        assert_eq!(dated_listing(&dir, &["-lt", name]), first);
        assert_eq!(dated_listing(&dir, &["-l", "-t", name]), first);
        let both = format!("{first}2020-01-01 12:00 foo\n");
        for args in [
            &["-lt", name, "foo"][..],
            &["-lt", "foo", name],
            &["-l", "-t", name, "foo"],
            &["-l", "foo", "-t", name],
        ] {
            assert_eq!(dated_listing(&dir, args), both, "{args:?}");
        }
    }
    for args in [
        &["-lt=acc", "foo"][..],
        &["-lt=accessed", "foo"],
        &["-l", "-t=accessed", "foo"],
        &["-l", "--time", "acc", "foo"],
        &["-l", "--time", "accessed", "foo"],
    ] {
        assert_eq!(
            dated_listing(&dir, args),
            "2021-06-01 12:00 foo\n",
            "{args:?}"
        );
    }
}

#[test]
fn every_spelling_of_a_time_field_shows_it() {
    let dir = TempTestDir::new("time_aliases");
    let file = dir.create_file("file.txt", b"x");
    set_times(&file, at(JAN_2020), at(JUN_2021));
    let modified = "2020-01-01 12:00 file.txt\n";
    let accessed = "2021-06-01 12:00 file.txt\n";
    for (spelling, expected) in [
        (&[][..], modified),
        (&["--time=modified"], modified),
        (&["--time=mod"], modified),
        (&["--time=m"], modified),
        (&["-t=m"], modified),
        (&["-t=mod"], modified),
        (&["-tmodified"], modified),
        (&["-tmod"], modified),
        (&["-tm"], modified),
        (&["-t", "modified"], modified),
        (&["--time=accessed"], accessed),
        (&["--time=acc"], accessed),
        (&["-tacc"], accessed),
        (&["-t", "accessed"], accessed),
        (&["-u"], accessed),
    ] {
        assert_eq!(
            rows(&dir, &[spelling, &["file.txt"]].concat()),
            expected,
            "{spelling:?}"
        );
    }
}

/// An existing file or directory named like a time field (short or full) is
/// treated as a path rather than silently dropped from a listing.
#[test]
fn a_file_named_like_a_time_field() {
    let dir = TempTestDir::new("time_named");
    for name in ["mod", "modified", "other_file.txt"] {
        dir.create_file(name, b"x");
    }
    let modified = dir.path().join("modified");
    set_times(&modified, at(JUN_2021), at(JAN_2020));
    let other = dir.path().join("other_file.txt");
    set_times(&other, at(JAN_2020), at(JUN_2021));
    let run = |args: &[&str]| success_stdout(lez_in(dir.path()).args(args));
    assert_eq!(run(&["-1", "-t", "mod"]), "mod\n");
    assert_eq!(run(&["-1", "-t", "modified"]), "modified\n");
    assert_eq!(run(&["-t", "mod"]), "mod\n");
    assert_eq!(
        rows(&dir, &["-t", "modified", "other_file.txt"]),
        "2021-06-01 12:00 modified\n2020-01-01 12:00 other_file.txt\n"
    );
    assert_eq!(run(&["-t", "modified"]), "modified\n");
    let accessed = dir.create_file("accessed", b"x");
    set_times(&accessed, at(JUN_2021), at(JAN_2020));
    for args in [
        ["-t", "accessed", "other_file.txt"],
        ["other_file.txt", "-t", "accessed"],
    ] {
        assert_eq!(
            rows(&dir, &args),
            "2021-06-01 12:00 accessed\n2020-01-01 12:00 other_file.txt\n"
        );
    }
    // Option values on either side are not additional paths.
    for args in [
        ["-s", "name", "-t", "accessed"],
        ["-t", "accessed", "--sort", "name"],
    ] {
        assert_eq!(rows(&dir, &args), "2021-06-01 12:00 accessed\n");
    }
    assert_eq!(
        dated_listing(&dir, &["-lt", "accessed", "other_file.txt"]),
        "2021-06-01 12:00 accessed\n2020-01-01 12:00 other_file.txt\n"
    );

    let mod_dir = TempTestDir::new("time_named_dir");
    mod_dir.create_dir("modified");
    let older = mod_dir.create_file("modified/a_old.txt", b"x");
    let newer = mod_dir.create_file("modified/z_new.txt", b"x");
    set_times(&older, at(JAN_2020), at(JUN_2021));
    set_times(&newer, at(JUN_2021), at(JAN_2020));
    assert_eq!(
        rows(&mod_dir, &["-t", "modified"]),
        "2021-06-01 12:00 z_new.txt\n2020-01-01 12:00 a_old.txt\n"
    );
    assert_eq!(
        rows(&mod_dir, &["-t", "modified", "-r"]),
        "2020-01-01 12:00 a_old.txt\n2021-06-01 12:00 z_new.txt\n"
    );
    // When no file/dir named `accessed` exists, `-l -t accessed` still selects
    // the accessed timestamp field for the current directory.
    let acc_dir = TempTestDir::new("time_accessed_field");
    let f = acc_dir.create_file("only.txt", b"x");
    set_times(&f, at(JAN_2020), at(JUN_2021));
    assert_eq!(
        rows(&acc_dir, &["-t", "accessed"]),
        "2021-06-01 12:00 only.txt\n"
    );

    let missing = lez_in(dir.path())
        .args(["-1", "-t", "does_not_exist_mod"])
        .output()
        .expect("run lez");
    assert_eq!(missing.status.code(), Some(2));
    assert!(missing.stdout.is_empty());
    let error = std::fs::metadata(dir.path().join("does_not_exist_mod")).expect_err("missing");
    assert_eq!(
        String::from_utf8_lossy(&missing.stderr),
        format!("\"does_not_exist_mod\": {error}\n")
    );
}

/// On its own, and clustered as in `-ltr` or `-ta`, `-t` sorts by
/// modification time, newest first, in every view.
#[test]
fn a_bare_t_sorts_newest_first() {
    let dir = TempTestDir::new("time_sort");
    let older = dir.create_file("a_older.txt", b"x");
    let newer = dir.create_file("z_newer.txt", b"x");
    dir.create_file(".hidden", b"x");
    set_times(&older, at(JAN_2020), at(JAN_2020));
    set_times(&newer, at(JUN_2021), at(JUN_2021));
    set_times(&dir.path().join(".hidden"), at(JAN_2020 - 60), at(JAN_2020));
    let run = |args: &[&str]| success_stdout(lez_in(dir.path()).args(args));
    assert_eq!(run(&["-t"]), "z_newer.txt\na_older.txt\n");
    assert_eq!(run(&["-t", "-r"]), "a_older.txt\nz_newer.txt\n");
    assert_eq!(run(&["-T", "-t"]), ".\n├── z_newer.txt\n└── a_older.txt\n");
    assert_eq!(run(&["-1", "-ta"]), "z_newer.txt\na_older.txt\n.hidden\n");
    assert_eq!(
        rows(&dir, &["-tr"]),
        "2020-01-01 12:00 a_older.txt\n2021-06-01 12:00 z_newer.txt\n"
    );
}
