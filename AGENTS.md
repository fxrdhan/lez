<!--
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-License-Identifier: EUPL-1.2
-->

# Working on `lez`

`lez` is a Rust replacement for `ls`. It descends from `eza` and Benjamin Sago's `exa`.
Keep listings read-only. A successful exit can still hide a lost path, a wrong timestamp or
a write to the user's Git index.

[Verifying claims](#verifying-claims) · [Architecture](#architecture) · [High-risk areas](#high-risk-areas) ·
[Adding a flag](#a-cli-flag) · [Testing](#testing) · [PRs](#branches-commits-and-prs)

## Before you edit

- Check `git status --short --branch`, the staged and unstaged diffs, and the base of the current
  branch. Keep other people's work intact. Start new work from `dev` and target `dev` in PRs.
  Only releases go to `main`. The maintainer merges PRs.
- Read the request, the relevant docs, the code that makes the decision and the tests that
  exercise it. Identify the behavior to change and a nearby case that must keep working.
  Treat suggested patches, issue comments and prior agent reports as hypotheses.
- For a review, read the whole diff from the merge base, plus any uncommitted changes in scope.
  Follow changed defaults and shared helpers to their callers. Report each finding with a
  location, reproducer and user-visible consequence. Separate verified bugs, open design
  choices and gaps in test coverage.

## Verifying claims

Verify each technical claim before making it. For behavior, check both the running program
and the code responsible. For intent, check the original decision and compatibility promises.
Use the steps below for bug reports and fixes.

1. **Reproduce the report.** Build this checkout with `cargo build --locked`. Run the resulting
   binary (normally `target/debug/lez`) by absolute path from a disposable fixture. Record the
   revision, features, exact arguments, fixture and relevant settings. Note whether stdin
   and stdout are terminals. Capture stdout, stderr and exit status separately.
2. **Establish what changed.** For a release report, compare the reported tag and current code
   with the same fixture. Give each worktree its own `CARGO_TARGET_DIR`. Check `git rev-parse HEAD`
   and the binary's `--version` in each. Several commits can share a version. Trace the deciding
   line with `git log -p` and check `git tag --contains <commit>`. To name the first bad release,
   verify both sides of that release boundary. Otherwise report only the versions tested.
3. **Test the explanation.** Trace the input through parsing, option selection and the code that
   uses it. For a compound condition, vary one input at a time to make each relevant branch
   change the result. Try a case that would disprove your explanation. If you cannot reproduce
   the report, narrow down the differences before changing behavior.
4. **Prove the fix.** Add a regression test, run it on the old code and check that it fails for
   the reported reason. Run it again after the fix, together with the nearby case and the
   original command. Assert the actual entries, values, order where promised, diagnostics and
   exit status. Check that the test runner selected the test and the fixture exercised it.
   Never weaken an assertion or skip a failing case just to get a green run.
5. **Report the evidence.** Quote the decisive output or before/after difference. Give the
   versions and platforms tested. State any remaining uncertainty alongside the claim.
   Apply this to docs, commits, reviews and issue replies too. Derive counts from the data
   with a script or `rg -c`. Keep private paths, account details and credentials out of reports.

### When an argument is also a filename

Create regular files `acc`, `foo` and `always` in an isolated directory. Give `foo` access and
modification times in different years so the difference shows up in the default long view.
The extra file catches accidental listings of the whole directory.

| Command | What the test must observe |
|---|---|
| `lez -lt acc foo` | Exactly `acc` and `foo` appear. The timestamp on `foo` is its modification time. |
| `lez -lt=acc foo` | Only `foo` appears, with its access time. |
| `lez -lt -- acc foo` | Exactly `acc` and `foo` appear. Both words after `--` are paths. |

All three should exit `0`. Checking only that `foo` appears would let the first command swallow
`acc`. Also test the case where the colliding file is absent. Check each flag's own rules.
For example, `-F always` treats `always` as a path and `-F=always` supplies a value.
See [time aliases](tests/cli_options/time_aliases.rs) and [optional values](tests/cli_options/optional_values.rs).

## Architecture

Follow one input all the way to the output. The same option can reach several renderers.

| Start here | Responsibility |
|---|---|
| [Main](src/main.rs) and [app](src/app/mod.rs) | Keep startup, live OS adapters and process exits in `main`. `App` coordinates input paths, Git discovery, listing, streaming and output. |
| [Parser](src/options/parser.rs) and [options](src/options/mod.rs) | `normalize_args` runs before clap. `Options::deduce` loads config and builds typed options. |
| [View](src/options/view.rs) and [directory action](src/options/dir_action.rs) | Trace `Mode::deduce` and `DirAction::deduce` together for layouts, strict mode, trees and recursion. |
| [Filesystem](src/fs/) | `dir.rs` reads entries, `file.rs` loads metadata lazily, `filter.rs` filters and sorts, `traversal.rs` defines descent policy. Check `recursive_size.rs` for totals. |
| [Classification](src/info/), [theme](src/theme/) and [output](src/output/) | File types, colours, icons, escaping, columns and rendering. Check the separate [JSON](src/output/json.rs) and [line counting](src/loc/) paths. |

Follow [ADR-0001](docs/adr/0001-layered-architecture-and-boundaries.md) and the
[boundary tests](tests/architecture/boundaries.rs). Keep clap in `main` and `options`.
Pass environment, time and output streams to the library through existing adapters.
Keep `fs` and `loc` independent. Document every unsafe block with a specific `// SAFETY:`
justification, including platform-gated code. Preserve the boundary tests and their limits.

## High-risk areas

Use the checks that match the behavior you touch, including indirect callers.

### Arguments and configuration

- Test short clusters, separate flags, attached and spaced values, `=`, aliases, `--` and
  paths on both sides of the option. Include a second path, a flag that takes its own value,
  and a real file, directory or dangling link named like a value. Keep paths as `OsStr` or
  `OsString`. Check invalid input and both orders of conflicting flags with and without `LEZ_STRICT`.
- Trace file discovery in [`FileConfig::load_merged`](src/options/file_config.rs) and then
  the resolution of each setting. An explicit `--config` bypasses automatic file discovery.
  Test competing CLI, environment, trusted local and global settings where supported.
  Remove the winning setting to prove the fallback. Include `--no-config`.
- Keep modifiers passive. Compare the default, the modifier alone, its parent alone and
  both together. For example, `-l --smart-group` must leave the group column off by default.
  Add `-g` and check the column's contents too.

### Files, traversal and performance

- A path can exist even if following it fails. Use `symlink_metadata` when the link itself
  matters. Distinguish `NotFound`, permission errors and link loops. Mix valid and missing
  inputs and check that valid entries survive. Never panic or unwrap user input or runtime I/O.
  Route option errors through [`OptionsError`](src/options/error.rs). Check [exit codes](src/exits.rs)
  for success (`0`), runtime errors (`1`), missing paths (`2`), bad options (`3`) and denied access (`13`).
- Check cycles, `--level`, ignored subtrees and `--one-file-system` with multiple roots.
  Put a distinct file beyond each boundary so accidental descent shows up in the result.
  Check which directories were opened as well as what was printed. Compare tree, recursive
  listings, JSON, totals and code counts wherever they share a traversal rule.
- Treat local config, archives and scanned files as untrusted. Test opt-in, ownership,
  permissions and symlinks for config, plus malformed inputs and sizes around each limit.
  For Git changes, keep `update_index(false)` on [status queries](src/fs/feature/git.rs).
  Compare the index bytes and mtime before and after listing a disposable repository.
- Profile before optimizing. Keep the build profile, fixture, flags, colour settings and
  filesystem the same across runs. Check the plain listing too. Resolve from memory first and
  keep metadata, xattrs, directory probes, Git and time zone work lazy. On Linux run
  `bash devtools/syscall-budget.sh target/debug/lez` with `strace`. Report syscall counts
  and elapsed time separately. Only claim a FUSE, remote or automount result if measured there.

### Output and portability

- Compare affected layouts on the same fixture. Check lines, grid, long, long grid, tree
  and `--explain` where relevant. Compare a terminal with a pipe for automatic behavior.
  Exercise names with whitespace, quotes, newlines, control and bidi characters.
  Prevent terminal escapes from untrusted text.
- Parse `--json` and assert the [document shape and fields](man/lez.1.md#json-output),
  including duplicate basenames and missing fields. Keep terminal styling, truncation and
  display-only glyphs out of the data. For `--zero`, compare raw, unquoted names byte for
  byte with a NUL after every entry. On Unix include non-UTF-8 names where supported.
- Use `Path` and `PathBuf`. Check platform-specific branches, including Windows drive
  prefixes, Unix permissions, macOS attributes, iOS feature gates and FreeBSD APIs.
  For Linux account and locale changes compare glibc and musl. Report cross-compilation
  and tests run on the target separately.

## How to add things

### A CLI flag

1. Define it in [the parser](src/options/parser.rs). Specify bare, explicit, invalid and
   conflicting forms. Check argument normalization, aliases and any `overrides_with` pairs.
2. Resolve it in `src/options/` and pass the typed setting to its consumers. Check whether
   similar flags have a persistent setting. For config support update `src/options/file_config.rs`,
   [the sample](docs/config.example.toml) and [configuration docs](docs/CONFIGURATION.md).
3. Keep `--help`, [the option list](docs/OPTIONS.md) and [the manual](man/lez.1.md) consistent.
   Show how to pass a value and how to force a path when ambiguous. Update the README for
   notable features.
4. Update the bash, zsh, fish, nushell and PowerShell scripts in [completions](completions/).
   Regenerate each `eza` copy from its `lez` file with `sed 's/lez/eza/g'`. For `require_equals`,
   complete after `=` and leave those flags undeclared in nushell. Check the
   [shell tests](tests/cli_options/shell_completions.rs).
5. Update [powertest.yaml](powertest.yaml). Put equals-only values in the key, e.g.
   `--color=always` without a `values:` list. Add integration tests under the matching
   `tests/<domain>/` and register new modules in `tests/<domain>_tests.rs`.

### An environment variable

Declare it in [vars.rs](src/options/vars.rs). Update `MockVars` and its `get` and `set` arms.
Check supported fallbacks in order (`LEZ_*`, `EZA_*`, `EXA_*`, generic). Test unset, empty,
invalid and competing values. Document the supported names and precedence in
[configuration](docs/CONFIGURATION.md) and the manual.

### An icon or a LOC language

- Check the glyph against the intended font. Update `FILENAME_ICONS` or `EXTENSION_ICONS`
  in [icons.rs](src/output/icons.rs) and test the winning rule and the fallback.
- Add language rules in [src/loc/mod.rs](src/loc/mod.rs) and a [fixture](tests/itest-loc/)
  with known code, comment and blank line counts.

## Testing

Use `cargo-nextest` 0.9.128, pinned in [CI](.github/workflows/ci.yml). It runs tests across
binaries in parallel. Run doctests separately. Check `rustc --version` before reporting an
MSRV result. Rust 1.90 and edition 2024 are in [Cargo.toml](Cargo.toml). Keep the MSRV in
sync with [rust-toolchain.toml](rust-toolchain.toml) and CI.

- Use [`TempTestDir`, `lez_cmd` and `lez_in`](tests/common/mod.rs) to isolate CLI tests.
  Set `TZ=UTC` for fixed timestamps. Control relative time, locale and width when relevant.
  Avoid hard-coded owners, case sensitivity and assumptions about permission checks.
- On macOS, `com.apple.provenance` can add `@` to long listings. Use `--no-extended`
  for unrelated tests. Follow [the test guide](TESTING.md#your-test-reads-a-long-view)
  for xattr tests. If `syspolicyd` stalls fresh binaries, check Developer Tools access.
- For a focused run, use the runner and test name, e.g.
  `cargo nextest run --locked --test cli_options_tests time_aliases`. Use
  `cargo nextest run --locked --test architecture_tests` when changing module boundaries.

### Before submitting

Run the following checks before pushing a PR. `just test` also runs the workspace and doc
tests. Check [ci.yml](.github/workflows/ci.yml) for additional jobs and path filters.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --features git,inspect-archives -- -D warnings
RUSTDOCFLAGS="--deny warnings" cargo doc --locked --no-deps --features git,inspect-archives
cargo nextest run --workspace --locked
cargo test --locked --doc
```

Check the builds that turn off one or both default features. CI treats warnings as errors.

```sh
for features in "" git inspect-archives
do
    RUSTFLAGS="--deny warnings" cargo check --locked --all-targets \
        --no-default-features --features "$features" || exit 1
done
```

- For optional behavior, run the [feature-disabled CLI tests](tests/cli_options/feature_combinations.rs)
  with the relevant feature off. To test a build with both disabled, run
  `cargo nextest run --locked --no-default-features --test cli_options_tests no_git_feature no_inspect_archives_feature`.
- For output changes, run `cargo nextest run --locked --test cli_tests`. The generated
  suites in `tests/gen/` and `tests/ptests/` run in the [Nix sandbox](nix/trycmd.nix) with
  `just itest-gen`. Inspect unexpected differences before regenerating. The [recipes](justfile)
  for `just idump` and `just regen` delete existing snapshots.
  Protect local work, review each changed expectation and rerun the affected suite.
- For docs, verify links and anchors, run examples and check that referenced paths and
  commands exist. Run `just man` for manual changes. Some tests read docs and completions
  directly. Use `just --list` for coverage, build and packaging recipes.

## Dependencies and upstream issues

- Check the resolved version in `Cargo.lock`. Use `cargo info <crate>@<version>` and the
  crate's manifest at that release to verify its MSRV. Check changed defaults, enabled
  features, transitive updates and side effects. Run the behavior tests and
  `cargo deny --locked check bans licenses sources` for dependency changes.
- Port changes from `eza-community/eza` by hand. Read the original thread and code, check
  the PR's merge status and reproduce against our binary first. Compare upstream and
  `lez` on the same fixture. Check [the triage log](docs/UPSTREAM_TRIAGE.md) for previous
  decisions and verify them against current code. Use a Linux container or the
  [Windows probe](.github/workflows/windows-probe.yml) for platform-specific reports.
  Read the probe's log for each exit code. The workflow can pass even if a command fails.

## Branches, commits and PRs

- Review the staged diff and run `git diff --cached --check`. Commit each verified change
  locally with its tests before starting the next. Use Conventional Commits and preserve SPDX
  headers. Mark breaking changes with `!` and explain the migration. Review the final diff
  against the PR base for unrelated files, unintended snapshot updates and behavior changes.
- Push only with authorization. Follow the [PR template](.github/PULL_REQUEST_TEMPLATE/pull_request_template.md).
  List the commands and platforms actually tested and any outstanding checks. Link the issue
  and upstream references. Follow [the release guide](docs/RELEASE_NOTES.md) for changelogs.
- Release PRs target `main` from `release-v*` or `dev`. Publication requires passing CI on
  `main` for the tagged commit, including release-mode tests.

### Waiting on long-running commands

Wait for local commands to finish or use a background completion notification. For Actions,
use `gh pr checks <pr> --watch` or `gh run watch <run-id> --exit-status`. Avoid polling loops.

After opening a PR, follow it through CI and review.

- Inspect the first failing step, its log and annotations. A cancelled job with no steps
  may never have acquired a runner. Diagnose that before editing code or retrying.
- For a code failure, reproduce it, fix it and amend the responsible commit. After rewriting
  history, verify the remote tip before an authorized `git push --force-with-lease`.
- Recheck the latest head after every push. Distinguish skipped jobs from tests that ran.
  Only report the PR ready when `CI result` and all other required checks pass for that
  head, the branch has no conflicts and every review comment is addressed.
  **Never merge the PR yourself.**
