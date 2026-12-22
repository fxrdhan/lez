<!--
SPDX-FileCopyrightText: 2024 Christina Sørensen
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-FileContributor: Christina Sørensen
SPDX-FileContributor: fxrdhan

SPDX-License-Identifier: EUPL-1.2
-->
# Changelog

## [Unreleased]

## [0.32.0] - 2026-12-22

This release hardens local configuration and terminal output security, adds ACL detection and `LS_COLORS` security indicators, cuts large-directory listing latency and memory usage, and adds `--zero`, `--one-file-system`, and `--no-git-ignore`.

### Breaking Changes

- Disabled automatic loading of per-directory `.lez.toml`, `.lez.yaml`, `.lez.yml`, `.eza.toml`, and `.eza.yaml` files in the working directory by default so untrusted directories cannot silently hide entries via `ignore_globs`; opt in via `LEZ_ALLOW_LOCAL_CONFIG=1` or `[config]` (`allow_local = true` / `trusted_dirs = [...]`) in your global config, enforced with `O_NOFOLLOW`, owner, mode, parent-directory sticky-bit, and 1 MiB size checks ([#235](https://github.com/fxrdhan/lez/pull/235)).

### Behaviour Changes

- Escaped Unicode bidirectional (BiDi) control characters (`U+061C`, `U+200E`, `U+200F`, `U+202A..=U+202E`, `U+2066..=U+2069`) as ANSI-C octal escapes (`$'...'`) in `auto`/`always` quoting and `\u{...}` under `--quotes=never` and Windows to prevent filename spoofing, while preserving RTL letters, combining marks, and ZWJ/ZWNJ ([#235](https://github.com/fxrdhan/lez/pull/235)).

### New Features

- Added Access Control List (ACL) indicator (`+`, or `@+` alongside extended attributes) to long and JSON permissions, with macOS `libSystem` ACL entries and Linux POSIX ACL v2 binary decoding under `-l@` ([#235](https://github.com/fxrdhan/lez/pull/235)).
- Added `LS_COLORS` security indicator support (`su`, `sg`, `tw`, `ow`, `st`) with `--explain` attribution while keeping `LEZ_COLORS` `su` and `tw` scoped to the permissions column ([#235](https://github.com/fxrdhan/lez/pull/235)).
- Added `--zero` for raw, unquoted, NUL-delimited output with terminal colors disabled, compatible with `xargs -0` and backed by the `O(1)` streaming fast path ([#235](https://github.com/fxrdhan/lez/pull/235)).
- Added `--one-file-system` to prevent crossing filesystem boundaries in `-R`, `-T`, `--json -R`, and `--total-size` ([#235](https://github.com/fxrdhan/lez/pull/235)).
- Added `--no-git-ignore` to override `--git-ignore` and `[filter] git_ignore = true` without disabling `--git` status columns ([#235](https://github.com/fxrdhan/lez/pull/235)).

### Performance

- Replaced `Mutex<UsersCache>` with a concurrent `RwLock`/`OnceLock` cache, coalesced Unix permission rendering on the stack, boxed cold `File` caches, and added an `O(1)` streaming fast path for unsorted plain `-1` and `--zero` listings—speeding up 50,000-file macOS `-l --no-extended` listings by 2.4x (`401.6 ms` to `166.7 ms`), cutting `-l` peak RSS by 22.6% (`191.42 MiB` to `148.12 MiB`), and dropping `-1 -s none` peak RSS by 81.4% (`34.45 MiB` to `6.41 MiB`) ([#235](https://github.com/fxrdhan/lez/pull/235)).
- Skipped empty-directory probing on remote, FUSE, and automount filesystems to avoid waking automounts or stalling on network I/O ([#235](https://github.com/fxrdhan/lez/pull/235)).

### Bug Fixes

- Disambiguated `-t <name>` when an existing file or directory matches a canonical time field name (such as `modified`) and no following path argument is given, listing the path sorted newest-first instead of failing ([#235](https://github.com/fxrdhan/lez/pull/235)).

### Documentation

- Rewrote `README.md` with verified feature comparisons and benchmarks, and split CLI options, configuration, and benchmark references into `docs/OPTIONS.md`, `docs/CONFIGURATION.md`, and `docs/BENCHMARKS.md` ([#232](https://github.com/fxrdhan/lez/pull/232)).

### Maintenance

- Bound epoch age dynamically in the relative-time Nix snapshot test, skipped Cachix pushes on pull requests, and updated `Cargo.lock` and `flake.lock` dependencies ([#232](https://github.com/fxrdhan/lez/pull/232), [#233](https://github.com/fxrdhan/lez/pull/233), [#234](https://github.com/fxrdhan/lez/pull/234)).

## [0.31.0] - 2026-12-16

This release adds glob-based file inclusion, built-in shell completion output, lazy timezone loading, and prebuilt binaries for FreeBSD and iOS.

### New Features

- Added `--include-glob=GLOBS` (e.g. `lez --include-glob '*.rs|*.toml'`) to list only entries matching one or more pipe-separated glob patterns; directories stay listed so `-T` and `-R` reach matching files, and the filter applies to `--json` and `--code` as well ([eza#1471](https://github.com/eza-community/eza/issues/1471), [eza#1971](https://github.com/eza-community/eza/pull/1971), [#216](https://github.com/fxrdhan/lez/pull/216)).
- Added `--completions=SHELL` (e.g. `lez --completions=zsh`) to print bundled completion scripts for `bash`, `zsh`, `fish`, `nushell` (`nu`), and `powershell` (`pwsh`) directly to stdout ([eza#1779](https://github.com/eza-community/eza/issues/1779), [#212](https://github.com/fxrdhan/lez/pull/212)).
- Added prebuilt release binaries for FreeBSD (`x86_64` and `aarch64`, linked against FreeBSD 14.0) and updated `packaging/install.sh` to detect and download them on FreeBSD ([eza#1999](https://github.com/eza-community/eza/issues/1999), [#221](https://github.com/fxrdhan/lez/pull/221)).
- Added an unsigned `aarch64-apple-ios` release binary built for iOS 12.0+ terminals on jailbroken devices ([eza#1976](https://github.com/eza-community/eza/issues/1976), [#222](https://github.com/fxrdhan/lez/pull/222)).

### Performance

- Loaded the local timezone lazily only in views that render timestamps (such as `-l` and `--json`), cutting syscalls on a 500-file flat Linux listing from 228 to 110 and skipping `/usr/share/zoneinfo` walks on macOS ([#215](https://github.com/fxrdhan/lez/pull/215)).

### Bug Fixes

- Show `git add -N` (intent-to-add) files—including new files in colocated Jujutsu (`jj`) repositories—as new in the working tree (`-N`) matching `git status`, instead of reporting them as staged and modified (`NM` / `N-`) ([#217](https://github.com/fxrdhan/lez/pull/217)).
- Fixed the Fish completion description for `--sort=created` so it refers to creation time rather than modified time ([eza#1990](https://github.com/eza-community/eza/issues/1990), [#211](https://github.com/fxrdhan/lez/pull/211)).

### Maintenance

- Added latest release and crates.io download badges to `README.md`, added a release notes template and improved GitHub Release formatting, refreshed upstream triage notes, and updated dependencies and GitHub Actions pins ([#211](https://github.com/fxrdhan/lez/pull/211), [#213](https://github.com/fxrdhan/lez/pull/213), [#214](https://github.com/fxrdhan/lez/pull/214), [#218](https://github.com/fxrdhan/lez/pull/218)–[#220](https://github.com/fxrdhan/lez/pull/220), [#223](https://github.com/fxrdhan/lez/pull/223), [#225](https://github.com/fxrdhan/lez/pull/225)–[#230](https://github.com/fxrdhan/lez/pull/230)).

## [0.30.0] - 2026-11-19

### Behaviour Changes

- **256-Color Fallback for `--color-scale`**: `--color-scale` now emits 24-bit truecolor (`38;2;r;g;b`) only where the terminal advertises it (`COLORTERM` set to `truecolor` or `24bit`, `TERM` ending in `-direct` or `-truecolor`, or a Windows console). Elsewhere, shades map to the nearest entry in the 256-color palette (indices 16–255). Over `ssh` or `sudo` where `COLORTERM` is not forwarded, set `COLORTERM=truecolor` to keep the 24-bit scale. Colours named by a theme or `LS_COLORS` are unchanged ([eza#755](https://github.com/eza-community/eza/issues/755), [#201](https://github.com/fxrdhan/lez/pull/201)).
- **Raw-Byte Rendering for Non-UTF-8 Names**: On Unix, bytes in paths, names, symlink targets, `--recurse` headers, `--explain`, and `--absolute` that are not valid UTF-8 are written as octal escapes inside ANSI-C quotes (`$'...'`) or `\xNN` under `--quotes=never`, instead of `U+FFFD`, so shells (`bash`, `zsh`, `ksh`) read the exact bytes back. `--json`, `--hyperlink`, and Windows retain their previous behaviour ([eza#585](https://github.com/eza-community/eza/issues/585), [#201](https://github.com/fxrdhan/lez/pull/201)).
- **Datetime and Duration Parsing via `jiff`**: Replaced `chrono` and `humantime` with `jiff` and native `strftime` / `--since` parsers ([#202](https://github.com/fxrdhan/lez/pull/202)):
  - `%Z` now prints the timezone abbreviation on Windows as well as Unix.
  - An invalid `TZ` falls back to UTC (matching `ls`) instead of the system zone.
  - `%#z` is rejected when options are read instead of panicking while formatting.
  - Timestamps outside years `-9999..=9999` render as `-`, and very large `--since` windows that underflow keep every file instead of none.
  - Option errors now ask for a `strftime` format string instead of a `chrono` one.
- **Cache and Submodule Filtering in `--json` and `--code`**: `--ignore-cachedirs` and `--ignore-submodule-contents` are now honoured in `--json` and `--code` modes as well as standard listings ([#207](https://github.com/fxrdhan/lez/pull/207)).

### Bug Fixes & Hardening

- **Windows Path Handling**: Handled trailing quotes left by `cmd.exe` and Windows PowerShell 5.1 tab completion on quoted paths ending in `\` (such as `"C:\Program Files\"`), and fixed `Path::join` separator formatting for drive-root (`C:\Program Files`) and drive-relative (`C:notes.txt`) paths ([eza#874](https://github.com/eza-community/eza/issues/874), [#201](https://github.com/fxrdhan/lez/pull/201)).
- **Linux musl Compilation**: Fixed `statfs::f_type` and `localtime_r` type compatibility so `lez` builds cleanly with warnings denied on `*-unknown-linux-musl` targets ([#201](https://github.com/fxrdhan/lez/pull/201)).

### Architecture, Dependencies & Performance

- **Layered Architecture & Injectable Context**: Enforced an acyclic 7-rank module DAG (`exits`/`logger` < `fs`/`loc` < `info` < `theme` < `output` < `options` < `app` < `main`) with architectural fitness tests, unified directory traversal (`TraversalPolicy`), typed `serde_json` models for `--json`, extracted application orchestration into `src/app/mod.rs`, replaced output-layer runtime globals with injectable `Environment`, `TimeContext`, and stderr writers, and enforced `#![deny(unsafe_op_in_unsafe_fn)]` and `#![deny(clippy::undocumented_unsafe_blocks)]` ([#207](https://github.com/fxrdhan/lez/pull/207)).
- **Dependency & Build-Script Cleanup**: Removed the unused `backtrace` dependency and its six transitive crates ([#204](https://github.com/fxrdhan/lez/pull/204)), dropped `chrono` and `humantime` from `[dependencies]` ([#202](https://github.com/fxrdhan/lez/pull/202)), removed `jiff` from `[build-dependencies]` with explicit `cargo::rerun-if-changed` directives in `build.rs` ([#207](https://github.com/fxrdhan/lez/pull/207)), and updated `Cargo.lock` and `flake.lock` ([#206](https://github.com/fxrdhan/lez/pull/206)).

### Documentation

- **`lez(1)` & Upstream Triage**: Documented `--long`/`--oneline` last-flag precedence in `man/lez.1.md`, listed supported `strftime` specifiers directly, updated `INSTALL.md` and `CONTRIBUTING.md` for static musl builds, and recorded verdicts for the 23 previously unrecorded upstream bug reports in `docs/UPSTREAM_TRIAGE.md` ([eza#1592](https://github.com/eza-community/eza/issues/1592), [#201](https://github.com/fxrdhan/lez/pull/201), [#202](https://github.com/fxrdhan/lez/pull/202)).
- **README Badges & Screenshot**: Fixed the Cachix and MSRV header badges, added a live `dev` line-coverage badge, and replaced the legacy `eza` screenshot with a rendered `lez` screenshot ([#203](https://github.com/fxrdhan/lez/pull/203)).

### Testing & Quality Assurance

- **Cross-Mode Differential Matrix & E2E Hardening**: Added cross-mode invariant tests across `-1`, `-G`, `-l`, `-lG`, `-T`, `-R`, `--json`, `--json -T`, `--json -R`, and `--code`; added E2E coverage for `--short-nix`, `--explain`, PTY auto modes, 64-filename shell-quoting roundtrips, JSON contracts, and `--no-default-features` runtime checks ([#208](https://github.com/fxrdhan/lez/pull/208)).
- **Cargo 1.100 Test Discovery**: Switched integration test binary discovery to `CARGO_BIN_EXE_lez` so the suite passes under Cargo 1.100's target layout ([#201](https://github.com/fxrdhan/lez/pull/201)).

### Distribution & CI Automation

- **Static Linux musl Binaries & Installer**: Releases now publish statically linked `lez_x86_64-unknown-linux-musl.tar.gz` and `lez_aarch64-unknown-linux-musl.tar.gz` archives, and `packaging/install.sh` detects musl via `ldd --version` to select the static archive automatically ([#201](https://github.com/fxrdhan/lez/pull/201)).
- **CI Gates & Syscall-Budget Guard**: Raised the line-coverage gate from 70% to 90%, added a Linux `strace -c` syscall-budget guard, ran `--no-default-features` E2E tests in CI, switched `ci-result` to a strict allowlist so abandoned runner jobs fail the gate, and updated CI GitHub Actions pins ([#199](https://github.com/fxrdhan/lez/pull/199), [#200](https://github.com/fxrdhan/lez/pull/200), [#205](https://github.com/fxrdhan/lez/pull/205), [#208](https://github.com/fxrdhan/lez/pull/208)).

## [0.29.1] - 2026-11-12

### Features & Enhancements

- **Linux ARM64 Binaries**: Every release now carries `lez_aarch64-unknown-linux-gnu.tar.gz` and `lez_<version>-1_arm64.deb`, built natively on a GitHub ARM64 runner. The standalone installer takes the archive on its own, and still builds the release with Cargo where a release has no binary for the platform ([#193](https://github.com/fxrdhan/lez/issues/193), [#196](https://github.com/fxrdhan/lez/pull/196)).

### Bug Fixes & Hardening

- **`cargo binstall lez`**: It failed on v0.29.0, because the manifest's `pkg-fmt = "tar.gz"` is not a format cargo-binstall reads, and it refused the whole manifest. The format is now `tgz`, which finds the same archive. `bin-dir` also looks for `lez.exe` in the Windows archives, where it had looked for `lez`. Tests hold the table to the formats cargo-binstall reads and to the archives the release workflow uploads. crates.io keeps the manifest v0.29.0 was published with, so the fix reaches users with this release ([#194](https://github.com/fxrdhan/lez/issues/194), [#197](https://github.com/fxrdhan/lez/pull/197)).
- **Installer on Linux ARM64**: `packaging/install.sh` asked for an archive no release carried and stopped at a 404. Where a release lists no binary for the platform, it now builds that release's tag with Cargo, or says how to install lez ([#177](https://github.com/fxrdhan/lez/pull/177)).

### Documentation

- **Docs Checked Against the Binary**: A JSON OUTPUT section in `lez(1)` gives the document's shape for each kind of listing and every field name, and a test fails when a column is added without it. The README gains a quick start, says which flags need a Nerd Font, and no longer claims the JSON matches the long view. `INSTALL.md` gains a Windows section, a table of the release assets and the nushell and PowerShell completion steps, and README and CONTRIBUTING.md link AGENTS.md. The issue templates name lez and use this repository's labels, the demo tape records lez, the audit report says v0.28.4 fixed every defect it lists, and `cargo doc` runs warning-free in CI ([#177](https://github.com/fxrdhan/lez/pull/177)).

### Testing & Quality Assurance

- **Tagged Files on macOS**: The suite passes where macOS tags every new file with `com.apple.provenance`, as a third-party terminal makes it ([#161](https://github.com/fxrdhan/lez/pull/161)).
- **Generated Suites**: The generated trycmd suites run in CI again ([#159](https://github.com/fxrdhan/lez/pull/159)).

### Distribution & CI Automation

- **Publish Gate**: A tag publishes nothing until CI has passed on `main` for its commit ([#162](https://github.com/fxrdhan/lez/pull/162)).
- **Release-Mode Tests**: The suite runs against release builds where a release is cut, on `main` and on pull requests into it, on Linux ARM64 as well ([#160](https://github.com/fxrdhan/lez/pull/160), [#196](https://github.com/fxrdhan/lez/pull/196)).
- **CI Gates**: Each job installs the toolchain it needs, releases build with stable Rust, `deny.toml` is enforced, the actions have moved off Node 20, the Linux MSRV row is folded into coverage, several path-filter gaps are closed, and the longest paths through a run are shorter ([#159](https://github.com/fxrdhan/lez/pull/159), [#163](https://github.com/fxrdhan/lez/pull/163), [#165](https://github.com/fxrdhan/lez/pull/165)).
- **Nix**: The sandbox no longer mounts `/etc/ssl/certs`, which broke every crate download ([#166](https://github.com/fxrdhan/lez/pull/166)). `convco`, which the pre-commit check and the dev shell build, is built with the libgit2 it vendors, since nixpkgs now links the system one into packages that give it none ([#195](https://github.com/fxrdhan/lez/pull/195)).
- **Dependency Bumps**: The weekly bump opens its pull request with a token whose runs start CI, and `Cargo.lock` and `flake.lock` are current ([#176](https://github.com/fxrdhan/lez/pull/176), [#185](https://github.com/fxrdhan/lez/pull/185), [#190](https://github.com/fxrdhan/lez/pull/190), [#192](https://github.com/fxrdhan/lez/pull/192), [#195](https://github.com/fxrdhan/lez/pull/195)).

## [0.29.0] - 2026-10-05

### Behaviour Changes

- **A Theme Takes the Place of `LS_COLORS`**: When lez reads a `theme.yml`, it no longer reads `LS_COLORS`. The system's `dircolors` often sets that variable for every program, and it used to override a theme's directory, executable and other colours. `LEZ_COLORS` and `EZA_COLORS` are still laid over the theme, and a glob there now colours a name ahead of the theme's `filenames`, `extensions` and `mimetypes` entries for it. To keep a colour from `LS_COLORS` beside a theme, give it in the theme or in `LEZ_COLORS`. Copying `LS_COLORS` into `LEZ_COLORS` wholesale is not a substitute, as some `dircolors` keys (`tw`, `su`, `do`) mean other things there. Under `--no-config` without `--theme`, `LS_COLORS` is read as before ([eza#1700](https://github.com/eza-community/eza/issues/1700), [eza#1224](https://github.com/eza-community/eza/issues/1224), [#156](https://github.com/fxrdhan/lez/pull/156)).
- **`QUOTING_STYLE` Is Read**: GNU `ls`'s variable now sets the default quoting, after `LEZ_QUOTING_STYLE` and `EZA_QUOTING_STYLE` and before the configuration file:
  - `literal` quotes nothing.
  - `shell` and `shell-escape` are `auto`.
  - `shell-always` and `shell-escape-always` quote every name.
  - GNU's `c`, `escape` and `locale` have no counterpart and are passed over.

  A shell that sets the variable for `ls` now changes lez too. Set `LEZ_QUOTING_STYLE` or pass `--quotes` to keep lez's own style ([eza#584](https://github.com/eza-community/eza/issues/584), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **Case Variants in `LS_COLORS`**: Globs still ignore letter case. Two that differ only in case and give different colours now each match only their own case, as in GNU `ls` since coreutils 9.2: `*.c=33:*.C=36` tells C sources from C++ ones. Globs in `LEZ_COLORS` are weighed with those in `LS_COLORS` as one list ([eza#1576](https://github.com/eza-community/eza/issues/1576), [#154](https://github.com/fxrdhan/lez/pull/154)).

### Features & Enhancements

- **`--explain`**: List each entry with the rule that chose the colour of its name and the one that chose its icon. The colour rule is one of:
  - a glob, with the variable it was given in;
  - a theme entry, and any `LEZ_COLORS` glob laid over it;
  - a built-in file type;
  - a file kind such as `di`, `ex` or `ln=target`.

  The answers come from the code the listing runs, so they cannot drift from what it prints ([eza#1954](https://github.com/eza-community/eza/issues/1954), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **Named Themes**: `--theme=NAME`, `LEZ_THEME` (or `EZA_THEME`), or `name` under `[theme]` in the configuration file read `themes/NAME.yml` or `themes/NAME.yaml` from the configuration directory instead of `theme.yml`. A name holding a directory is a path, and a theme that is not there is an error ([eza#1945](https://github.com/eza-community/eza/pull/1945), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **`.zip` Inspection**: `--inspect-archives` lists the files of a `.zip` as it does those of a `.tar`. The reader takes them from the archive's central directory and decompresses nothing. It handles ZIP64, archive comments and data put in front of the archive, and reads names as UTF-8 or CP437 ([eza#600](https://github.com/eza-community/eza/issues/600), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **`--owner-width`**: `--owner-width=COLS`, or `owner_width` in the configuration file, cuts user and group names wider than `COLS` display columns and ends them in `…`. Numeric IDs and `--json` stay whole ([eza#1760](https://github.com/eza-community/eza/issues/1760), [eza#1948](https://github.com/eza-community/eza/pull/1948), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **`--group-dotfiles-first`**: List dotfiles before the rest within each directory group. With `--group-directories-first --sort=extension`, that lists directories, then dotfiles, then the other files by extension ([eza#1920](https://github.com/eza-community/eza/issues/1920), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **`-N` / `--literal`**: Print names without quoting, as `ls -N` does: the same as `--quotes=never`. The last of `--quotes`, `--no-quotes` and `--literal` wins ([eza#584](https://github.com/eza-community/eza/issues/584), [#157](https://github.com/fxrdhan/lez/pull/157)).
- **`.tzst` Archives**: Zstandard tarballs named `.tzst` get the compressed colour and icon ([eza#1956](https://github.com/eza-community/eza/pull/1956), [#154](https://github.com/fxrdhan/lez/pull/154)).

### Bug Fixes & Hardening

- **Control Characters in Archive Entries**: `--inspect-archives` printed an entry's path as the archive stored it. A crafted `.tar` could send escape sequences to the terminal, and a newline split the row. Control characters in an entry are now shown as escapes, as they are in names on disk ([#157](https://github.com/fxrdhan/lez/pull/157)).
- **Directory Icons**: `.atom`, `.idea`, `.rvm` and `.zsh_sessions` are always directories, but their icons were filed under file names, where a directory is never looked up. They are now filed with the directory names, so they show ([eza#1940](https://github.com/eza-community/eza/issues/1940), [eza#1943](https://github.com/eza-community/eza/pull/1943), [#153](https://github.com/fxrdhan/lez/pull/153)).

### Documentation

- **One Spelling of "color"**: `--help`, the shell completions and the option lists in the README and `lez(1)` say "color". `--help` also names the `--colour`, `--colour-scale` and `--colour-scale-mode` aliases, so a search for either spelling finds every colour option ([eza#1243](https://github.com/eza-community/eza/issues/1243), [#155](https://github.com/fxrdhan/lez/pull/155)).
- **Upstream Triage**: `docs/UPSTREAM_TRIAGE.md` is refreshed against upstream as of 2026-10-05, with the open bugs re-run against v0.28.5. Every pending decision is now settled; the SF Symbol overlays of eza#1949 are declined ([#154](https://github.com/fxrdhan/lez/pull/154), [#156](https://github.com/fxrdhan/lez/pull/156), [#157](https://github.com/fxrdhan/lez/pull/157)).

### Testing & Quality Assurance

- **Debug Builds Within a Small Stack**: Building the command-line parser took a frame of nearly a mebibyte in a debug build, the whole of a Windows main thread's stack, and a few more flags overflowed it. Each help heading's flags are now added by a function of their own, and a test holds the build to half a mebibyte ([#157](https://github.com/fxrdhan/lez/pull/157)).
- **Archive Readers Under Corrupt Input**: A `fuzz_zip_archive` target joins the fuzz canary, and a test overwrites a `.zip` byte by byte and cuts it at every length ([#157](https://github.com/fxrdhan/lez/pull/157)).

## [0.28.5] - 2026-10-04

### Features & Enhancements

- **NUL-Separated Stdin**: Add `--stdin0`, which reads paths separated by NUL as written by `find -print0` or `fd -0`, whatever `LEZ_STDIN_SEPARATOR` says. The last of `--stdin` and `--stdin0` wins ([#143](https://github.com/fxrdhan/lez/pull/143)).
- **Styled Link Targets**: Combine `ln=target` with style attributes, both in `LS_COLORS`/`LEZ_COLORS` (`ln=target;3`) and in `theme.yml` (`foreground: target` with `is_italic: true`). Broken links (`or=`) are unaffected ([#135](https://github.com/fxrdhan/lez/issues/135), [#136](https://github.com/fxrdhan/lez/pull/136)).
- **Odin Icon**: Give Odin source files an icon ([#149](https://github.com/fxrdhan/lez/pull/149)).

### Behaviour Changes

- **Shell-Safe Quoting**: `--quotes=auto` quotes every name a shell would read differently, as GNU `ls` does, and writes a name holding a control character in ANSI-C quotes (`$'new\nline'`), which a shell reads back as the same name. `--quotes=never` and Windows keep the old escapes ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **JSON Output**: `--json` writes every separator without a space, leaves the table's padding out of dates, ends the document with a newline, and leaves a link's target out under `--no-symlink-targets` ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Environment Values Are Checked**: `TIME_STYLE` is read as GNU `ls` reads it, `locale` and `posix-STYLE` included. An invalid `TIME_STYLE` or `LEZ_MIN_LUMINANCE` is now an error (exit 3) instead of a silent fallback ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Strict Mode**: Accept the flags a view prints without `--long` (`--total-size`, `--print-total`, and the tree's `--extended` and `--mounts`), and refuse a layout flag beside `--code`, which replaces every layout ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Security Context on Every Platform**: `-Z` shows a `?` column on macOS and Windows instead of being dropped silently ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Locale-Aware Numbers**: macOS and Windows group digits the way the locale does, so macOS under `LANG=C` prints `15003` rather than `15,003` ([#149](https://github.com/fxrdhan/lez/pull/149)).

### Bug Fixes & Hardening

- **Multi-Hop Symlink Chains**: Resolve each hop from its own link's directory, so `a -> b -> file.pdf` is followed to the end. A revisited link or a chain longer than 32 links counts as broken, and `ln=target` colours a link by the end of its chain ([#138](https://github.com/fxrdhan/lez/issues/138), [#147](https://github.com/fxrdhan/lez/pull/147)).
- **Classify Indicators on Targets**: A link to `/` no longer prints `-> //`, a target keeps the trailing slash it was written with, and `-XF` classifies a link by the end of its chain (`dir/`, `run*`) ([#140](https://github.com/fxrdhan/lez/issues/140), [#147](https://github.com/fxrdhan/lez/pull/147)).
- **Absolute Paths of Links**: `--absolute=follow` keeps a link's own name in the long view instead of printing its target on both sides of the arrow, and gives a broken link in the working directory an absolute path, as `--hyperlink` now does too ([#141](https://github.com/fxrdhan/lez/issues/141), [#142](https://github.com/fxrdhan/lez/issues/142), [#145](https://github.com/fxrdhan/lez/pull/145), [#147](https://github.com/fxrdhan/lez/pull/147)).
- **Link Target Colours**: Paint the path after `->` in its file-kind colour, so directories, executables, pipes, sockets and devices keep theirs ([#137](https://github.com/fxrdhan/lez/issues/137), [#144](https://github.com/fxrdhan/lez/pull/144)).
- **Dereference (`-X`)**: Every column that describes the target (type, permissions, size, blocks, owner, links, inode and timestamps) reads the same file, a broken link falls back to its own permissions, `--only-dirs -X` keeps links to directories, and `--only-files -X` keeps links that end at a regular file ([#139](https://github.com/fxrdhan/lez/issues/139), [#146](https://github.com/fxrdhan/lez/pull/146)).
- **Missing Targets (`mi=`)**: `mi=` in `LS_COLORS` now colours the missing path a broken link points to, falling back to `or` when unset. An empty, `0` or `00` value of `mi`, `ca` or `mh`, as `dircolors` writes them, reads as unset ([#141](https://github.com/fxrdhan/lez/issues/141), [#145](https://github.com/fxrdhan/lez/pull/145), [#149](https://github.com/fxrdhan/lez/pull/149)).
- **Themes and Icons**: The `l` in the permissions column keeps only the link's attributes under `ln=target`. Built-in icons are kept when a theme sets default ones, totals stay bold when a theme leaves `colourful` out, an icon is painted in its name's colour, and the user's folders get their icons from a relative path ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Tree, Grid and Colour Scale**: `lez -lT --color-scale` without a path shades the whole tree, `-T -f` draws the edges of the whole tree, and the grid-details view spaces its columns and headers like the long view ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Archives**: Entry sizes come from the archive, PAX records included, and a listing cut short ends with `… (more than 500 entries)` instead of a made-up entry ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Lines of Code**: A followed link's language is named after its target, nested block comments stay whole, Perl POD that opens with any command is counted, and here-documents in shell, Ruby, Perl and PHP count as text ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Options and Configuration**: Error messages name the variable a bad value came from, `--total-size` costs no recursive I/O in a view that never prints sizes, a discovered config file that does not parse is reported, the `absolute` key takes effect, and an empty `LEZ_CONFIG_FILE` is passed over ([#149](https://github.com/fxrdhan/lez/pull/149)).
- **Output**: The listing is flushed before a message on stderr, `--warn-hidden` says "1 hidden item", a plist keeps its newlines, and a directory no longer holds its descriptor open after it is read ([#149](https://github.com/fxrdhan/lez/pull/149)).

### Documentation

- **Docs Checked Against the Binary**: The README and the man pages stop documenting what lez does not read (a `recent` time style, `CLICOLOR`, `LEZ_OVERRIDE_AUTO_COLOR`, the `ic` colour key) and start documenting what it does (`relative-recent:DAYS`, `LEZ_DEBUG`, exit status 2, the `hw` and Finder-tag colour keys, every accepted ANSI code). `--spacing` gets its real range, the theme outline its missing keys, the theme schema accepts styled symlinks, and `-O`'s help names Linux ([#152](https://github.com/fxrdhan/lez/pull/152)).

### Testing & Quality Assurance

- **Test Audit Against Independent Oracles**: Every test that compared a fragment of the output now compares the whole of it against an independent source (`read_dir` order, `stat`, `GetFileAttributesW`, `locale -k`, and GNU `ls` where it is the reference), and each fix fails its test against the old code. Line coverage rises from 91.98% to 93.35% ([#149](https://github.com/fxrdhan/lez/pull/149)).

### Distribution & CI Automation

- **CI Gates**: A single `CI result` check stands for the whole run, the stable rows build with stable Rust, Clippy runs on macOS and Windows, every cargo command uses `--locked`, the fuzz targets are compiled in the lint job, RustSec advisories are scanned weekly, and actions are pinned to commits with read-only tokens ([#150](https://github.com/fxrdhan/lez/pull/150), [#151](https://github.com/fxrdhan/lez/pull/151)).
- **Release Dry Run**: Run by hand or by a pull request that changes it, the release workflow builds and packages every target without publishing ([#151](https://github.com/fxrdhan/lez/pull/151)).
- **crates.io Publishing**: The release workflow publishes the crate to crates.io once the GitHub release is out, by Trusted Publishing, so no registry token is stored; a dry run checks the package ([#152](https://github.com/fxrdhan/lez/pull/152)).
- **Release Notes from the Changelog**: The GitHub release notes are this file's section for the version, and a tag that does not match `Cargo.toml` stops the release before anything is published. The Homebrew bump runs in a job of its own, so a tap token that cannot write no longer marks the release failed ([#152](https://github.com/fxrdhan/lez/pull/152)).
- **Dependency Bumps**: The weekly bump now pushes its branch and opens its pull request with a CI run, the Nix canary substitutes from cache.nixos.org, and the flake inputs are current ([#148](https://github.com/fxrdhan/lez/pull/148)).

## [0.28.4] - 2026-09-14

### Features & Enhancements

- **Configuration File Modes**: Support `mode = "tree"` and `mode = "code"` configuration options in `.lez.toml` and `$LEZ_CONFIG_DIR/config.toml` to customize default view representations ([#127](https://github.com/fxrdhan/lez/pull/127)).

### Bug Fixes & Hardening

- **Symlink Recursion & Cycle Prevention**: Detect symlink loops in recursive directory traversal (`-R` / `--recurse`), preventing infinite loops and stack exhaustion when encountering self-referential directory symlinks ([#133](https://github.com/fxrdhan/lez/pull/133)).
- **Raw Byte Stdin Streaming**: Support arbitrary byte streams without UTF-8 lossiness in `--stdin` mode, strip carriage returns on Windows, and safely handle edge cases such as empty or NUL delimiters ([#125](https://github.com/fxrdhan/lez/pull/125), [#126](https://github.com/fxrdhan/lez/pull/126), [#133](https://github.com/fxrdhan/lez/pull/133)).
- **Configuration & Theme Fallbacks**: Enforce `--no-config` on custom themes, gracefully handle corrupt YAML theme definitions, and allow `--color=auto` to explicitly override `color = "always"` config defaults ([#127](https://github.com/fxrdhan/lez/pull/127), [#133](https://github.com/fxrdhan/lez/pull/133)).
- **Flag Precedence & Reciprocal Overrides**: Add strict reciprocal overrides for CLI flag pairs (e.g. `-a` vs `-A`, `--no-git` vs `--git-ignore`, `--only-dirs` vs `--only-files`, and `--quotes` options) ensuring intuitive last-argument-wins semantics ([#126](https://github.com/fxrdhan/lez/pull/126), [#127](https://github.com/fxrdhan/lez/pull/127), [#128](https://github.com/fxrdhan/lez/pull/128), [#133](https://github.com/fxrdhan/lez/pull/133)).
- **Lines of Code (LOC) Accuracy**: Preserve dereferenced symlink counting with `-X` (`--dereference`), properly isolate multi-line string literal delimiters in code lexing, use unicode-width calculation for column alignment, respect `--no-git` filtering in summary reports, and support Odin syntax ([#125](https://github.com/fxrdhan/lez/pull/125), [#126](https://github.com/fxrdhan/lez/pull/126), [#128](https://github.com/fxrdhan/lez/pull/128), [#129](https://github.com/fxrdhan/lez/pull/129), [#130](https://github.com/fxrdhan/lez/pull/130), [#133](https://github.com/fxrdhan/lez/pull/133)).
- **Structured JSON Engine**: Preserve recursion cutoff directories in JSON output, disambiguate duplicate file paths and root keys, emit authentic group names regardless of smart-group settings, and retain schema keys at maximum depth ([#125](https://github.com/fxrdhan/lez/pull/125), [#126](https://github.com/fxrdhan/lez/pull/126), [#127](https://github.com/fxrdhan/lez/pull/127), [#128](https://github.com/fxrdhan/lez/pull/128), [#129](https://github.com/fxrdhan/lez/pull/129), [#130](https://github.com/fxrdhan/lez/pull/130)).
- **Git Integration & Sub-repo Discovery**: Discover nested Git repositories recursively in traversal modes without `--git-ignore`, preserving status columns and avoiding swallowed child statuses ([#126](https://github.com/fxrdhan/lez/pull/126), [#128](https://github.com/fxrdhan/lez/pull/128)).
- **Output & Summary Calculations**: Accurately compute directory entry counts and total summaries in tree views, exclude unlisted containers, and apply custom quote styling to symlink targets ([#125](https://github.com/fxrdhan/lez/pull/125), [#126](https://github.com/fxrdhan/lez/pull/126), [#128](https://github.com/fxrdhan/lez/pull/128)).

### Testing & Quality Assurance

- **Test Suite Modernization & Isolation**: Decompose legacy monolithic integration tests into 11 modular domain runners (`adversarial`, `cli_options`, `filesystem`, `git`, `icons_theme`, `loc_engine`, `os_metadata`, `output_formatting`, `platform`, `sorting`, `cli`), isolate environment variables and tempdirs using `tempfile`, eliminate orphan snapshots, and remediate 14 audit-identified edge cases ([#131](https://github.com/fxrdhan/lez/pull/131), [#132](https://github.com/fxrdhan/lez/pull/132)).

### Distribution & CI Automation

- **Homebrew Automation**: Automatically bump Homebrew formula in `fxrdhan/homebrew-tap` upon release publish via GitHub Actions release workflow.

## [0.28.3] - 2026-09-07

### Bug Fixes

- **Prevent File Descriptor Exhaustion in Recursive Traversal**: Bound open file descriptors to the worker thread count during recursive directory traversal (`-R` / `--recurse`). By deferring `fs::read_dir` calls to Rayon task execution instead of eagerly opening directory handles during breadth/depth collection, `lez` eliminates `EMFILE` ("Too many open files") errors, directory entry drop storms, and terminal freezes when scanning massive directory trees (such as deeply nested build caches and large monorepos) ([#123](https://github.com/fxrdhan/lez/issues/123), [#124](https://github.com/fxrdhan/lez/pull/124)).

### Performance & Memory Optimizations

- **Deferred Traversal Memory Footprint**: Eliminate pre-emptive allocations and eager iteration over child directory contents during job collection, achieving up to 3x faster wall-clock execution and minimal peak memory usage during deep recursive listings ([#124](https://github.com/fxrdhan/lez/pull/124)).

### Dependencies & Infrastructure

- **Migrate ICU4X to v2.3**: Upgrade datetime and calendar formatting dependencies from `icu` v1.5 to `icu` v2.3, adopting modern zero-copy locale and calendar providers (`icu_calendar`, `icu_datetime`, `icu_locale_core`).
- **Dependency Updates**: Bump `toml` from 0.8 to 1.1, `phf` / `phf_codegen` from 0.13.1 to 0.14.0, and update lockfile micro dependencies.
- **Documentation & Benchmarks**: Update README links, document release engineering rules in `AGENTS.md`, and record recursive traversal benchmarks.

## [0.28.2] - 2026-09-02

### Features & Flag Updates

- **`--no-language` Flag & Configuration Options**: Add `--no-language` CLI flag and `[loc] language = false` / `[display] language = false` configuration options in `config.toml` to suppress the `Language` column when `--loc` is enabled, allowing users to display lines of code metrics (`Code`) without also rendering the detected programming language name in long view and JSON formats ([#120](https://github.com/fxrdhan/lez/pull/120)).
- **Comprehensive Shell Completions**: Provide full autocompletions for `--no-language` across Bash, Zsh, Fish, Nu, and PowerShell, accompanied by updated man pages and documentation ([#120](https://github.com/fxrdhan/lez/pull/120)).

### Distribution & Packaging Infrastructure

- **Universal Shell Installer**: Add standalone universal installation script (`packaging/install.sh`) supporting Linux and macOS with automatic architecture detection ([#121](https://github.com/fxrdhan/lez/pull/121)).
- **Homebrew Formula**: Add Homebrew formula reference (`packaging/homebrew/lez.rb`) corresponding to `fxrdhan/homebrew-tap` ([#121](https://github.com/fxrdhan/lez/pull/121)).
- **Arch Linux AUR Package**: Provide official AUR package recipes (`packaging/aur/PKGBUILD` and `packaging/aur/.SRCINFO`) ([#121](https://github.com/fxrdhan/lez/pull/121)).
- **`cargo-binstall` Support**: Configure `[package.metadata.binstall]` metadata in `Cargo.toml` for pre-compiled binary installations ([#121](https://github.com/fxrdhan/lez/pull/121)).
- **Multi-Target CI / CD Pipelines**: Enhance release workflows with Intel macOS (`x86_64-apple-darwin`), Apple Silicon (`aarch64-apple-darwin`), Linux x86_64, Windows, and `.deb` packaging via `cargo-deb` ([#121](https://github.com/fxrdhan/lez/pull/121)).

### Performance Optimizations

- **Zero-Allocation Stdin Streaming**: Stream file paths directly from standard input (`--stdin`) using reference borrowing, eliminating redundant string clones, heap conversions, and intermediate `Vec` allocations during massive input piping ([#122](https://github.com/fxrdhan/lez/pull/122)).
- **Filesystem Syscall Reduction**: Eliminate redundant `.exists()` file probes before attempting configuration loads in `file_config.rs`, reducing startup metadata syscalls by 50% ([#122](https://github.com/fxrdhan/lez/pull/122)).

### Robustness & Safety Invariants

- **Panic-Free Rendering**: Replace unchecked `unwrap()` calls in color gradient rendering (`size.rs`), LOC character parsing (`loc/mod.rs`), JSON recursive traversal (`json.rs`), and UTC timezone calculation (`times.rs`) with safe pattern matching and fallbacks ([#122](https://github.com/fxrdhan/lez/pull/122)).
- **Poison-Safe Mutex Caching**: Implement poison-resilient locking on `UsersCache` (`unwrap_or_else(PoisonError::into_inner)`) to prevent cascading thread panics during multi-threaded Rayon execution ([#122](https://github.com/fxrdhan/lez/pull/122)).
- **Idiomatic Rust 2024 Macros**: Modernize UI style accessors using standard `Option::get_or_insert_with(Default::default)` ([#122](https://github.com/fxrdhan/lez/pull/122)).
- **Standardized Exit Codes**: Ensure robust and predictable process exit codes (`MISSING_INPUT_PATH = 2`, `RUNTIME_ERROR = 1`, `OPTIONS_ERROR = 3`) with dedicated integration tests ([#122](https://github.com/fxrdhan/lez/pull/122)).

## [0.28.1] - 2026-09-02

### Features & Flag Updates

- **Lines of Code Sorting**: Add full sorting support for `--code` mode, including default descending by LOC/percentage, ascending (`-r` / `--reverse`), alphabetical (`-s name`), and sort aliases (`percent`, `loc`, `code`, `lines`).
- **Configurable Percentage Decimal Precision**: Add `--percent-digits=<NUM>` CLI flag, `LEZ_PERCENT_DIGITS` environment variable, and `[code] percent_digits` / `[loc] percent_digits` config options to configure decimal precision (0–6 digits) for `--code` and `--loc` columns.
- **Sub-Language Tree Indentation**: Perfectly align sub-language tree branches (`├── ` and `└── `) flush left directly beneath parent language rows.

### Performance Optimizations

- **Inner Lexer Hot-Path Filter**: Add fast-path first-byte delimiter candidate filter in `classify_line`, bypassing repetitive comment comparisons on regular code tokens and advancing multi-byte chunks in a single step.
- **Directory Traversal Syscall Reduction**: Leverage `d_type` directly from `DirEntry::file_type()` in `collect_jobs`, eliminating redundant `symlink_metadata` syscalls per child entry.
- **In-Memory `.gitignore` Path Resolution**: Canonicalize repository workdir once and resolve relative paths in memory, eliminating thousands of disk syscalls during repository scanning.
- **LOC Count Memoization**: Add `OnceLock<Option<LocCounts>>` caching to `File` struct, eliminating duplicate disk reads and parsing when `--loc=both` is used in long view.
- **Zero-Allocation Aggregation**: Streamline representative file extraction in `Report::add_native` / `add_markdown` to run once per language insertion, eliminating tens of thousands of heap allocations per scan.

### Bug Fixes

- Fix `-r` flag deduction in `--code` mode to reverse sort order instead of conflicting with traversal options.
- Fix tree branch indentation offset in code view.

## [0.28.0] - 2026-09-01

### Features & Flag Updates

- **Configuration File Support**: Add support for global (`~/.config/lez/config.toml`), repository-level (`.lez.toml`), and custom `--config=<PATH>` configuration files to customize default options without shell aliases.
- **Polyglot Markdown LOC Counting**: `--code` and `--loc` detect fenced code blocks in Markdown files and attribute embedded lines to their respective languages (Rust, Python, Shell, SQL, etc.) using zero-allocation streaming FSM.
- **`--blocks` Flag**: Add `--blocks` CLI flag and block count column for integer filesystem block counts, alongside `bl` styling support in `LS_COLORS`.
- **`--size-digits` / `--digits` Flag**: Add `--size-digits=<NUM>` CLI flag and `LEZ_SIZE_DIGITS` environment variable to configure size column digit precision (1–8 digits).
- **Linux File Attributes & Flags**: Extend `-O` / `--flags` to Linux to decode inode flags (`FS_IOC_GETFLAGS` / `lsattr`) in long and short view formats.
- **Filter Composition**: Support composed `-D` (directories only) and `-f` (files only) filters.

### Performance Optimizations

- **Syscall Amplification Prevention**: Bypass redundant `statx` probing on styled regular files, reducing filesystem metadata syscalls by up to 99.7% on FUSE and network storage.
- **Sorting & Rendering Fast Paths**: Eliminate redundant pre-rendering sort passes and parallelize multi-directory pre-reading with Rayon.
- **Zero-Allocation Traversals**: Streamline internal slice scans and eliminate unnecessary heap allocations in path sorting loops.

### Bug Fixes

- Fix option deduction precedence and strict-mode conflict edge cases with default configurations.
- Fix shell completion arguments and option repetition in zsh completions.
- Normalize timestamp and sorting behaviors across Windows and non-UTF-8 locales.

### Testing & Quality Assurance

- Achieve comprehensive test resilience with 1,593 passing tests across 11 consolidated domain modules.
- Establish automated LLVM code coverage gates and continuous LibFuzzer targets.

## [0.27.0] - 2026-08-26

### Breaking Changes

- `-v` no longer prints the version; use `--version`. It now orders embedded numbers by value, the way `ls -v` does. Of the eighteen short flags this project spells differently from `ls`, it was the only one that failed silently — every other collision at least prints a listing, while `-v` printed a version banner and exited, turning an `ls` reflex into a wrong answer rather than an error. The ordering itself is unchanged: sorting by name already runs the collator with `Numeric::On`, so `file2` already preceded `file10`. Whichever of `-v` and `--sort` comes last on the command line wins.

### Bug Fixes

- The help text for the version flag read `Print help`

## [0.26.1] - 2026-08-26

### Miscellaneous Tasks

- Update the lockfile to current compatible versions. Eighty-six crates move, twenty-eight leave the dependency graph and six join it, taking the total from 245 to 223. Every move is semver-compatible, so no manifest requirement or source change is involved. Among the direct dependencies: clap 4.5.59 to 4.6.6, libc 0.2.182 to 0.2.189, log 0.4.29 to 0.4.34, rayon 1.11.0 to 1.12.0, chrono 0.4.43 to 0.4.45.
- `anyhow` leaves the graph, and it carried the only RustSec finding against this tree — [RUSTSEC-2026-0190](https://rustsec.org/advisories/RUSTSEC-2026-0190), unsoundness in `Error::downcast_mut()`. `cargo audit` is now clean without anything being allowed through.

## [0.26.0] - 2026-08-26

### Performance

- Cache whether a symlink points to a directory. Resolving one costs a `readlink` plus a `stat` on the target, and the directory-grouping sort asked it twice per comparison — O(n log n) times per listing. A directory of 10,000 entries including 3,000 symlinks goes from 571 ms to 186 ms under `-l --group-directories-first`.
- Sort listings above 2,048 entries on all cores. A comparison through the ICU collator costs far more than the byte comparison it replaces, and accounted for 58 ms of a 205 ms listing of 10,000 files. `par_sort_by` is stable, so the resulting order is unchanged. The long view of 10,000 files goes from 205 ms to 162 ms and the grid from 77 ms to 34 ms.

Measured on an Apple M1 Pro over at least 35 interleaved runs per binary. No workload regressed, and output is byte-identical across five flag combinations on four directories.

### Testing

- Run the suite with `cargo nextest run` rather than `cargo test`, in CI, the justfile and the developer guide. `cargo test` runs one test binary at a time and this suite is 91 binaries with a median of five tests each; the same 2,168 tests take 256 s under `cargo test` and 49 s under nextest.

### Documentation

- Publish the benchmark against eza v0.23.5 in the README, with the machine, method and commands to reproduce it
- Record the macOS Gatekeeper exemption that the test suite needs, without which a run takes 21 minutes with the machine 86% idle

## [0.25.1] - 2026-08-26

### Bug Fixes

- Complete the `GitCache` stub used when the `git` feature is off, so `--no-default-features` compiles again. `--no-git` and `--ignore-submodule-contents` had added `get_child` and `is_submodule_path` to the real cache and called them unconditionally, and `git_options` calls `from_paths` on every run; none of the three reached the stub.
- Gate the archive module at its own boundary. Its placeholder reader named a `never` crate that is not a dependency and so had never compiled, while `render_archive_entry` carried no gate of its own and outlived the types it needs.

This restores `cargo install lez --no-default-features`, documented in `INSTALL.md` as the way to drop the libgit2 requirement, and the justfile's `binary_no_libgit` and `binary_static_no_libgit` recipes.

### Continuous Integration

- Check all four feature combinations — none, `git`, `inspect-archives`, both — so a switched-off feature cannot strand code again

## [0.25.0] - 2026-08-26

### Breaking Changes

- Rename the project from `lsr` to `lez`. The binary, the crate, the man pages, the shell completions, and the `LSR_*` environment variables all take the new name; the `EZA_*` and `EXA_*` fallbacks are untouched, so migrating from eza is unaffected. The old name was already held by [rockorager/lsr](https://github.com/rockorager/lsr) and by an unrelated `lsr` crate on crates.io, which permanently closed off publishing through the standard Rust channel.

### Documentation

- Record the naming collision and the origin of the new name in the README
- Point the Nix binary cache at the renamed `lez` Cachix cache

## [0.24.1] - 2026-08-26

### Performance Improvements

- Avoid redundant string and path allocations in filesystem traversal loop
- Perform single-pass directory grouping sort for `--group-directories-first` and `--group-directories-last`
- Preallocate vector capacity in filename cell rendering

### Testing & Quality Assurance

- Add adversarial stress test suites for multi-threaded determinism, low file-descriptor resource limits (`EMFILE`), raw non-UTF-8 bytes, deep 120-level recursion, and massive workloads
- Gate unix-only `--sort=blocks` test check behind `cfg(unix)` for Windows compatibility

### Documentation

- Extract upstream triage reference to `docs/UPSTREAM_TRIAGE.md` and simplify developer guide in `AGENTS.md`
- Clarify changelog entries with explicit change descriptions and full upstream issue links

## [0.24.0] - 2026-08-25

### Bug Fixes

- Fix --dereference --sort=size
- Carry file sizes to next unit at threshold ([eza#1908](https://github.com/eza-community/eza/issues/1908))
- Hyperlink full explicit paths ([eza#1907](https://github.com/eza-community/eza/issues/1907))
- Prevent --classify from consuming positional file paths ([eza#1894](https://github.com/eza-community/eza/issues/1894))
- Prevent default flags from triggering strict mode conflicts ([eza#1882](https://github.com/eza-community/eza/issues/1882))
- Require equals for optional value flags --icons and --hyperlink ([eza#1880](https://github.com/eza-community/eza/issues/1880), [eza#1865](https://github.com/eza-community/eza/issues/1865))
- Support formatting pre-unix epoch timestamps without panic ([eza#1826](https://github.com/eza-community/eza/issues/1826))
- Return error instead of panicking on non-UTF-8 --time-style value ([eza#1848](https://github.com/eza-community/eza/issues/1848))
- Fix cross-platform test assertions and format workflow yaml
- Configure USERPROFILE alongside HOME for Windows test environments
- Prefix unused meta_obj variable in Windows targets
- Gate POSIX group tests to unix platforms
- Gate length_test module to unix platforms
- Gate Unix path assertions in config and hyperlink tests
- Account for Windows FILETIME resolution in pre-epoch tests
- Account for Windows filesystem limitations in the JSON output tests
- Gate POSIX special character filenames to unix platforms
- Allow unused imports in m1 tests on non-unix targets
- Ensure ThemeConfig::to_theme returns defaults when location is not readable
- Use git2 Repository for sandboxed git integration tests
- Treat empty-target symlinks as broken symlinks rather than directories ([eza#1716](https://github.com/eza-community/eza/issues/1716))
- Allow unused items on non-unix targets in symlink and recurse tests
- Ensure /dev/null as stdin without --stdin flag defaults to positional args ([eza#1726](https://github.com/eza-community/eza/issues/1726))
- Support --across sorting in --long --grid view ([eza#1647](https://github.com/eza-community/eza/issues/1647))
- Fix -Ta max recurse handling by ignoring all_all entries ([eza#1695](https://github.com/eza-community/eza/issues/1695))
- Detect mounts even without /proc using device ID fallback ([eza#1742](https://github.com/eza-community/eza/issues/1742))
- Make LSR_COLORS/EZA_COLORS=reset clear built-in styles ([eza#1718](https://github.com/eza-community/eza/issues/1718))
- Prevent standard LS_COLORS indicators from parsing as extensions ([eza#1856](https://github.com/eza-community/eza/issues/1856))
- Separate -F and --classify in zsh completion ([eza#1780](https://github.com/eza-community/eza/issues/1780), [eza#1825](https://github.com/eza-community/eza/issues/1825))
- Decouple icons=auto terminal detection from COLUMNS ([eza#1849](https://github.com/eza-community/eza/issues/1849), [eza#1843](https://github.com/eza-community/eza/issues/1843))
- Align sort aliases so newest/new sorts newest-first ([eza#1853](https://github.com/eza-community/eza/issues/1853))
- Round before unit-threshold check in size and blocks rendering
- Handle non-Unicode paths when reorienting on Windows
- Percent-encode unsafe URI path characters in hyperlinks
- Use nixfmt instead of deprecated nixfmt-rfc-style alias
- Require explicit --stdin flag to read filenames from standard input
- Pin palette_derive directly to keep by_address out
- Substitute version string in mangen recipe
- Validate custom --time-style format strings up front
- Ignore stream errors instead of panicking
- Keep --only-files working under tree recursion
- Render timestamps with their historical zone offsets
- Keep unit colours outside the size gradient
- Exclude parent directory from recursive size calculations
- Deduplicate hardlinks during recursive directory size calculation
- Suppress symlink targets in one-line and piped mode
- Suppress positional directory expansion when only-files flag is set
- Evaluate block comment openers before line comment tokens
- Remove legacy windows underscore prefix hidden filter
- Add bounded retry cap to avoid infinite loop on ERANGE
- Ensure recursive size tracking is portable on stable windows toolchains
- Remove unused windows MetadataExt imports and simplify error mapping
- Inspect symlink git status directly without dereferencing target
- Sort positional CLI arguments according to active sort field
- Prevent .git directory from being treated as sub-repository under --git-repos
- Display gitignored target directories and support --no-git override
- Make path-sort case fixture locale- and filesystem-independent
- Attribute icon spacing errors to the variable that was read
- Exit with PERMISSION_DENIED when directories are skipped
- Add the flags missing from the static shells
- Resync the eza compatibility copies and stop double-claiming
- Stop drawing connectors for levels that have no row
- Keep the size-column helper outside the unix gate
- Close the branch on the last archive entry
- Require an equals sign for optional flag values
- Mark files a lone `*` in .gitignore hides
- Quote file names so a shell reads them back
- Complete equals-only values behind the sign in bash
- Gate the fish value lists on an equals sign
- Stop nushell rewriting the equals-only flags
- Complete equals-only values as whole words in pwsh
- Point the generator at the binary this project builds
- Spell out the equals-only flags in the generator config
- Match LS_COLORS file extensions case-insensitively
- Support discrete fixed color scale for file age
- Fix CJK month padding, December width, and date ordering
- Follow the link when stating a path that ends in a dot
- Confirm an exotic readdir file type with a stat
- Measure the size gradient in orders of magnitude
- Generate trycmd cases for the binary this project builds
- Let --all reach the hidden files the code walk counts
- Honour the bl entry for the allocated-size column

### Documentation

- Clean up branding and translate all docs to English
- Replace all eza occurrences with lsr in README and INSTALL
- Update --dereference description for sorting
- Add lsr manual pages and update build recipes
- Add granular commit rule to AGENTS.md
- Document --classify, and rewrite the --color and --color-scale entries
- Document --print-total and add it to the PowerShell completions
- Document --json in the man pages
- Add --json option to README.md
- Update documentation and man pages for ported features
- Sync guide with current architecture and test layers
- Document Nix binary cache with CI benchmarks
- Fix misspellings in doc comments and trace log
- Use classic cross-page notation in see-also sections
- Drop the unimplemented archive inspection claim
- Add a JSON schema for theme.yml
- Record multi-OS porting lessons from PR #32
- Remove obsolete TEST_INFRA.md
- Refresh readme with comprehensive cli options and clean styling
- Document symlink target suppression in oneline view
- Document Gw worktree branch colour and schema key
- List git-glyphs flag, path sort aliases, and glob updates
- Replace upstream package instructions with working ones
- Route vulnerability reports to this repository
- Direct enforcement reports to this project's maintainer
- Rebrand the contributor guide from eza to lsr
- Credit the exa and eza lineage
- Document --follow-symlinks
- Correct --ignore-glob-ci and document --spacing and --tags
- Correct the struct name and completion paths
- Record the 0.24.0-alpha.1 development series
- Record which upstream PRs are declined, and why
- Drop a duplicated flag entry and correct the config search order
- Record the EZA_WINDOWS_ATTRIBUTES fallback
- Drop the eza-named man page sources
- Write down the rules powertest.yaml has to follow
- Move the multi-OS porting lessons out of the repo
- Record what the upstream issue sweep found
- Record the upstream feature-issue sweep
- Correct the sweep entries this branch settled
- Record the icon work and stop over-claiming on 558
- Note that nix flake check cannot pass on macOS

### Features

- Initialize lsr - ls in Rust with extended features
- Add --sort=blocks option
- Percent-encode hyperlink URIs, keep filtered files out of the colour scale, add Odin to the LOC engine, clamp --width, and restore -b/-B precedence ([eza#1916](https://github.com/eza-community/eza/issues/1916), [eza#1917](https://github.com/eza-community/eza/issues/1917), [eza#1911](https://github.com/eza-community/eza/issues/1911), [eza#1909](https://github.com/eza-community/eza/issues/1909), [eza#1906](https://github.com/eza-community/eza/issues/1906))
- Support ls-compatible -t sorting without field ([eza#1915](https://github.com/eza-community/eza/issues/1915))
- Add syntax-highlighted colors to cli help ([eza#1884](https://github.com/eza-community/eza/issues/1884))
- Honor child git repository .gitignore rules during recursive traversal ([eza#1808](https://github.com/eza-community/eza/issues/1808))
- Add --print-total flag to display total entry counts ([eza#1851](https://github.com/eza-community/eza/issues/1851))
- Add path sort field for full path sorting ([eza#1836](https://github.com/eza-community/eza/issues/1836))
- Add --json structured JSON output format ([eza#1898](https://github.com/eza-community/eza/issues/1898))
- Decode com.apple.ResourceFork extended attributes on macOS ([eza#1541](https://github.com/eza-community/eza/issues/1541))
- Display mount root path alongside mount info ([eza#1463](https://github.com/eza-community/eza/issues/1463))
- Support directorynames styling in theme.yml ([eza#1806](https://github.com/eza-community/eza/issues/1806))
- Add Apple icon for macOS Icon\r files ([eza#1824](https://github.com/eza-community/eza/issues/1824))
- Add relative-recent time style support ([eza#1731](https://github.com/eza-community/eza/issues/1731))
- Support tilde expansion in config and theme paths ([eza#1852](https://github.com/eza-community/eza/issues/1852), [eza#1810](https://github.com/eza-community/eza/issues/1810))
- Automatically imply group column when smart-group is active ([eza#1854](https://github.com/eza-community/eza/issues/1854))
- Add Janet language support in LOC engine and icons ([eza#1711](https://github.com/eza-community/eza/issues/1711))
- Support case-insensitive ignore glob matching ([eza#1803](https://github.com/eza-community/eza/issues/1803))
- Fix --level depth limit with explicit path arguments ([eza#1717](https://github.com/eza-community/eza/issues/1717))
- Support multi-codepoint emojis in theme.yml glyph fields ([eza#1655](https://github.com/eza-community/eza/issues/1655))
- Add --spacing parameter to configure column spacing ([eza#1558](https://github.com/eza-community/eza/issues/1558))
- Add bicep and slnx extension icons ([eza#1747](https://github.com/eza-community/eza/issues/1747), [eza#1722](https://github.com/eza-community/eza/issues/1722))
- Respect system/user/XDG settings for special directory icons ([eza#1679](https://github.com/eza-community/eza/issues/1679))
- Add support for macOS color tags on macOS and other systems ([eza#1631](https://github.com/eza-community/eza/issues/1631))
- Decode Linux security.capability extended attributes ([eza#1624](https://github.com/eza-community/eza/issues/1624))
- Add Ada language support and filetype mappings ([eza#1606](https://github.com/eza-community/eza/issues/1606))
- Add Dev directory, .eclass, and .astro Nerd Font icons ([eza#1626](https://github.com/eza-community/eza/issues/1626), [eza#1759](https://github.com/eza-community/eza/issues/1759), [eza#1074](https://github.com/eza-community/eza/issues/1074))
- Accept 'r', 'm', and 'mod' as aliases for --time modified ([eza#1775](https://github.com/eza-community/eza/issues/1775))
- Add LSR_MAX_LUMINANCE env var like LSR_MIN_LUMINANCE ([eza#1380](https://github.com/eza-community/eza/issues/1380))
- Make hyperlinks usable inside a WSL environment ([eza#925](https://github.com/eza-community/eza/issues/925))
- Add --no-symlink-targets flag ([eza#1805](https://github.com/eza-community/eza/issues/1805))
- Distinguish mount point directories with 'D' indicator ([eza#1741](https://github.com/eza-community/eza/issues/1741))
- Add --summary flag to display total counts summary ([eza#1709](https://github.com/eza-community/eza/issues/1709))
- Implement --since time-based file filtering flag ([eza#1687](https://github.com/eza-community/eza/issues/1687))
- Add -S / --blocks flag for filesystem block counts ([eza#1667](https://github.com/eza-community/eza/issues/1667))
- Add --show-dotfiles flag
- Classify cb7 comic archives as images
- Add westwood game asset extension icons
- Add --utc flag and timezone abbreviations for %Z
- Support --total-size on Windows
- Add --mime-types flag for MIME-based file type inspection
- Support locale-aware unicode sorting with icu collator
- Allow overriding default file and directory icons in theme
- Normalize -t argument to sort by age
- Restore colour-scale compatibility aliases
- Paint classify indicators with the punctuation style
- Render themed icons when colours are disabled
- Support ln=target in LS_COLORS
- Add --quotes flag and quoting-style environment variable
- Add --cachedir-ignore to hide CACHEDIR.TAG directories
- Add --no-extended to hide the xattr marker
- Classify Android file types
- Report executable files via PATHEXT
- Highlight Btrfs subvolume directories
- Add --warn-hidden to report filtered-out entries
- Add --ignore-submodule-contents to prune recursion
- Add --inspect-archives for tar archives
- List tar entries below the archive in long view
- Synchronize recursive directory size with active dotfile filter
- Support path-aware ignore glob patterns containing directory separators
- Add relative-path aliases for path sort field
- Detect git worktrees and provide distinct branch styling
- Add --git-glyphs flag for Nerd Font status icons
- Colour archive entry names by file type
- Expand the wildcards the shell leaves alone
- Honour the LS_COLORS ca entry for file capabilities
- Add a lexicographic name sort
- Honour the mh entry for multiply-linked files
- Let a listing skip the empty-directory check

### Miscellaneous Tasks

- Cache flake env with nix-direnv
- Move cmake and libz-dev to build-packages
- Bump actions to node24-compatible versions
- Remove sponsor routing pointing at the upstream maintainer
- Ignore lsr build artefacts instead of eza ones
- Rename nix/eza.nix to nix/lsr.nix
- Drop the loc and code entries that have no snapshots
- Update uutils_term_grid to 0.8.0
- Name this package lsr where the name is ours
- Drop the powertest input nothing consumes

### Performance

- Look up sibling files in constant time ([eza#1905](https://github.com/eza-community/eza/issues/1905))
- Scope git status queries to listed file paths ([eza#1899](https://github.com/eza-community/eza/issues/1899))
- Streamline flake checks and add inspect-archives to buildFeatures
- Stop reading a whole directory to ask whether it is empty
- Filter mount points by name before canonicalising
- Only walk inside untracked directories when the listing shows them
- Buffer stdout instead of writing one line at a time
- Stop stating every file to pick a colour there is none of

### Refactor

- Rename HTML5/CSS3 icon consts to LANG_HTML/LANG_CSS
- Rename GitColours::new to added
- Replace legacy eza references with lsr across codebase
- Build the case-insensitive match options once
- Drop the apply_time_gradient shim

### Styling

- Format codebase with cargo fmt
- Format tests with cargo fmt
- Apply cargo fmt
- Apply cargo fmt and settle new filter-field literals
- Apply rustfmt across modified files
- Replace map_or with is_ok_and for idiomatic rust clippy compliance
- Look up legacy variables in the documented order
- Simplify directory recursion error propagation

### Testing

- Add an adversarial suite over the long-view and tree flags
- Add comprehensive adversarial stress test suites for upstream ports
- Guard version substitution and page notation
- Force colours off in the symlink challenger harness
- Guard generated trycmd suites and update snapshots for lsr
- Add adversarial challenger test suites for total size calculations
- Use portable RecSizeFileId in adversarial test oracle
- Gate unix-specific hardlink deduplication tests on unix
- Add the tiered end-to-end suites: features, boundaries, combinations, workloads
- Gate unix-only index helpers behind cfg(unix)
- Consolidate recsize stress suites into one module
- Curate cross-feature suites into single combination module
- Accept windows path separators in combination assertions
- Make worktree status assertions environment-robust
- Normalize path separators before asserting on output
- Gate directory mtime sorting case to unix targets
- Refresh the nix-only snapshots left stale by earlier changes
- Add the remaining --help lines missing from the powertest snapshot
- Guard the primary zsh completion, not the legacy copy
- Replace assertions that cannot fail
- Keep the powertest snapshots and the tree assertion portable
- Let the tracked-file case compile and run on Windows
- Stop the generated suites from passing without running
- Guard the equals form across every backend
- Leave the live bash check out on Windows
- Allow the live bash check to skip inside Nix
- Adopt the generated spelling for the equals cases
- Guard the generator config against both drifts
- Match the binary settings line by line
- Cover the CJK date ordering itself
- Pin the width the dependency bump fixed
- Refresh the two grid snapshots the tighter packing changed
- Cover both path defects on Windows
- Refuse to set a variable MockVars has no field for
- Stamp the fixture just before it is read

### Build

- Shellcheck the primary bash completion
- Rebrand the deb packaging script to lsr
- Rebrand the release and binary recipes

### Ci

- Configure modern GitHub Actions CI matrix for PRs and push
- Optimize REUSE linter and parallelize CI jobs
- Integrate Cachix binary cache for nix flake validation
- Add weekly cold-build canary without binary substitution
- Skip Rust and Nix jobs when their paths are untouched
- Trigger the nix job for changes that can break it
- Run the test job when man pages, completions, or docs change
- Build with the shipped feature set instead of --all-features
- Add a manual probe for the Windows-only upstream reports
- Format the Windows probe workflow
- Add a manual Linux probe for listing syscall counts
- Add a manual probe for the slow-tree report
- Time a tree the size of a built checkout in the probe
- Add a manual probe for the --git listing cost

## [0.24.0-alpha.1] - 2026-08-23

First development series of `lsr`, forked from eza v0.23.5. The bulk of
this work is ports of open eza pull requests and issues, rewritten against
this tree; upstream references are recorded in the pull request bodies.

### Features

- Initialize lsr - ls in Rust with extended features
- Add --sort=blocks option
- Percent-encode hyperlink URIs, keep filtered files out of the colour scale, add Odin to the LOC engine, clamp --width, and restore -b/-B precedence ([eza#1916](https://github.com/eza-community/eza/issues/1916), [eza#1917](https://github.com/eza-community/eza/issues/1917), [eza#1911](https://github.com/eza-community/eza/issues/1911), [eza#1909](https://github.com/eza-community/eza/issues/1909), [eza#1906](https://github.com/eza-community/eza/issues/1906))
- Support ls-compatible -t sorting without field ([eza#1915](https://github.com/eza-community/eza/issues/1915))
- Add syntax-highlighted colors to cli help ([eza#1884](https://github.com/eza-community/eza/issues/1884))
- Honor child git repository .gitignore rules during recursive traversal ([eza#1808](https://github.com/eza-community/eza/issues/1808))
- Add --print-total flag to display total entry counts ([eza#1851](https://github.com/eza-community/eza/issues/1851))
- Add path sort field for full path sorting ([eza#1836](https://github.com/eza-community/eza/issues/1836))
- Add --json structured JSON output format ([eza#1898](https://github.com/eza-community/eza/issues/1898))
- Decode com.apple.ResourceFork extended attributes on macOS ([eza#1541](https://github.com/eza-community/eza/issues/1541))
- Display mount root path alongside mount info ([eza#1463](https://github.com/eza-community/eza/issues/1463))
- Support directorynames styling in theme.yml ([eza#1806](https://github.com/eza-community/eza/issues/1806))
- Add Apple icon for macOS Icon\r files ([eza#1824](https://github.com/eza-community/eza/issues/1824))
- Add relative-recent time style support ([eza#1731](https://github.com/eza-community/eza/issues/1731))
- Support tilde expansion in config and theme paths ([eza#1852](https://github.com/eza-community/eza/issues/1852), [eza#1810](https://github.com/eza-community/eza/issues/1810))
- Automatically imply group column when smart-group is active ([eza#1854](https://github.com/eza-community/eza/issues/1854))
- Add Janet language support in LOC engine and icons ([eza#1711](https://github.com/eza-community/eza/issues/1711))
- Support case-insensitive ignore glob matching ([eza#1803](https://github.com/eza-community/eza/issues/1803))
- Fix --level depth limit with explicit path arguments ([eza#1717](https://github.com/eza-community/eza/issues/1717))
- Support multi-codepoint emojis in theme.yml glyph fields ([eza#1655](https://github.com/eza-community/eza/issues/1655))
- Add --spacing parameter to configure column spacing ([eza#1558](https://github.com/eza-community/eza/issues/1558))
- Add bicep and slnx extension icons ([eza#1747](https://github.com/eza-community/eza/issues/1747), [eza#1722](https://github.com/eza-community/eza/issues/1722))
- Respect system/user/XDG settings for special directory icons ([eza#1679](https://github.com/eza-community/eza/issues/1679))
- Add support for macOS color tags on macOS and other systems ([eza#1631](https://github.com/eza-community/eza/issues/1631))
- Decode Linux security.capability extended attributes ([eza#1624](https://github.com/eza-community/eza/issues/1624))
- Add Ada language support and filetype mappings ([eza#1606](https://github.com/eza-community/eza/issues/1606))
- Add Dev directory, .eclass, and .astro Nerd Font icons ([eza#1626](https://github.com/eza-community/eza/issues/1626), [eza#1759](https://github.com/eza-community/eza/issues/1759), [eza#1074](https://github.com/eza-community/eza/issues/1074))
- Accept 'r', 'm', and 'mod' as aliases for --time modified ([eza#1775](https://github.com/eza-community/eza/issues/1775))
- Add LSR_MAX_LUMINANCE env var like LSR_MIN_LUMINANCE ([eza#1380](https://github.com/eza-community/eza/issues/1380))
- Make hyperlinks usable inside a WSL environment ([eza#925](https://github.com/eza-community/eza/issues/925))
- Add --no-symlink-targets flag ([eza#1805](https://github.com/eza-community/eza/issues/1805))
- Distinguish mount point directories with 'D' indicator ([eza#1741](https://github.com/eza-community/eza/issues/1741))
- Add --summary flag to display total counts summary ([eza#1709](https://github.com/eza-community/eza/issues/1709))
- Implement --since time-based file filtering flag ([eza#1687](https://github.com/eza-community/eza/issues/1687))
- Add -S / --blocks flag for filesystem block counts ([eza#1667](https://github.com/eza-community/eza/issues/1667))
- Add --show-dotfiles flag
- Classify cb7 comic archives as images
- Add westwood game asset extension icons
- Add --utc flag and timezone abbreviations for %Z
- Support --total-size on Windows
- Add --mime-types flag for MIME-based file type inspection
- Support locale-aware unicode sorting with icu collator
- Allow overriding default file and directory icons in theme
- Normalize -t argument to sort by age
- Restore colour-scale compatibility aliases
- Paint classify indicators with the punctuation style
- Render themed icons when colours are disabled
- Support ln=target in LS_COLORS
- Add --quotes flag and quoting-style environment variable
- Add --cachedir-ignore to hide CACHEDIR.TAG directories
- Add --no-extended to hide the xattr marker
- Classify Android file types
- Report executable files via PATHEXT
- Highlight Btrfs subvolume directories
- Add --warn-hidden to report filtered-out entries
- Add --ignore-submodule-contents to prune recursion
- Add --inspect-archives for tar archives
- List tar entries below the archive in long view
- Synchronize recursive directory size with active dotfile filter
- Support path-aware ignore glob patterns containing directory separators
- Add relative-path aliases for path sort field
- Detect git worktrees and provide distinct branch styling
- Add --git-glyphs flag for Nerd Font status icons

### Bug Fixes

- Fix --dereference --sort=size
- Carry file sizes to next unit at threshold ([eza#1908](https://github.com/eza-community/eza/issues/1908))
- Hyperlink full explicit paths ([eza#1907](https://github.com/eza-community/eza/issues/1907))
- Prevent --classify from consuming positional file paths ([eza#1894](https://github.com/eza-community/eza/issues/1894))
- Prevent default flags from triggering strict mode conflicts ([eza#1882](https://github.com/eza-community/eza/issues/1882))
- Require equals for optional value flags --icons and --hyperlink ([eza#1880](https://github.com/eza-community/eza/issues/1880), [eza#1865](https://github.com/eza-community/eza/issues/1865))
- Support formatting pre-unix epoch timestamps without panic ([eza#1826](https://github.com/eza-community/eza/issues/1826))
- Return error instead of panicking on non-UTF-8 --time-style value ([eza#1848](https://github.com/eza-community/eza/issues/1848))
- Fix cross-platform test assertions and format workflow yaml
- Configure USERPROFILE alongside HOME for Windows test environments
- Prefix unused meta_obj variable in Windows targets
- Gate POSIX group tests to unix platforms
- Gate length_test module to unix platforms
- Gate Unix path assertions in config and hyperlink tests
- Account for Windows FILETIME resolution in pre-epoch tests
- Account for Windows filesystem limitations in the JSON output tests
- Gate POSIX special character filenames to unix platforms
- Allow unused imports in m1 tests on non-unix targets
- Ensure ThemeConfig::to_theme returns defaults when location is not readable
- Use git2 Repository for sandboxed git integration tests
- Treat empty-target symlinks as broken symlinks rather than directories ([eza#1716](https://github.com/eza-community/eza/issues/1716))
- Allow unused items on non-unix targets in symlink and recurse tests
- Ensure /dev/null as stdin without --stdin flag defaults to positional args ([eza#1726](https://github.com/eza-community/eza/issues/1726))
- Support --across sorting in --long --grid view ([eza#1647](https://github.com/eza-community/eza/issues/1647))
- Fix -Ta max recurse handling by ignoring all_all entries ([eza#1695](https://github.com/eza-community/eza/issues/1695))
- Detect mounts even without /proc using device ID fallback ([eza#1742](https://github.com/eza-community/eza/issues/1742))
- Make LSR_COLORS/EZA_COLORS=reset clear built-in styles ([eza#1718](https://github.com/eza-community/eza/issues/1718))
- Prevent standard LS_COLORS indicators from parsing as extensions ([eza#1856](https://github.com/eza-community/eza/issues/1856))
- Separate -F and --classify in zsh completion ([eza#1780](https://github.com/eza-community/eza/issues/1780), [eza#1825](https://github.com/eza-community/eza/issues/1825))
- Decouple icons=auto terminal detection from COLUMNS ([eza#1849](https://github.com/eza-community/eza/issues/1849), [eza#1843](https://github.com/eza-community/eza/issues/1843))
- Align sort aliases so newest/new sorts newest-first ([eza#1853](https://github.com/eza-community/eza/issues/1853))
- Round before unit-threshold check in size and blocks rendering
- Handle non-Unicode paths when reorienting on Windows
- Percent-encode unsafe URI path characters in hyperlinks
- Use nixfmt instead of deprecated nixfmt-rfc-style alias
- Require explicit --stdin flag to read filenames from standard input
- Pin palette_derive directly to keep by_address out
- Substitute version string in mangen recipe
- Validate custom --time-style format strings up front
- Ignore stream errors instead of panicking
- Keep --only-files working under tree recursion
- Render timestamps with their historical zone offsets
- Keep unit colours outside the size gradient
- Exclude parent directory from recursive size calculations
- Deduplicate hardlinks during recursive directory size calculation
- Suppress symlink targets in one-line and piped mode
- Suppress positional directory expansion when only-files flag is set
- Evaluate block comment openers before line comment tokens
- Remove legacy windows underscore prefix hidden filter
- Add bounded retry cap to avoid infinite loop on ERANGE
- Ensure recursive size tracking is portable on stable windows toolchains
- Remove unused windows MetadataExt imports and simplify error mapping
- Inspect symlink git status directly without dereferencing target
- Sort positional CLI arguments according to active sort field
- Prevent .git directory from being treated as sub-repository under --git-repos
- Display gitignored target directories and support --no-git override
- Make path-sort case fixture locale- and filesystem-independent
- Attribute icon spacing errors to the variable that was read
- Exit with PERMISSION_DENIED when directories are skipped
- Add the flags missing from the static shells
- Resync the eza compatibility copies and stop double-claiming

### Documentation

- Clean up branding and translate all docs to English
- Replace all eza occurrences with lsr in README and INSTALL
- Update --dereference description for sorting
- Add lsr manual pages and update build recipes
- Add granular commit rule to AGENTS.md
- Document --classify, and rewrite the --color and --color-scale entries
- Document --print-total and add it to the PowerShell completions
- Document --json in the man pages
- Add --json option to README.md
- Update documentation and man pages for ported features
- Sync guide with current architecture and test layers
- Document Nix binary cache with CI benchmarks
- Fix misspellings in doc comments and trace log
- Use classic cross-page notation in see-also sections
- Drop the unimplemented archive inspection claim
- Add a JSON schema for theme.yml
- Record multi-OS porting lessons from PR #32
- Remove obsolete TEST_INFRA.md
- Refresh readme with comprehensive cli options and clean styling
- Document symlink target suppression in oneline view
- Document Gw worktree branch colour and schema key
- List git-glyphs flag, path sort aliases, and glob updates
- Replace upstream package instructions with working ones
- Route vulnerability reports to this repository
- Direct enforcement reports to this project's maintainer
- Rebrand the contributor guide from eza to lsr
- Credit the exa and eza lineage
- Document --follow-symlinks
- Correct --ignore-glob-ci and document --spacing and --tags
- Correct the struct name and completion paths

### Performance

- Look up sibling files in constant time ([eza#1905](https://github.com/eza-community/eza/issues/1905))
- Scope git status queries to listed file paths ([eza#1899](https://github.com/eza-community/eza/issues/1899))
- Streamline flake checks and add inspect-archives to buildFeatures

### Refactor

- Rename HTML5/CSS3 icon consts to LANG_HTML/LANG_CSS
- Rename GitColours::new to added
- Replace legacy eza references with lsr across codebase

### Styling

- Format codebase with cargo fmt
- Format tests with cargo fmt
- Apply cargo fmt
- Apply cargo fmt and settle new filter-field literals
- Apply rustfmt across modified files
- Replace map_or with is_ok_and for idiomatic rust clippy compliance
- Look up legacy variables in the documented order

### Testing

- Add an adversarial suite over the long-view and tree flags
- Add comprehensive adversarial stress test suites for upstream ports
- Guard version substitution and page notation
- Force colours off in the symlink challenger harness
- Guard generated trycmd suites and update snapshots for lsr
- Add adversarial challenger test suites for total size calculations
- Use portable RecSizeFileId in adversarial test oracle
- Gate unix-specific hardlink deduplication tests on unix
- Add the tiered end-to-end suites: features, boundaries, combinations, workloads
- Gate unix-only index helpers behind cfg(unix)
- Consolidate recsize stress suites into one module
- Curate cross-feature suites into single combination module
- Accept windows path separators in combination assertions
- Make worktree status assertions environment-robust
- Normalize path separators before asserting on output
- Gate directory mtime sorting case to unix targets
- Guard the primary zsh completion, not the legacy copy

### Continuous Integration

- Configure modern GitHub Actions CI matrix for PRs and push
- Optimize REUSE linter and parallelize CI jobs
- Integrate Cachix binary cache for nix flake validation
- Add weekly cold-build canary without binary substitution
- Skip Rust and Nix jobs when their paths are untouched
- Run the test job when man pages, completions, or docs change
- Build with the shipped feature set instead of --all-features

### Build System

- Shellcheck the primary bash completion
- Rebrand the deb packaging script to lsr
- Rebrand the release and binary recipes

### Miscellaneous Tasks

- Cache flake env with nix-direnv
- Move cmake and libz-dev to build-packages
- Bump actions to node24-compatible versions
- Remove sponsor routing pointing at the upstream maintainer
- Ignore lsr build artefacts instead of eza ones
- Rename nix/eza.nix to nix/lsr.nix

## [0.23.5] - 2026-07-09

### Bug Fixes

- Update cargo/nix deps
- Fix yaml icon
- Color code parsing in theme.yml
- Use secret GitHub token to avoid rate limiting
- Enable powertest tests in the CI
- Update integration tests
- Ignore extensions for directories when sorting
- Satisfy newer clippy and stabilise powertest.yaml
- Adapt Windows git2 path handling and refresh --help powertest

### Documentation

- Update Fedora install instructions

### Features

- Use Clap instead of manual cli args parsing
- Use version string from file for --version flag
- Add csv icon
- Implement `--hyperlink=auto`
- Add lines-of-code counting and summary
- Add --short-nix to abbreviate Nix store hashes

### Miscellaneous Tasks

- Apply reviewer (ariasuni) supplied patch
- Upgrade OpenBSD to 7.8 in CI.
- Update CODEOWNERS to remove stale entries
- Update crates, Rust version and flake.lock
- Fix a few Clippy warnings
- Clean global lint attributes and remove `clippy::pedantic`
- Remove some leftover, unused code
- Replace #[allow(unused)] by `#[cfg(unix)]` when appropriate
- Update to Rust edition 2024
- Update .git-blame-ignore-revs
- Update issue template labels

### Security

- Bump crossbeam-epoch 0.9.18 -> 0.9.20
- Bump git2 0.20 -> 0.21

### Testing

- Update time in long_time_style_relative_nix.stdout
- Update powertests
- Check sort by extension

### Build

- 1.82 -> 1.83
- Bump actions/checkout from 4 to 6
- Palette v0.7.6 -> v0.7.5 (again)
- Fix yamlfmt exclude pattern in treefmt.nix
- Bump plist 1.8.0 -> 1.10.0

### Ci

- Use rust 1.82 (required by cargo-hack)
- Bump FreeBSD version.
- Relax warnings for OpenBSD.
- Let curl/git installation update dependencies

## [0.23.4] - 2025-10-03

### Bug Fixes

- Update nixpkgs/cargo dependencies

### Miscellaneous Tasks

- Eza v0.23.4 changelogs, version bump

## [0.23.3] - 2025-09-14

### Documentation

- Corrected "user_executable_file" option 

### Features

- Update flake inputs

### Miscellaneous Tasks

- Update snapcraft manifest for core24
- Eza v0.23.3 changelogs, version bump

### Build

- Update cargo deps

## [0.23.2] - 2025-09-06

### Miscellaneous Tasks

- Eza v0.23.2 changelogs, version bump

### Styling

- Update nix style

### Build

- Update cargo
- Update flake

## [0.23.1] - 2025-08-31

### Bug Fixes

- Restore unsafe blocks for libc major/minor device id
- `cargo deb` metadata to `LICENSE.txt`

### Documentation

- Improve man page description of flags with default values
- "default behavior" means eza's default behavior, not an option's default value

### Features

- Added completion

### Miscellaneous Tasks

- Eza v0.23.1 changelogs, version bump

### Build

- Cargo bump 2025-07-19
- Flake bump 2025-07-19

## [0.23.0] - 2025-07-18

### Bug Fixes

- [**breaking**] Make --grid work when not in TTY
- [**breaking**] Stdin behavior

### Documentation

- Add `--smart-group` option to README

### Features

- Add icons for changelog and todo files
- Use CHANGES icon for CHANGELOG as well

### Miscellaneous Tasks

- Remove unused dependency
- Eza v0.23.0 changelogs, version bump

## [0.22.1] - 2025-07-12

### Bug Fixes

- Replace default_input_path check with "." check

### Documentation

- "cheks" should be "checks"

### Features

- [**breaking**] Define -d/--treat-dirs-as-files behavior, tests
- Refresh icon set with new glyphs and additions

### Miscellaneous Tasks

- Eza v0.22.0 changelogs, version bump
- Eza v0.22.1 changelogs, version bump

### Build

- Bump phf from 0.11.3 to 0.12.1
- Cargo bump 2025-07-03
- Flake bump 2025-07-03
- Bump windows-sys from 0.59.0 to 0.60.2

### Ci

- Automate dependency updates

## [0.21.6] - 2025-06-26

### Documentation

- Add missing --absolute option to man page

### Features

- Add prettier icon for `.prettierrc.{json,json5,toml,yaml,yml}`

### Miscellaneous Tasks

- Upgrade FreeBSD to 14.3-RELEASE in unit tests workflow
- Eza v0.21.6 changelogs, version bump

### Build

- Bump libc from 0.2.172 to 0.2.174
- Cargo bump 2025-06-26
- Flake bump 2025-06-26

## [0.21.5] - 2025-06-20

### Bug Fixes

- Use OpenBSD 7.7 that has MSRV, instead of 7.6
- Excessive open file descriptors
- Typo
- Impl desirable behaviour for unreadables
- Unreadables format style
- Clippy warnings
- Missing word in comment

### Miscellaneous Tasks

- Eza v0.21.5 changelogs, version bump

### Styling

- Fix various clippy warnings for rust 1.86
- Remove unnecessary semicolon

## [0.21.4] - 2025-05-30

### Bug Fixes

- Escape spaces in file path to make them work correctly
- List inside working dir with `--list-dirs` and no path passed
- Ignore incorrect Unicode path instead of crashing on Windows

### Miscellaneous Tasks

- Add Visual Studio icon for *.suo
- Add swift icon for *.xcplayground
- Add dropbox icon
- Eza v0.21.4 changelogs, version bump

### Refactor

- Clippy lints

### Styling

- Update formatting

### Build

- Flake bump 2025-05-29
- Cargo bump 2025-05-29
- 1.81 -> 1.82

## [0.21.3] - 2025-05-02

### Features

- Add support for .ipynb file icons

### Miscellaneous Tasks

- Eza v0.21.3 changelogs, version bump

### Styling

- Unbreak formatting

### Build

- Bump DeterminateSystems/nix-installer-action from 16 to 17
- Cargo bump 2025-05-01
- Flake bump 2025-05-01

## [0.21.2] - 2025-04-25

### Bug Fixes

- Make clippy work again

### Documentation

- Update Fedora install instructions for Fedora 42
- Specify perf improvements

### Features

- Remove dependency on once_cell

### Miscellaneous Tasks

- Add icon for '.stowrc' files
- Eza v0.21.2 changelogs, version bump

### Performance

- Use a hashmap when possible for file extension matching

### Styling

- Clean up glob matching code

### Build

- Bump uutils_term_grid from 0.6.0 to 0.7.0

## [0.21.1] - 2025-04-19

### Bug Fixes

- Don’t truncate branch name
- Hi extension icon wasnt working as it was in the wrong aray

### Documentation

- Update README.md
- Add crates.io link for README.md badge

### Miscellaneous Tasks

- Add MS DOS icon for *.com
- Add ruby icon for config.ru, Gemfile, Gemfile.lock, procfile, rake, rakefile and change ruby icon
- Add python icon for *.pxd and *.pyx
- Add markdown icon for *.mdx
- Add fsharp icon for *.f# and *.fsscript
- Add clojure icon for *.cljc and *.edn
- Eza v0.21.1 changelogs, version bump

### Build

- Flake bump 2025-04-19
- Cargo bump 2025-04-19

## [0.21.0] - 2025-03-31

### Bug Fixes

- Flake bump 2025-03-20
- Remove unnescesarry unsafe blocks for libc major/minor device id
- Unwrap -> expect on libc deviceid calls
- Formatting issue
- Fix unused PermissionsPlus fields

### Miscellaneous Tasks

- Eza v0.21.0 changelogs, version bump

### Build

- Cargo deps 2025-03-20
- [**breaking**] Change MSRV 1.78.0 -> 1.81.0
- Bump flake deps 2025-03-30
- Bump cargo deps 2025-03-30

## [0.20.24] - 2025-03-13

### Bug Fixes

- Make temp files visible on white background

### Documentation

- More precise temp files color description

### Features

- Add `.exercism` folder icon
- Add `.ocamlinit` icon
- Add `.opam` folder icon

### Miscellaneous Tasks

- Add gcloud icon for .gcloudignore
- Add vim icon for .gvimrc, _vimrc and _gvimrc
- Add fennel icon for ~/.fennelrc and ~/.config/fennel/fennelrc
- Eza v0.20.24 changelogs, version bump

### Build

- Bump once_cell from 1.20.3 to 1.21.0
- Bump terminal_size from 0.4.1 to 0.4.2
- Bump serde from 1.0.218 to 1.0.219
- Bump chrono from 0.4.39 to 0.4.40

## [0.20.23] - 2025-02-27

### Bug Fixes

- Add Pixi installation instructions

### Miscellaneous Tasks

- Eza v0.20.23 changelogs, version bump

### Build

- Bump libc from 0.2.169 to 0.2.170
- Bump serde from 1.0.217 to 1.0.218
- Bump log from 0.4.25 to 0.4.26
- Bump trycmd from 0.15.8 to 0.15.9

### Ci

- Remove magic nix cache

## [0.20.22] - 2025-02-20

### Features

- Add prettier icon for *.prettierignore
- Add icon for *.hrl
- Add photoshop icon for *.psb
- Add eslint icon for .eslintignore
- Add renovate icon for renovate.json
- Add elixir icon for *.eex, *.leex and mix.lock

### Miscellaneous Tasks

- Eza v0.20.22 changelogs, version bump

### Build

- Bump once_cell from 1.20.2 to 1.20.3

## [0.20.21] - 2025-02-13

### Bug Fixes

- Start publishing libgit arm builds

### Miscellaneous Tasks

- Eza v0.20.21 changelogs, version bump

### Build

- Add libgit alternative for arm builds

## [0.20.20] - 2025-02-07

### Bug Fixes

- Make `flake.lock` icon the nix logo

### Miscellaneous Tasks

- Eza v0.20.20 changelogs, version bump

## [0.20.19] - 2025-01-30

### Bug Fixes

- Update MSRV to 1.78 to solve rust malfunction
- Rustc false dead code positives
- Rustc false positives in tests
- Regression in theme config location, simplify path
- Wrong file name for Brewfile

### Documentation

- Add note regarding ci msrv update

### Features

- Add `.norg` icon

### Miscellaneous Tasks

- Eza v0.20.19 changelogs, version bump

### Build

- Bump dirs from 5.0.1 to 6.0.0
- Bump NexusPHP/no-merge-commits from 2.1.0 to 2.2.1
- Bump flake
- Bump cargo

### Ci

- Fix and unify msrv and add matrix to free/netbsd

## [0.20.18] - 2025-01-23

### Bug Fixes

- Support additional yaml file extension, clippy

### Miscellaneous Tasks

- Eza v0.20.18 changelogs, version bump

### Build

- Cargo bump 2025-01-23
- Flake bump 2025-01-23

### Ci

- Use rust 1.74 instead of latest via rustup

## [0.20.17] - 2025-01-16

### Features

- Add editorconfig icon for .editorconfig

### Miscellaneous Tasks

- Eza v0.20.17 changelogs, version bump

### Build

- Cargo bump 2025-01-16
- Flake bump 2025-01-16

## [0.20.16] - 2025-01-09

### Features

- Add brew icon for brewfile and brewfile.lock.json

### Miscellaneous Tasks

- Eza v0.20.16 changelogs, version bump

### Build

- Update flake inputs 2025-01-08
- Update cargo inputs 2025-01-08
- Bump git2 from 0.19.0 to 0.20.0

## [0.20.15] - 2025-01-02

### Features

- Add icons from nerd fonts 3.3.0 release & more
- Add new icons, extensive list

### Miscellaneous Tasks

- Eza v0.20.15 changelogs, version bump

### Build

- We switch to our own fork of natord

### Ci

- Bump FreeBSD / NetBSD versions.

## [0.20.14] - 2024-12-26

### Bug Fixes

- ...those pesky workflow targets
- Remove separate bsd tests
- Remove audit workflow

### Features

- Audit checks in main CI

### Miscellaneous Tasks

- Eza v0.20.14 changelogs, version bump

### Refactor

- Move eza, trycmd packages
- Move BSD unit tests to main flow

### Styling

- Format workflows
- Ci checks formatted

### Build

- Cargo 2024-12-25

### Ci

- Simplify
- Let's just always run em'
- Only run big checks on PRs to main
- Faster flake checks... maybe?
- Flakes on latest ubuntu
- Only do no-merge-commits on PR

## [0.20.13] - 2024-12-18

### Bug Fixes

- Pre-commit-hooks.nix trying to be too clever
- Remove stray description (originally from `--decay-mode`)

### Miscellaneous Tasks

- Eza v0.20.13 changelogs, version bump

### Build

- Update crate deps Mon Dec 16
- Update flake deps Mon Dec 16

### Ci

- Update to PRESENT DAY, PRESENT TIME

## [0.20.12] - 2024-12-11

### Bug Fixes

- Add unicode-3.0 license
- Use safe terminal_size_of
- Use terminal_size_of with borrowed raw handle

### Features

- Move MSRV to 1.74 and deep bump cargo deps
- Add Gleam lang icon

### Miscellaneous Tasks

- Eza v0.20.12 changelogs, version bump

### Testing

- Regen for 1.74

### Build

- Bump terminal_size from 0.3.0 to 0.4.1

### Ci

- Openbsd 7.4 -> 7.6

## [0.20.11] - 2024-12-05

### Bug Fixes

- Bump libc from 0.2.165 to 0.2.167

### Miscellaneous Tasks

- Eza v0.20.11 changelogs, version bump

## [0.20.10] - 2024-11-28

### Bug Fixes

- People dislike the phrasing "maintained" on hackernews

### Miscellaneous Tasks

- Eza v0.20.10 changelogs, version bump

### Build

- Bump libc from 0.2.164 to 0.2.165

## [0.20.9] - 2024-11-21

### Bug Fixes

- Remove newline after doc comment of `regen` recipe

### Miscellaneous Tasks

- Eza v0.20.9 changelogs, version bump

### Refactor

- List all recipes by default
- Group related recipes

### Build

- Bump libc from 0.2.162 to 0.2.164
- Bump DeterminateSystems/nix-installer-action from 15 to 16

## [0.20.8] - 2024-11-14

### Bug Fixes

- Cross-compiling by updating to libz-sys to 1.1.20

### Miscellaneous Tasks

- Eza v0.20.8 changelogs, version bump

### Build

- Bump palette from 0.7.5 to 0.7.6
- Bump libc from 0.2.161 to 0.2.162
- Bump serde from 1.0.214 to 1.0.215

## [0.20.7] - 2024-11-07

### Bug Fixes

- Palette v0.7.6 -> v0.7.5

### Miscellaneous Tasks

- Update package.exclude list in Cargo.toml
- Eza v0.20.7 changelogs, version bump

### Build

- Bump DeterminateSystems/nix-installer-action from 14 to 15
- Bump serde_norway from 0.9.38 to 0.9.39
- Bump trycmd from 0.15.7 to 0.15.8

## [0.20.6] - 2024-10-31

### Bug Fixes

- Changelog spelling

### Documentation

- Fix typo `--get-repos-no-status` to `--git-repos-no-status`

### Miscellaneous Tasks

- Eza v0.20.6 changelogs, version bump

### Build

- Bump serde from 1.0.210 to 1.0.214

## [0.20.5] - 2024-10-25

### Bug Fixes

- Ensure nested tree parts align under item name
- Remove depricated `chrono` `from_timestamp_opt`

### Miscellaneous Tasks

- Update generated test files
- Eza v0.20.5 changelogs, version bump

### Build

- Bump libc from 0.2.159 to 0.2.161
- Chrono v0.4.34 -> v0.4.38

## [0.20.4] - 2024-10-18

### Bug Fixes

- Filetype, coloring for executables and folder

### Miscellaneous Tasks

- Eza v0.20.4 changelogs, version bump

## [0.20.3] - 2024-10-17

### Bug Fixes

- Git cliff docs issue

### Miscellaneous Tasks

- Eza v0.20.3 changelogs, version bump

### Performance

- Reuse filetype from DirEntry

## [0.20.2] - 2024-10-09

### Bug Fixes

- Colors in old ms command prompt
- Bring help text in line with available flags
- Do not print parent filename with --absolute=on

### Miscellaneous Tasks

- Add fox installation option
- Eza v0.20.2 changelogs, version bump

### Build

- Bump once_cell from 1.20.1 to 1.20.2

## [0.20.1] - 2024-10-03

### Bug Fixes

- Release recipe
- Support passing multiple options for generate-trycmd-test.sh
- Move options into flags
- Rustfmt errors

### Documentation

- Fix cross-references
- Update file type colors
- Document that exit 13 == permission denied

### Features

- Update just, add more formats
- Recursively walk symlinks pointing at dirs
- Add --follow-symlinks option
- Add autocomplete for --follow-symlinks
- Show directories last

### Miscellaneous Tasks

- Eza v0.20.1 changelogs, version bump

### Testing

- Add cases for -T and --follow-symlinks
- Regenerate tests broken by line number changes

### Build

- Fix manual version
- Bump once_cell from 1.19.0 to 1.20.1

### Ci

- Remove flakehub, flakestry publish

## [0.20.0] - 2024-09-26

### Bug Fixes

- Flake trycmd bug
- Pre-commit-hook taplo bug

### Documentation

- Add link to eza-themes repository in readme
- Cargo install dir inaccurate
- Add x-cmd method to install eza
- Adding a testing infos file to guide everyone through tests

### Features

- Add `opml` file extension
- Add a regen rule
- [**breaking**] Relicensed to EUPL-1.2

### Miscellaneous Tasks

- Eza v0.20.0 changelogs, version bump

### Refactor

- Move some files to `.config`
- Release scripts use `.config`
- Relicense to EUPL-1.2

### Styling

- Switch to nixfmt rfc style, format tree
- Remove blank line

### Testing

- Regenerate integration tests
- Regenerate tests

### Build

- Darwin devShell resuse eza deps
- Ensure flake inputs aren't duplicated'
- Remove semnix deps
- Bump flake lock 2024-09-26
- Removed unused flake follows
- Add cargo to devShell
- Add clippy to devShell
- Use toolchain in devShell
- Bump libc from 0.2.158 to 0.2.159
- Bump unicode-width from 0.1.13 to 0.2.0

### Ci

- Full nix3 command output in logs
- Allow EUPL-1.2
- Unblock windows

## [0.19.4] - 2024-09-18

### Bug Fixes

- Remove non_alpha from percent encoding to fix hyprlinks

### Features

- Pass from serde_yaml to serde_norway

### Miscellaneous Tasks

- Eza v0.19.4 changelogs, version bump

## [0.19.3] - 2024-09-12

### Bug Fixes

- Convert empty space to %20 when render hyperlinks
- Split commit workflows and run no-merge-commits only on PRs
- Correct naming of commit related workflows

### Documentation

- Better version bump commit summary

### Features

- Add no-merge-commits job to commits workflow

### Miscellaneous Tasks

- Rename justfile
- Eza v0.19.3 changelogs, version bump

### Refactor

- Rename conventional-commits workflow to commits

### Build

- Bump DeterminateSystems/nix-installer-action from 13 to 14
- Bump DeterminateSystems/flake-checker-action from 8 to 9
- Bump actions/checkout from 3 to 4
- Bump libc from 0.2.155 to 0.2.158
- Bump nu-ansi-term from 0.50.0 to 0.50.1

## [0.19.2] - 2024-09-05

### Bug Fixes

- Remove unnecessary map and make clippy happy
- Adjust grid details for CI tests
- Imports and merge conflicts
- Rustfmt issues
- Clippy issues
- Revise UiStyles::plain to have no style at all
- Pr reviews fixes for theme file
- Selectively filter files when recursing #1101
- Fix typo in FromOverride<FileKinds> impl
- Add serde(default) to StyleOverride.foreground/background fields

### Documentation

- Add Flox to INSTALL.md
- Add ic for icon color to colors man page
- Add further documentation about theme file

### Features

- Add c++ module interfaces as source file types
- Add icon field to UiStyles
- Add ic key for UiStyles icon in set_exa
- Add None as icon value in UiStyles.default_theme
- Add icon function to FileNameColours trait
- Implement FileNameColours.icon for Theme
- Adjust FileName.paint to consider possible icon color
- Begin implementation of config file
- Allow writing default theme.yml file for eventual config file implementation
- Theme file configuration base
- Add IconOverrides struct and UiStyles.icon_overrides
- Add icon_override function to FileNameColours trait
- Implement FileNameColours.icon_override for Theme
- Handle icon overrides in FileName.paint
- Add example config for icon_overrides
- Rename UiStyles.icon_override to icons and add Style field
- Add shorthand aliases to StyleOverride variables
- Add custom deserialize_color and use in StyleOverride
- Outsource color_from_str function to make it testable

### Miscellaneous Tasks

- Release eza v0.19.2

### Refactor

- Simplify icon style setting in FileName.paint
- Make every setting optional with override layer
- Simplify sample theme.yml
- Formatting for rustfmt macro

### Styling

- Fix clippy issue in FileName.paint
- Apply rustfmt
- Simplify from_str_radix calls to please clippy

### Testing

- Add unit tests for color_from_str function

### Build

- Bump windows-sys from 0.52.0 to 0.59.0

### Ci

- Allow MPL-2.0

## [0.19.1] - 2024-08-28

### Bug Fixes

- FreeBSD build.
- Typo

### Miscellaneous Tasks

- Release eza v0.19.1

### Build

- Bump uzers from 0.12.0 to 0.12.1

## [0.19.0] - 2024-08-08

### Bug Fixes

- [**breaking**] Implement `EZA_GRID_ROWS` grid details view minimum rows threshold

### Miscellaneous Tasks

- Release eza v0.19.0

## [0.18.24] - 2024-08-03

### Bug Fixes

- 1.80 breakage from time crate

### Miscellaneous Tasks

- Release eza v0.18.24

### Build

- Bump time dependency

## [0.18.23] - 2024-07-25

### Bug Fixes

- Disable broken freebsd tests

### Documentation

- Clear up confusion around ls

### Miscellaneous Tasks

- Release eza v0.18.23

### Build

- Bump log from 0.4.21 to 0.4.22
- Bump DeterminateSystems/nix-installer-action from 12 to 13
- Bump plist from 1.6.1 to 1.7.0

## [0.18.22] - 2024-07-18

### Bug Fixes

- Use NaiveDateTime::from_timestamp_opt instead of panicky From impl

### Features

- Add non-nix pre-commit rustfmt and clippy hooks

### Miscellaneous Tasks

- Release eza v0.18.22

### Ci

- Bump FreeBSD version.

## [0.18.21] - 2024-07-01

### Bug Fixes

- Fix missing line breaks in _eza

### Miscellaneous Tasks

- Release eza v0.18.21

## [0.18.20] - 2024-06-27

### Features

- Add --no-|show-symlinks flags for filtering output

### Miscellaneous Tasks

- Release eza v0.18.20

## [0.18.19] - 2024-06-20

### Bug Fixes

- Ship release binaries

### Miscellaneous Tasks

- Release eza v0.18.19

### Build

- Bump git2 from 0.18.3 to 0.19.0

## [0.18.18] - 2024-06-13

### Features

- Extend deny check in audit workflow to all
- Add deny.toml and workflow file to audit workflow paths
- Run on all features by default
- Ask for shell and terminal in bug report template

### Miscellaneous Tasks

- Release eza v0.18.18

### Build

- Bump unicode-width from 0.1.12 to 0.1.13
- Bump DeterminateSystems/flake-checker-action from 7 to 8
- Bump DeterminateSystems/nix-installer-action from 11 to 12

## [0.18.17] - 2024-06-05

### Features

- Add icon for Nushell extension

### Miscellaneous Tasks

- Release eza v0.18.17

### Build

- Bump trycmd from 0.15.1 to 0.15.2
- Bump libc from 0.2.154 to 0.2.155

## [0.18.16] - 2024-05-16

### Bug Fixes

- Change windows-only imports to be windows-only

### Documentation

- Replace decay with color-scale
- Update INSTALL.md
- Fix typo in `INSTALL.md`
- Use 3 columns for packaging status badge

### Miscellaneous Tasks

- Release eza v0.18.16

### Build

- Bump DeterminateSystems/flake-checker-action from 5 to 7
- Bump DeterminateSystems/nix-installer-action from 10 to 11

## [0.18.15] - 2024-05-09

### Bug Fixes

- Correct command for latest tag in deb-package.sh

### Documentation

- Add how to find man pages in terminal and online. Partly fixes #967
- Correct heading levels in markdown
- Move heading out of collapsed section
- Add some keywords for benefit of ctrl-f

### Features

- Return to original commit at the end of deb-package.sh
- Add optional tag argument to deb-package.sh

### Miscellaneous Tasks

- Release eza v0.18.15

## [0.18.14] - 2024-05-02

### Features

- Add icon for "cron.minutely" directory

### Miscellaneous Tasks

- Release eza v0.18.14

### Build

- Bump uzers from 0.11.3 to 0.12.0
- Bump libc from 0.2.153 to 0.2.154
- Bump unicode-width from 0.1.11 to 0.1.12
- Bump palette from 0.7.5 to 0.7.6

## [0.18.13] - 2024-04-25

### Bug Fixes

- Allow unused imports for freebsd
- Checking for deref flag in file_name

### Features

- Add scheme filetype and icons
- Generate completion/manpage tarballs on release

### Miscellaneous Tasks

- Release eza v0.18.13

## [0.18.11] - 2024-04-19

### Bug Fixes

- Fix clippy lints
- Enable the rule only for NetBSD.
- Build aarch64, arm without libgit2

### Miscellaneous Tasks

- Release eza v0.18.11

### Ci

- Bump NetBSD version to 10.0

## [0.18.10] - 2024-04-11

### Bug Fixes

- Bump trycmd from 0.15.0 to 0.15.1

### Miscellaneous Tasks

- Release eza v0.18.10

### Build

- Bump nu-ansi-term from 0.49.0 to 0.50.0

## [0.18.9] - 2024-03-27

### Features

- Switch out ansiterm crate for nu_ansi_term

### Miscellaneous Tasks

- Release eza v0.18.9

### Build

- Bump DeterminateSystems/nix-installer-action from 9 to 10
- Bump plist from 1.6.0 to 1.6.1
- Bump rayon from 1.9.0 to 1.10.0
- Bump git2 from 0.18.2 to 0.18.3

## [0.18.8] - 2024-03-21

### Bug Fixes

- Avoid deprecation warnings
- Rustfmt issues

### Features

- Add fennel lang icon and associations

### Miscellaneous Tasks

- Release eza v0.18.8

## [0.18.7] - 2024-03-14

### Bug Fixes

- Bugfix to resolve absolute paths that are not symlinks

### Features

- Add filetype and icon for .hh extension

### Miscellaneous Tasks

- Release eza v0.18.7

## [0.18.6] - 2024-03-06

### Bug Fixes

- NetBSD did not have fflagstostr and as such did not build properly
- Fix total-size option
- Add fortran to source filetypes
- Fix absolute_path() for broken symlinks
- Update line numbers in panic messages in tests

### Features

- Add filetype and icon for age
- Adding icons for graphql extensions
- Add nim icons
- Use fsharp icon for fsproj files (similar to cs/csproj)
- Add new icons, diverse selection
- Adding more haskell related icons
- Adding more icons for docker specific files
- Adding more dockerfile icons
- Add --absolute flag
- Add shell completions for --absolute flag

### Miscellaneous Tasks

- Cleaning dirs
- Release eza v0.18.6

### Refactor

- Port grid and grid-details to new uutils-term-grid

### Testing

- Add integration tests and powertests for --absolute flag
- Add directory symlink to tests/itest/

### Build

- Bump log from 0.4.20 to 0.4.21
- Bump rayon from 1.8.1 to 1.9.0

### Ci

- Add NetBSD to CI.
- Fix warnings.
- Add FreeBSD to CI.
- Add OpenBSD to CI.

## [0.18.5] - 2024-02-29

### Bug Fixes

- Bump palette from 0.7.4 to 0.7.5

### Miscellaneous Tasks

- Release eza v0.18.5

## [0.18.4] - 2024-02-22

### Bug Fixes

- Classification width should be taken into account with -F=auto

### Miscellaneous Tasks

- Release eza v0.18.4

### Build

- Bump libc from 0.2.152 to 0.2.153
- Bump chrono from 0.4.33 to 0.4.34
- Bump trycmd from 0.14.20 to 0.15.0

## [0.18.3] - 2024-02-15

### Bug Fixes

- Duplicates in shell completions

### Documentation

- Add target arch to deb PPA installation for strict apt environments

### Miscellaneous Tasks

- Release eza v0.18.3

### Performance

- Do not pre-compute MountInfo to reduce readlink calls

### Refactor

- Use #[default] attribute instead of custom impl for enums

## [0.18.2] - 2024-02-08

### Bug Fixes

- Update libgit2 to 1.7.2

### Miscellaneous Tasks

- Release eza v0.18.2

## [0.18.1] - 2024-02-08

### Bug Fixes

- Change shasum for main commit

### Documentation

- Add manual installation section

### Miscellaneous Tasks

- Release eza v0.18.1

### Refactor

- Replace scoped_threadpool with rayon

### Build

- Add empty rustfmt to ensure project specific settings
- Bump libc from 0.2.151 to 0.2.152
- Bump nick-fields/retry from 2 to 3
- Bump palette from 0.7.3 to 0.7.4
- Bump webiny/action-conventional-commits from 1.2.0 to 1.3.0

## [0.18.0] - 2024-02-01

### Features

- [**breaking**] Add --classify=always,auto,never

### Miscellaneous Tasks

- Remove rustfmt config file that has a nightly only option in favor of rustfmt skip directive which is already in place
- Fix small typo in pull request template
- Release eza v0.18.0

### Refactor

- Change cast to coertion, remove rustfmt skip and clippy lint ignore directives

### Testing

- Regenerate classification related tests

### Build

- Change flake inputs

## [0.17.3] - 2024-01-25

### Bug Fixes

- Remove version testing

### Miscellaneous Tasks

- Avoid `unwrap()` by changing filter-then-map to `filter_map`
- Release eza v0.17.3

### Build

- Bump shlex from 1.2.0 to 1.3.0
- Bump chrono from 0.4.31 to 0.4.33
- Bump trycmd from 0.14.19 to 0.14.20

## [0.17.2] - 2024-01-20

### Bug Fixes

- Crash using --git-repos on unreadable dir
- Crash using --git-repos on unreadable dir

### Miscellaneous Tasks

- Release eza v0.17.2

### Build

- Add cargo-bump for releasing

## [0.17.1] - 2024-01-11

### Bug Fixes

- Offset widths in grid mode with utf8 filenames
- Format the code
- Unformat the code where needed
- Format the code correctly this time
- Redo everything from scratch
- Stack overflow when '-laaR' are used
- Stack overflow when '-laaR' is used

### Features

- Add Fortran icons

### Miscellaneous Tasks

- Adding blake3 to checksums
- Release eza v0.17.1

### Testing

- Regenerate version tests... and others
- Updated tests to fit new features

### Build

- Add b3sum to devshell deps

## [0.17.0] - 2023-12-13

### Bug Fixes

- Add color scale mode to the bash completions
- Add color scale mode to the fish completions
- Quote symbolic links correctly when their destinations contain spaces

### Documentation

- Modify documentation about custom time style

### Features

- Add BSD file flags
- Add Windows file attributes
- [**breaking**] Support different custom time style for non-recent/recent files

### Miscellaneous Tasks

- Release eza v0.17.0

### Testing

- Regen powertests
- Regenerate
- Add tests for non-recent/recent custom time style
- Update powertest expected help message output

### Build

- Update `flake.lock`
- Bump DeterminateSystems/nix-installer-action from 8 to 9
- Bump once_cell from 1.18.0 to 1.19.0
- Bump libc from 0.2.150 to 0.2.151

### Ci

- Remove labeler

## [0.16.3] - 2023-12-07

### Bug Fixes

- Add bare git_repos fn if feature git is disabled
- Fixing color of size unit
- Color-scale broked size for colors

### Miscellaneous Tasks

- Release eza v0.16.3

### Testing

- Fix powertests post-release

### Build

- Bump percent-encoding from 2.3.0 to 2.3.1
- Bump actions/labeler from 4 to 5

## [0.16.2] - 2023-11-30

### Bug Fixes

- Calculate width correctly when using grid icons & classify
- Fix the windows build

### Miscellaneous Tasks

- Release eza v0.16.2

### Testing

- Fix version tests

### Build

- Bump webiny/action-conventional-commits from 1.1.0 to 1.2.0
- Bump DeterminateSystems/nix-installer-action from 7 to 8
- Bump windows-sys from 0.48.0 to 0.52.0

## [0.16.1] - 2023-11-23

### Bug Fixes

- Don't panic with todo!() on inaccessible dir
- Don't panic if the btime of a file is Err
- Lifetime annotations and manpage/shell completion nits
- Reflow help

### Features

- Handle formatting and display of binary extended attributes.
- Add netbsd and freebsd support for extended attributes

### Miscellaneous Tasks

- Update flake inputs
- Release eza v0.16.1

### Testing

- Vars mocking
- Display and meta options
- Filtering and sorting
- Long view options
- Regenerate `--help` tests

### Build

- Sign release tags

## [0.16.0] - 2023-11-16

### Bug Fixes

- Fix cross compilation
- Snap requires a base
- Move `--smart-group` to long view options
- Colo[u]r-scale didn't have a base value
- Fix snapcraft.yaml formatting

### Documentation

- Add comments for bzip variants
- Added the fact that total-size is unix only

### Features

- Add some file extensions
- Abort on panic (saving 0.1 M)
- Add powertest

### Miscellaneous Tasks

- Ignore blame from #644
- Stabilize powertest version
- Release eza v0.16.0

### Testing

- Implements tests using the generated directory
- Powertests using generated testdirs
- Add hashed versions of powertests

## [0.15.3] - 2023-11-09

### Bug Fixes

- Changed quote in --almost-all completion
- [**breaking**] Remove Repo column when using --git-repos when no git repo
- Reformat `help.rs`
- Allow unused macro rule arms

### Documentation

- Improve CONTRIBUTING.md, README.md
- Improve README.md
- Introduce INSTALL.md

### Features

- Create EZA_ICONS_AUTO environment variable
- Create EZA_ICONS_AUTO environment variable
- Demo gif and gif generation recipe
- Add ocaml icon filetypes
- Add PRQL
- Add `--color-scale`

### Miscellaneous Tasks

- Add to CODEOWNERS file to make sure I get ping'd on files being touched
- Add myself to codeowners to watch modifications on parsing
- Improve the PR template
- Release eza v0.15.3

### Refactor

- Remove commented out test code
- Finalize `decay` -> `color_scale`

### Build

- Refactor flake
- Bump libc from 0.2.149 to 0.2.150
- Bump DeterminateSystems/nix-installer-action from 4 to 7
- Bump rustix from 0.38.13 to 0.38.21

### Ci

- Refactor pre-commit-hooks
- Refactor publish workflow

## [0.15.2] - 2023-11-02

### Bug Fixes

- Correct width when --no-quotes is used
- Clippy lint and add option to grid-details
- --smart-group only works for current user

### Features

- Add Typst to the recognized files

### Miscellaneous Tasks

- Release eza v0.15.2

### Refactor

- Replace `lazy_static` with `once_cell`
- Replace plain values with TextColours

### Testing

- Added more content to the dir generator
- Changed size of one of the files

## [0.15.1] - 2023-10-26

### Bug Fixes

- Only store top-level recursive dir size
- Changed windows methods
- Underscored unused windows variables
- Added device for filesystem to hashmap
- Don’t display target’s size if we’re not dereferencing
- Display offset for filenames with spaces
- Fix clippy warnings
- Fix doc-tests on RecursiveSize
- Fix dead_code warnings on Windows

### Documentation

- Fix doc-tests formatting and address other documentation review requests

### Features

- Add a new filetype for source code files
- Add a new icons for source code files and other files
- Support for displaying blocksize on directories

### Miscellaneous Tasks

- Release eza v0.15.1

### Refactor

- Move total-size calculations to File
- Add RecursiveSize type to simplify total-size calculation

## [0.15.0] - 2023-10-19

### Bug Fixes

- Reenable debug symbols in debug builds
- Fmt, windows, and nix fixes
- Reverted autofmt changes
- Updated match indents
- Changed flag name
- Clippy lint
- Merge conflict with main

### Documentation

- Correct color option spellings
- Added flag to readme
- Added flag to man

### Features

- Add option --smart-group
- Add completions, man for --smart-group
- Added recursive directory parser
- Added flag to completions
- Add icons=always,auto,never. dont display icons in a tty|piped
- Fix auto value for colors and icons + documentation
- [**breaking**] Remove --no-icons in favor of --icons=always,auto,never. default is auto

### Miscellaneous Tasks

- Upgrade to uutils_term_grid from unmaintained term_grid
- Release eza v0.15.0

### Build

- Bump DeterminateSystems/nix-installer-action from 5 to 6

### Ci

- Remove stalebot, is super annoying
- Adjust test case to icons=auto (no icons should show due to tty)

## [0.14.2] - 2023-10-12

### Bug Fixes

- Comment out redundant static musl build
- Refactor sed command to build manpages
- Update additional completions for help, almost-all, dereference
- Fix zsh completions

### Documentation

- Add missing options to man page and CLI --help info

### Features

- Add missing nu shell completions
- Adding the EZA_OVERRIDE_GIT env var

### Miscellaneous Tasks

- Release eza v0.14.2

### Refactor

- Use musl target for amd64 deb package
- Directly use one "big" awk command

### Styling

- Remove trailing spaces and trailing line

### Build

- Bump libc from 0.2.148 to 0.2.149
- Bump DeterminateSystems/nix-installer-action from 4 to 5

## [0.14.1] - 2023-10-08

### Bug Fixes

- Replace left-over exa in fish completion
- Diabling static linked binaries due to segfault
- Make os error 13 fail loud
- Root group not painted as expected when eza used by root
- Adjust change width calculations for hyperlink and classify

### Documentation

- Correct CONTRIBUTING.md on commit message type
- Fix typos
- Add zsh with homebrew part to completions section
- Installation on fedora updated

### Features

- Add basic nushell completion file
- Add codeowner for nu completions
- Readded musl static bin as it works

### Miscellaneous Tasks

- Release eza v0.14.1

### Refactor

- Align completions
- Do not match for numbers and remove single-use fn
- Consistent argument order

### Testing

- Classify-hyperlink test case for width 50
- Move classify tests to local

### Build

- Bump trycmd from 0.14.17 to 0.14.19
- Make checksums easier to copy-paste
- Improve release automation
- Fix version bump
- Fix double echo
- Automate gh release
- Add `codegen-units = 1` and remove `opt-level = 3`
- Add back `opt-level = 3`

### Ci

- Treat warnings as errors

## [0.14.0] - 2023-10-02

### Bug Fixes

- Ignore refs for blame
- Avoid unstable inner attributes
- Merge conflict with main
- Merge conflict with main
- Fix manpage generation of default package
- Changed dll icon
- Changed readme and Added README icon
- New R lang icon
- README is sorted and formatted
- Fix large_enum_variant warning with explanation
- Query stdout terminal size to see if the output gose to a tty.
- Use windows-specific API for terminal size query on windows
- Add `windows-sys` dependency for targeting windows
- Use `std::io::IsTerminal` to eliminate compatibility issue
- Terminal size query should only check `stdout`
- Prefix unused binding name with underscore

### Documentation

- Add completions + manpage for --no-quotes flag
- Leave nix install instructions open-ended
- Adding termux section
- Leave nix install instructions open-ended
- Added the new colors option to the man
- Documenting custom time-style
- Time-format supporting custom formats
- Updated man to add new colors
- Description of `--color` in README, manpage, and completions
- Change `color` to `colo[u]r` in the option description.

### Features

- Add rustfmt.toml file to prevent flags.rs fmt on save
- Add quotations around filenames with spaces. exa pr#1165
- Replace hardcoded version by version variable
- Add header to colors-explanation page
- Revise man rule to use for loop and insert version
- Adding the possibility to change git-repos colors
- [**breaking**] Separated root from other users
- New Rust icon
- Added bdf,psf icons
- Added lib icon
- Added Contacts,Favorites icons
- Added home icon
- Added fdmdownload icon
- Added statically linked binaries

### Miscellaneous Tasks

- Release 0.14.0

### Refactor

- Ignore options/flags.rs
- Renamed and reintended some code
- Reformatted a line

### Styling

- Format some parts correctly

### Build

- Bump unicode-width from 0.1.10 to 0.1.11
- Bump git2 from 0.18.0 to 0.18.1
- Temporarily disable aarch64-unknown-linux-gnu
- Name static binaries

## [0.13.1] - 2023-09-25

### Bug Fixes

- Typo `this` -> `that`
- Don’t show color when color is disabled
- Respect spec on Windows and make it for with Konsole
- Major and minor device on MacOS
- Linux uses u32 for major/minor device numbers
- Error for missed semicolon
- More than 3 bools in a struct
- Enable rustfmt by removing .rustfmt.toml which disables it
- Replace rustfmt::skip on expressions because experimental
- Remove unnecessary rustfmt::skip's in windows code
- Add src/options/flags.rs to rustfmt.excludes
- Left-over merge conflict in src/output/table

### Documentation

- Update README.md
- Update --mounts option to include MacOS
- Documenting --only-files

### Features

- Add EXA_COLOR bindings for un-themed items
- Add EZA_ environment variables with fallback to EXA_
- Listing files only using '--only-files' flag
- Add rustfmt check to unit-tests workflow

### Miscellaneous Tasks

- Add completion for --only-fies (zsh,fish)
- Release 0.13.1

### Refactor

- Fix rustfmt issues and place skips where needed
- Reorder unit-tests to fmt, clippy and tests

### Styling

- Formatted using treefmt
- Fix clippy warning after rustfmt
- Fix treefmt issues in options module
- Reapply rustfmt after rebase from main

### Testing

- Add unit tests for new style abbreviations
- Regen git_repos_no_status
- Test for listing files only

### Build

- Bump actions/checkout from 2 to 4
- Bump chrono from 0.4.30 to 0.4.31
- Bump timeago from 0.4.1 to 0.4.2
- Bump libc from 0.2.147 to 0.2.148
- Bump terminal_size from 0.2.6 to 0.3.0

### Ci

- Added formatters to treefmt
- Make various improvements
- Only apply labels when opening a PR

## [0.13.0] - 2023-09-18

### Bug Fixes

- Crate can't contain broken symlink
- Remove executable flag from fish completion file
- Use proc_mounts only on linux
- Hotfix harmful documentation
- Fix hyperlinks on Windows
- Needless_borrow
- Nix flake check also builds the package
- [**breaking**] Change number_huge and unit_huge to match the man page short codes

### Documentation

- Added instructions to install completions of eza to the readme
- Added cafkafk suggestions
- Fix codeblocks in zsh completions
- Update README.md
- Add Winget install info
- Link directly to space
- Document new file type two letter codes in man page
- Document filetypes theme and rename trait
- Update deb instructions to use keyring
- Fix chmod in deb installation instructions
- Add potential gpg install to deb installation instructions
- Add install instructions for Void Linux
- Document dimmed and italic style codes
- Document character style pairs in the code and match with man page
- Documentation of 'sn' and 'sb' conflicted with later docs

### Features

- Add completion files in deb packaging script
- Adds filtering for Windows hidden files
- Make file types themeable
- Lazy loading of a files extended attributes and absolute path

### Miscellaneous Tasks

- Augment gitter size in README
- Release 0.13.0

### Performance

- Add criterion for benchmarking

### Refactor

- Refactor just in crossfile
- DRY up justfile
- Ignore missing MSVC docker image
- Removed unused imports, mark mods as allow unused
- Format code
- Move ALL_MOUNTS to fs::mounts
- Migrate ALL_MOUNTS from lazy_static to OnceLock
- Rename FileType::Immediate to more obvious FileType::Build

### Testing

- Autogenerate testing dir
- Stabalised unit-tests.yml
- Autogenerate test dirs
- Generate device files
- Add unit tests that test both exa and ls style codes together
- Address variable names

### Build

- Set optlevel to 3
- Add musl binary for linux
- Fix checksums
- Add TODOs to targets

### Ci

- Add Winget Releaser workflow
- Add nix Flake check to flake.yml
- Removed nix build in favor of nix flake check
- Include bash completion script in treefmt and fixed shellcheck formatting in completion script
- Fix spelling attemps -> attempts

## [0.12.0] - 2023-09-14

### Bug Fixes

- RUSTSEC-2020-0071
- Expand `--all` help
- Generalize gitignore to ignore all eza deb packages
- Change trycmd config to use test/itest folder for testing
- Revert to old apt install command suggestion and add hint
- Canonicalize errors when the destination of a symbolic link is bad
- Handle other canonicalize errors in hyperlinks and git
- Fix windows build when canonicalize returns an error
- Is_some_and is an unstable Rust feature until 1.70
- Remove stray backslashes
- Exit 13 on os error 13
- Rewrite comment
- Improve trace strings
- Tracing typo
- Revert "Support for Windows Hidden Files"
- Shellcheck warnings
- Revert "Support for Windows Hidden Files"
- Shellcheck warnings

### Documentation

- Expand `--all` documentation
- Add gentoo
- Fix gentoo install
- Add MacPorts install info
- Add pthorpe92 gist
- Add docs for --git-repos & --git-repos-no-status
- Fix gpg armor flag for deb release in readme
- Add scoop install info
- Add Mac support for the --mount option in the man page
- Add SAFETY comments to unsafe code blocks
- Remove license from developemnt section
- Update rust badge
- Add better explanation of git repos + no status
- Remove color specifications. change unknown git repo status to `~`
- Fix missing color specification from man page
- Add missing man page for debian release

### Features

- Add audit workflow
- Add trycmd as dev-dependency
- Add minimal trycmd binary
- Add a few trycmd tests as example
- Add apt installation workflow
- Support --mount option on Mac
- Support --mount option on Mac
- Adds filtering on Windows hidden files
- Document and change output for --git-repos
- Add PERMISSION_DENIED exit code
- Adds filtering on Windows hidden files
- Adds filtering on Windows hidden files
- Added shellcheck to treefmt
- Adds filtering on Windows hidden files

### Miscellaneous Tasks

- Bump uzers to v0.11.3
- Bump chrono from 0.4.27 to 0.4.30
- Removal of xtests
- Removal of vagrant
- Remove deprecated devtools
- [**breaking**] MSRV 1.70
- Run spellcheck
- Release 0.12.0

### Refactor

- Over-engineer deb-package.sh
- Hide xtests folder
- Split trycmd into tests for all, unix and windows
- Limit unit-tests run on workflow change to unit-tests itself
- Add tracing to various code parts
- Make std::process::exit global
- Moved generateTest.sh to devtools/
- Renamed the file

### Revert

- "Support for Windows Hidden Files"

### Styling

- Remove TODO message on the absolute_path property
- Fix shellcheck issues in deb-package.sh
- Fix shellcheck issues in deb-package.sh
- Fix shellcheck issues in deb-package.sh

### Testing

- Remove vhs from flake
- Remove vhs-runner files
- Dump trycmd from nix sandbox
- Fix name of trydump
- Add trycmd
- Add nix feature
- Add example long tests for sandbox
- Set itests files to unix epoch
- Set itest files to unix epoch
- Refactor setting unix epoch
- Auto discard old definitions
- Fix test reference
- Add long_all_nix.toml
- Add long_blocksize_nix.toml
- Add long_extended_nix.toml
- Add long_git_nix.toml
- Add long_git_repos_nix.toml
- Add long_git_repos_no_status_nix.toml
- Add long_grid_nix.toml
- Add long_header_nix.toml
- Add long_icons_nix.toml
- Add long_octal_nix.toml
- Add long_time_style_relative_nix.toml
- Freeze nix tests
- Fix trydump when no files to delete
- Adding more content to test
- Modified unix and all tests
- Regenerate nix tests
- Convert windows tests with new itest dir
- Fixed windows tests being wrong
- Added a test generator
- Add more unix_tests
- Fixed unix tests to remove any distro specific
- Removed git test breaking on nix
- Remove non-deterministic test

### Build

- Add compression, checksum gen for bin
- Add deny.toml
- Update flake.lock, cargo.lock
- Remove org warnings
- Remove itest
- Update flake.lock
- Add itest, idump
- Make trycmd part of checks

### Ci

- Don't use nix feature on ci
- Fix windows build
- 1.65 -> 1.70
- Enforce conventional commits
- Enforce conventional commits

### Doc

- Remove xtests section from readme
- Add deprecation warning to xtests/readme
- Add deprecation warning to just xtest commands
- Add deprecation warning to vagrantfile
- Add guidelines for commit messages

## [0.11.1] - 2023-09-11

### Bug Fixes

- Add vendored-libgit2 feature to git2 dependency
- Filename escaping (last character lost sometimes, no hyperlink)
- Build for Windows with chrono

### Documentation

- Explain vendored-libgit2
- Add homebrew, misc fixes
- Fix code of conduct link
- Update archlinux
- Remove broken dependabot link
- Add informaton about lazy_static
- Add star history
- Add bright color options in man pages
- Add bright color support in readme changelog

### Features

- Add highlighting of mounted directories (Linux only)
- Mark `.git` as ignored, which hides it when using `--git-ignore`
- Expose git2 feature vendored-libgit2
- Add build commands to deb-package.sh
- Add bright colour options, change punctuation default
- Support the MSRV of Rust (1.65.0)
- Use chrono crate to handle datetime-related features

### Miscellaneous Tasks

- Bump actions/checkout from 3 to 4
- Release 0.11.1

### Testing

- Stabilize testing without sandbox
- Disable gif rendering

### Build

- Add release binaries
- Fix binary gen
- Add armhf binary

### Deps

- Change ansi_term to ansiterm from rustadopt

## [0.11.0] - 2023-09-04

### Bug Fixes

- Add windows implementation of is_empty_dir
- Re-align `--git-ignore` in help message
- Avoid direnv error if nix isn't installed

### Documentation

- Empty dir functions
- Document is_empty_dir functions
- Add function documentation for get_file_type and icon_for_file.

### Features

- Optimize checking for empty directories when a directory has subdirectories
- Use perfect hash tables for file types and icons
- Add backlog of icons from various exa pull requests and others
- Add backlog of icons from various exa issues

### Miscellaneous Tasks

- Bump git2 from 0.17.2 to 0.18.0
- Bump uzers from 0.11.1 to 0.11.2
- Bump DeterminateSystems/flake-checker-action from 4 to 5
- Bump DeterminateSystems/nix-installer-action from 3 to 4
- Bump glob from 0.3.0 to 0.3.1
- Bump actions/stale from 5 to 8
- Bump terminal_size from 0.1.16 to 0.2.6
- Bump timeago from 0.3.1 to 0.4.1
- Release 0.11.0

### Refactor

- Use phf macros instead of codegen to create icon and filetype tables
- Add constants for most of the commonly used icons
- Add constants for the rest of icons used multiple times
- Rename class FileExtension to FileTypeClassifier to better reflect the purpose
- Move get_file_type to FileType enum

### Styling

- Is_empty_dir() was put between the unix size() and windows size()

### Build

- Use rust stable
- Add unstable package
- Disable clippy check 'unreadable_literal' in generated files

## [0.10.9] - 2023-08-28

### Bug Fixes

- Respect git-repos flags

### Documentation

- Add badge for eza gitter/matrix room
- Fix matrix link
- Add ignored flags to readme
- Add ignored flags to manual
- Add ignored flags to help
- Add ignored flags to xtest

### Features

- `--no-git` option

### Miscellaneous Tasks

- Add funding.yml
- Release 0.10.9

### Tree-wide

- Fix Windows build

### Build

- Add convco to dev

### Ci

- Create flakehub-publish-tagged.yml
- Add workflow_dispatch to flakehub-pub
- Edit workflow_dispath
- Refactor workflow_dispath
- Refactor workflow_dispath
- Remove broken dispatch
- Add flakehub-backfill
- Add codeowners
- Add gierens as .deb codeowner
- Add windows to CI

## [0.10.8] - 2023-08-22

### Bug Fixes

- TextCell building of detailed grid view for  hyperlink and icon options
- Block's Colours trait as for file sizes
- --blocksize completion, new description
- Option.views unit tests use --blocksize
- Add missing colon before -w/--width
- Replace exa by eza in help string
- Change exa to eza in invalid option error
- Add missing name section to eza_colors-explanation manpage
- Replace exa by eza in .gitignore

### Documentation

- Update issue templates
- Cafkafk -> eza-community

### Features

- Add git-ignored color/style option
- Add `just` and `pandoc` to devShell bc they are necessary for man
- Add `.envrc` so direnv automatically opens the nix dev environment
- Match folder icon to reflect contents
- Match folder icon to reflect contents
- --blocksize completion, new description
- Add script deb-package.sh

### Miscellaneous Tasks

- Bump git2 from 0.16.1 to 0.17.2
- Bump unicode-width from 0.1.8 to 0.1.10
- Bump libc from 0.2.93 to 0.2.147
- Bump num_cpus from 1.13.0 to 1.16.0
- Release 0.10.8

### Refactor

- Fs::fields::Blocks
- File::blocks() name, revise calculation
- Rendering Blocksize like file sizes
- Rename Blocks column to Blocksize
- Use -S/--blocksize and, var BLOCKSIZE
- Unit tests for output.render.blocks
- Flip if (as suggested/demanded by clippy)
- Migrate to uzers lib

### Build

- Add charm to nix develop
- Add tests/tmp to gitignore
- Add initial tape
- Add test runner sketch
- Add test runner to justfile
- Add out.gif to .gitignore
- Add run_tests  NAME arg
- Add reference main.txt
- Add gen_test
- Fix typo
- Handle arbitrary NAMES
- Remove commented out code
- Fix code formatting
- Add vhs-runner main function
- Gen_test support automatic gen
- Automatic tape detection
- Add print_msg with ansi color
- Slight documentation/refactor
- Use ansi output on all output
- Disable vhs publish ad
- Add better tracing
- Remove defective sed
- Add color variables
- Add eza-long test
- Add itest testing dir
- Add parallel runner

### Ci

- Help text in xtests
- Nix flake check
- Add labeler for flake
- Add flake description

### Deps

- Change users depedency to uzers

### Doc

- Add git-ignore style/color information to manpage
- --blocksize, new description
- --blocksize, new description
- --blocksize, new description
- Add gpg public key for the deb repository
- Add section about debian and ubuntu installation

### Git

- Add deb package to .gitignore

## [0.10.7] - 2023-08-13

### Bug Fixes

- Respect GIT_CEILING_DIRECTORIES
- MacOS flake support
- Broken zsh completion syntax

### Features

- Add gitlab-ci.yml
- Improve icon for Earthfile
- Better.ps1, add .psd1, .psm1 icons
- Replace .bat icon by windows cli icon
- Use TeX icons and add .bib, .bst icon
- Use Ocaml logo, add .mli, .mll, .mly
- Add many more icons
- Add -w/--width to help string
- Add -w/--width to README
- Add -w/--width to flags
- Add -w/--width to manpage
- Fish -w/--width
- Zsh -w/--width

### Miscellaneous Tasks

- Add PR template
- Bump log from 0.4.14 to 0.4.20
- Release 0.10.7

### Refactor

- GIT_DIR handling
- Turn unused var into value
- Fix borrowed trait implements required
- Simplify format strings
- Consistent style
- Clippy::explicit_auto_deref
- Clippy::explicit_auto_deref
- Clippy::redundant_else
- Clippy::manual_map
- Clippy::semicolon_if_nothing_returned
- Clippy::extra_unused_lifetimes
- Allow clippy::wildcard_in_or_patterns
- Clippy::uninlined_format_args
- Allow Colours::new call with self
- Clippy::explicit_iter_loop
- Clippy::uninlined_format_args
- Clippy::needless_late_init
- Clippy::useless_conversion
- Clippy::implicit_clone
- Clippy::uninlined_format_args
- Clippy::into-iter-on-ref
- Clippy::semicolon_if_nothing_returned
- Clippy::into_iter_on_ref
- Clippy::needless_lifetimes
- Clippy::uninlined_format_args
- Trivial clippy lints
- Clippy::semicolon_if_nothing_returned
- Clippy::semicolon_if_nothing_returned
- Clippy::manual_let_else
- Clippy::semicolon_if_nothing_returned
- Clippy::semicolon_if_nothing_returned
- Clippy::uninlined_format_args
- Clippy::manual_let_else
- Clippy::manual_let_else
- Clippy::manual_let_else
- Clippy::manual_let_else
- Clippy::manual_let_else
- Fix trivial cast
- Clippy::needless-borrow
- TerminalWidth::deduce to -w/--width

### Ci

- Create pull_request_template.md
- Add clippy check
- Add dependabot updater

### Doc

- Create SECURITY.md
- Create CONTRIBUTING.md

## [0.10.6] - 2023-08-07

### Bug Fixes

- Rename eza-colors-explanation
- Exa -> eza in manpage

### Documentation

- Adding --git-repos to help.

### Features

- Use GIT_DIR env var to find the repo
- Add color explanations

### Miscellaneous Tasks

- Release 0.10.6

### Doc

- Add aur, nixpkgs installation

### Git

- Use GIT_DIR env var to find the repo
- Use open_from_env before discover

## [0.10.5] - 2023-08-03

### Bug Fixes

- Output wraps in terminal
- Respect icon spacing

### Miscellaneous Tasks

- Release 0.10.5

## [0.10.4] - 2023-08-02

### Bug Fixes

- Syntax error

### Features

- Added ".out" files for latex
- Add changelog generation

### Miscellaneous Tasks

- Release 0.10.4

## [0.10.3] - 2023-07-31

### Bug Fixes

- More JPG extensions
- Add compression icon to .tXX files #930
- Dereferencing linksfile size.
- Dereferencing links users.
- Dereferencing links groups.
- Dereferencing links permissions.
- Dereferencing links timestamps.
- Add Svelte icon
- Fish completion for -i/--inode option
- Typo
- Use eprintln instead
- Use stderr on no timezone info
- Bump openssl-src from 111.15.0+1.1.1k to 111.26.0+1.1.1u
- Bump openssl-src from 111.15.0+1.1.1k to 111.26.0+1.1.1u
- Changed bin name via cargo.toml
- Change man pages to reffer to new binary name
- Change completions to new binary name
- Change completion file names
- Change name to eza
- Bump git2 from 0.13.20 to 0.16.1
- Fixed grid bug
- Fixed grid bug
- Bump rust to 1.71.0
- Take -a and -A equally serious
- Changed default folder icon
- Add clippy as part of the toolchain
- Change license icon
- Change gpg icons to keys
- Add icon for ocaml (.ml extension)
- Better license icon
- Replace obsolete icons
- Add Emacs icon for .el and org-mode for .org
- Added icons for .rmeta
- Add icon support for .mjs, .cjs, .mts, .cts files
- Add webpack.config.cjs to immediate files list
- .ipynb icon comment
- Removed result
- Update --version info
- Sort is_immediate
- Add flake, autoconf, cargo lock
- Added trailing commas
- Update snapscraft.yaml
- Remove accidentally commited test files

### Feat

- Add JPF to image filetype

### Features

- Add support Typescript and ReasonML projects
- New Icons and CLI argument to suppress icons
- Add sty file
- Add julia file extension icon
- Add symlink dereferencing flag
- Add -X/--dereference completions
- Add -X/--dereference completions
- Symlinks report their target's valid size
- Update Cargo.toml to optimise binaries for size
- Add status for git repos
- Add selinux contexts support
- Add -o shorcut to --octal-permissions
- Hyperlink flag
- Update Cargo.toml to optimise binaries for size 
- Add git-status-.* completions
- Zsh add git-status-.* completions
- Add git-status-.* completions
- Add Zig module icons
- Add icon for Vagrantfile
- Add git icon to .gitignore_global file
- Left align relative time
- Add support for --time-style=relative
- Add vim icon
- Add justfile
- Add pxm
- Add compressed types
- Add compressed icons

### Fixup

- Split prefix tests by property

### Improve

- Vim icon

### Makefile

- Be compatible with BSD and OS X

### Miscellaneous Tasks

- Update zoneinfo_compiled, datetime to 0.5
- Update users to 0.10
- PR feedback
- Bump to v0.10.2
- Bump to v0.10.3
- Update cargo lock

### Refactor

- Use shorthand fields
- Removed commented code
- Sorted file types, color table

### StatResult

- :Path -> Dir

### Styling

- Add icon for reStructuredText (src) files

### Testing

- Change to /usr/bin/env bash

### ToStr

- :to_str -> ToString::to_string

### Add

- Mp2 audio format icon

### Build

- Use binary name only

### Ci

- Remove unused .github files
- Remove unused .github files
- Create unit-tests.yml
- Create unit-tests.yml
- Add trivial nix flake
- Add treefmt, rust-toolchain, nixfmt
- Add .#test, .#clippy, .#check
- Add nix flake
- Change branch
- Bump rust to 1.71.0
- Automatically mark issues/PRs stale
- Run tests when building with nix
- Moving actions to dtolnay's version
- Update Cargo.toml
- Create labeler.yml
- Add snap to labeler.yml
- Add filetype.rs autolabel

### Details

- `filter` is only used when recursing

### Doc

- Add -X/--dereference flag
- Change name in README.md
- Add `nix run` to readme
- Fix flow issue
- Fix typos
- Add mandatory snowflake emoji
- Document nix flake development
- Document nix flakew
- Update README.md
- Update README.md
- Update README.md
- Update README.md
- Update README.md
- Readme change screenshot to eza
- Add CoC badge to readme
- Add CODE_OF_CONDUCT.md
- Add crates.io badge, license badge
- Fix links
- Update README.md
- Update README.md

### Documentation

- Add hint how to install exa on Android / Termux

### Git-feature

- Display if a file is updated but unmerged (conflicted)

### Icons

- Add Gentoo for .ebuild

### Io

- :Result -> IOResult

### Src/main.rs

- Remove clippy::unnested_or_patterns

### Vagrant

- Update apt before installing


