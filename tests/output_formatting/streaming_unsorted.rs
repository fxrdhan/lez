// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Parity checks between the `O(1)` streaming fast path (`-1 --sort=none` with
//! plain output) and the buffered sorted path (`-1`).

use crate::common::{TempTestDir, lez_in, success_stdout};

fn sorted_lines(output: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = output.lines().collect();
    lines.sort_unstable();
    lines
}

#[test]
fn streaming_unsorted_lines_matches_buffered_entry_sets() {
    let dir = TempTestDir::new("stream_unsorted");
    dir.create_file("alpha.txt", b"a");
    dir.create_file("beta.log", b"b");
    dir.create_file("gamma.rs", b"c");
    dir.create_file(".hidden", b"h");
    dir.create_dir("subdir");

    for flags in [
        &[][..],
        &["-a"],
        &["-D"],
        &["-f"],
        &["-I", "*.log"],
        &["-a", "-I", "*.rs"],
    ] {
        let streamed = success_stdout(
            lez_in(dir.path())
                .args(["-1", "--sort=none", "--color=never"])
                .args(flags),
        );
        let buffered = success_stdout(lez_in(dir.path()).args(["-1", "--color=never"]).args(flags));
        assert_eq!(
            sorted_lines(&streamed),
            sorted_lines(&buffered),
            "mismatch for flags {flags:?}"
        );
    }
}
