// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! `LS_COLORS` security indicators (`su`, `sg`, `tw`, `ow`, `st`) and their
//! isolation from `LEZ_COLORS` permission-column codes (`su`, `tw`).

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use crate::common::{TempTestDir, lez_in, success_stdout};

const LS_SECURITY: &str = "su=37;41:sg=30;43:tw=30;42:ow=34;42:st=37;44:*.txt=36";

#[test]
fn ls_colors_security_indicators_apply_and_explain_correctly() {
    let dir = TempTestDir::new("ls_colors_security");

    let tw_dir = dir.create_dir("d_tw");
    let ow_dir = dir.create_dir("d_ow");
    let st_dir = dir.create_dir("d_st");
    let su_file = dir.create_file("f_su.txt", b"x");
    let sg_file = dir.create_file("f_sg.txt", b"x");

    std::fs::set_permissions(&tw_dir, std::fs::Permissions::from_mode(0o1777)).expect("chmod tw");
    std::fs::set_permissions(&ow_dir, std::fs::Permissions::from_mode(0o0777)).expect("chmod ow");
    std::fs::set_permissions(&st_dir, std::fs::Permissions::from_mode(0o1755)).expect("chmod st");
    for (label, path, mode) in [("su", &su_file, 0o4755), ("sg", &sg_file, 0o2755)] {
        match std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)) {
            Ok(()) => {}
            // Nix's build sandbox blocks setuid/setgid via seccomp (EPERM);
            // normal CI test jobs (where CI is set) must still allow them.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                assert!(
                    std::env::var_os("CI").is_none(),
                    "CI refused {label} bit: {e}"
                );
            }
            Err(e) => panic!("chmod {label}: {e}"),
        }
    }

    let has_su = std::fs::metadata(&su_file)
        .expect("stat su")
        .permissions()
        .mode()
        & 0o4000
        != 0;
    let has_sg = std::fs::metadata(&sg_file)
        .expect("stat sg")
        .permissions()
        .mode()
        & 0o2000
        != 0;

    let colored = success_stdout(
        lez_in(dir.path())
            .env("LS_COLORS", LS_SECURITY)
            .env_remove("LEZ_COLORS")
            .env_remove("EZA_COLORS")
            .env_remove("EXA_COLORS")
            .env_remove("NO_COLOR")
            .args(["-1", "--color=always"]),
    );
    let line_for = |name: &str| {
        colored
            .lines()
            .find(|l| l.contains(name))
            .unwrap_or_else(|| panic!("missing line for {name} in:\n{colored}"))
    };
    assert!(
        line_for("d_tw").contains("\x1b[42;30m"),
        "d_tw: {:?}",
        line_for("d_tw")
    );
    assert!(
        line_for("d_ow").contains("\x1b[42;34m"),
        "d_ow: {:?}",
        line_for("d_ow")
    );
    assert!(
        line_for("d_st").contains("\x1b[44;37m"),
        "d_st: {:?}",
        line_for("d_st")
    );
    if has_su {
        // Must beat `*.txt=36` glob.
        assert!(
            line_for("f_su.txt").contains("\x1b[41;37m"),
            "f_su: {:?}",
            line_for("f_su.txt")
        );
    }
    if has_sg {
        assert!(
            line_for("f_sg.txt").contains("\x1b[43;30m"),
            "f_sg: {:?}",
            line_for("f_sg.txt")
        );
    }

    let explained = success_stdout(
        lez_in(dir.path())
            .env("LS_COLORS", LS_SECURITY)
            .env_remove("LEZ_COLORS")
            .env_remove("EZA_COLORS")
            .env_remove("EXA_COLORS")
            .env_remove("NO_COLOR")
            .arg("--explain"),
    );
    assert!(explained.contains("`tw`"), "explain:\n{explained}");
    assert!(explained.contains("`ow`"), "explain:\n{explained}");
    assert!(explained.contains("`st`"), "explain:\n{explained}");
    if has_su {
        assert!(explained.contains("`su`"), "explain:\n{explained}");
    }
    if has_sg {
        assert!(explained.contains("`sg`"), "explain:\n{explained}");
    }

    // LEZ_COLORS `su` and `tw` must still target the permissions column, not
    // overwrite LS_COLORS filename security indicators.
    let combined = success_stdout(
        lez_in(dir.path())
            .env("LS_COLORS", LS_SECURITY)
            .env("LEZ_COLORS", "su=35:tw=31")
            .env_remove("EZA_COLORS")
            .env_remove("EXA_COLORS")
            .env_remove("NO_COLOR")
            .args(["-1", "--color=always"]),
    );
    let combined_tw = combined.lines().find(|l| l.contains("d_tw")).expect("d_tw");
    assert!(
        combined_tw.contains("\x1b[42;30m"),
        "LEZ_COLORS clobbered tw: {combined_tw:?}"
    );
    if has_su {
        let combined_su = combined
            .lines()
            .find(|l| l.contains("f_su.txt"))
            .expect("f_su");
        assert!(
            combined_su.contains("\x1b[41;37m"),
            "LEZ_COLORS clobbered su: {combined_su:?}"
        );
    }
}
