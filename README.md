<!--
SPDX-FileCopyrightText: 2023-2024 Christina Sørensen
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-FileContributor: Christina Sørensen
SPDX-FileContributor: fxrdhan

SPDX-License-Identifier: EUPL-1.2
-->
<div align="center">

# lez

**A fast, modern replacement for `ls`, written in Rust.**

An actively maintained fork of [eza](https://github.com/eza-community/eza) with structured JSON output, configuration files, archive inspection, and prebuilt cross-platform binaries.

[![GitHub release](https://img.shields.io/github/v/release/fxrdhan/lez)](https://github.com/fxrdhan/lez/releases/latest)
[![crates.io downloads](https://img.shields.io/crates/d/lez?label=crates.io%20downloads)](https://crates.io/crates/lez)
[![License](https://img.shields.io/badge/License-EUPL--1.2-blue.svg)](LICENSE.txt)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Ffxrdhan%2Flez%2Fdev%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&label=Rust&suffix=%2B&color=orange)](https://www.rust-lang.org/)
[![binary cache](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fapp.cachix.org%2Fapi%2Fv1%2Fcache%2Flez&query=%24.name&label=binary%20cache&suffix=.cachix.org&color=blue)](https://app.cachix.org/cache/lez)
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Ffxrdhan%2Flez%2Frefs%2Fheads%2Fbadges%2Fcoverage.json)](https://github.com/fxrdhan/lez/actions/workflows/ci.yml?query=branch%3Adev)

[Installation](#installation) · [Quick start](#quick-start) · [Comparison](#comparison) · [Benchmarks](#benchmarks) · [Documentation](#documentation)

</div>

![Two terminal windows running lez with icons. The dark window lists repositories with branch and Git status followed by a tree view. The light window shows octal permissions, grid-details with relative times, and a plain grid.](docs/images/screenshots.png)

## Highlights

- **Fast on large directories** — lazy `OnceLock` metadata, in-memory style checks before `stat`, symlink memoization, parallel sorting, and lazy timezone loading keep listings fast without paying for unused columns.
- **Rich, safe terminal output** — Nerd Font icons, 24-bit colour scaling with automatic 256-colour fallback, OSC 8 hyperlinks, `--explain` to inspect why an entry received its colour and icon, and shell-safe quoting for non-UTF-8 Unix names.
- **Git-aware** — per-file and per-repository status (including `git add -N` / colocated Jujutsu workspaces) with optional Nerd Font glyphs via `--git-glyphs`.
- **Built for scripting and inspection** — structured JSON output (`--json`), `.tar` and `.zip` listing without decompression (`--inspect-archives`), and NUL-delimited stdin (`--stdin0`).
- **Flexible filtering and LOC counting** — filter with `--include-glob`, `--ignore-glob`, and `--since`, or get comment-aware lines-of-code breakdowns across 55 languages (`--code`, `--loc`), including Markdown fenced blocks.
- **Configurable and themeable** — global and per-directory TOML/YAML configuration (`config.toml`, `.lez.toml`), named themes (`--theme`), and a bundled JSON Schema for IDE autocomplete.
- **Broad platform support** — Linux file flags and POSIX capabilities, macOS Finder tags (`-e`), BSD/Windows attributes, and prebuilt binaries for Linux (glibc and static musl), macOS, Windows, FreeBSD, and iOS.

## Installation

```sh
# Homebrew (macOS & Linux)
brew install fxrdhan/tap/lez

# Standalone installer (Linux glibc/musl, macOS & FreeBSD)
curl -fsSL https://raw.githubusercontent.com/fxrdhan/lez/main/packaging/install.sh | bash

# Cargo (prebuilt via cargo-binstall, or compile from crates.io)
cargo binstall lez
cargo install lez

# Nix (x86_64-linux binary cache available via `cachix use lez`)
nix run github:fxrdhan/lez
```

See [INSTALL.md](INSTALL.md) for Debian/Ubuntu `.deb` packages, static musl binaries, Windows, FreeBSD, iOS, Nix Cachix notes, building from source, shell completions, and man pages.

## Quick start

```sh
lez                               # grid view of the current directory
lez -la                           # long view including hidden files
lez -lt                           # long view sorted by newest first
lez -l --git --icons              # long view with Git status and icons
lez -T -L2                        # tree view, two levels deep
lez -l --inspect-archives         # list .tar and .zip contents inline
lez --include-glob '*.rs|*.toml'  # show only matching files
lez --since 2d -lt                # files modified in the last two days
lez --json -l                     # structured JSON output for scripts
lez --code                        # lines of code summary across 55 languages
lez --explain README.md           # show which rules chose colour and icon
```

Add `alias ls=lez` to your shell config to use `lez` in place of `ls`. To load shell completions directly from the binary without separate archives, run `lez --completions=<shell>` (`bash`, `zsh`, `fish`, `nushell`, or `powershell`).

## Comparison

Verified against **`lez` v0.31.0**, **`eza` v0.23.5**, and **`lsd` v1.2.0**:

| Feature | `lez` 0.31.0 | `eza` 0.23.5 | `lsd` 1.2.0 |
| --- | --- | --- | --- |
| Nerd Font icons, colours, tree view, OSC 8 hyperlinks | Yes | Yes | Yes |
| Lines-of-code counter (`--code`, `--loc`) | 55 languages | 52 languages | No |
| Nix store hash abbreviation (`--short-nix`) | Yes | Yes | No |
| Structured JSON export (`--json`) | Yes | No | No |
| Archive inspection (`--inspect-archives`, `.tar` & `.zip`) | Yes | No | No |
| Include globs (`--include-glob`) & time window (`--since`) | Yes | No | No |
| Built-in shell completions (`--completions=SHELL`) | Yes | No | No |
| Colour & icon rule inspection (`--explain`) | Yes | No | No |
| Configuration files | TOML/YAML (global & local) | No | YAML (global / flag) |
| Named themes (`--theme`) & IDE JSON Schema | Yes | No (`theme.yml` only) | No |
| Git status & Nerd Font Git glyphs (`--git-glyphs`) | Yes | Status only | Status only |
| File flags (`-O`, `--flags`) | Linux, macOS, BSD, Windows | macOS, BSD, Windows | No |
| macOS Finder colour tags (`-e`, `--tags`) | Yes | No | No |
| Size & percentage precision (`--size-digits`, `--percent-digits`) | Yes | No | No |
| Custom column order (`--blocks`), `--classic`, emoji icons | No | No | Yes |

## Benchmarks

Mean wall-clock time on macOS (`arm64`, Apple silicon), warm page cache, interleaved runs (`--color=always`, config files disabled, `lsd` with `--icon=never`). Lower is faster:

| Workload | `lez` 0.31.0 | `eza` 0.23.5 | `lsd` 1.2.0 | vs `eza` | vs `lsd` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Grid view, 10,000 files (`-G`) | **26.5 ms** | 61.9 ms | 440.5 ms | 2.34× | 16.6× |
| Directory-grouped, 10,000 entries (3,000 symlinks) | **48.6 ms** | 140.0 ms | 461.4 ms | 2.88× | 9.49× |
| Recursive tree, 10,000 files (100 × 100) | **36.5 ms** | 84.1 ms | 437.0 ms | 2.30× | 12.0× |
| Long view, 10,000 files (`-l`) | **148.0 ms** | 246.3 ms | 498.5 ms | 1.66× | 3.37× |
| Long view with Git status, this repository | 23.9 ms | 22.9 ms | **21.7 ms** | 0.96× | 0.91× |

On large listings, `lez` avoids redundant syscalls through lazy metadata, in-memory style resolution, symlink memoization, and lazy timezone loading; `--sort=lexicographic` skips ICU collation for slightly faster sorts (`25.4 ms` on the 10,000-file grid). On the small Git listing, all three sit within ~2 ms because `libgit2` status work dominates. See [docs/BENCHMARKS.md](docs/BENCHMARKS.md) for standard deviations, peak memory footprint (`20.2 MiB` max RSS vs `26.1 MiB` for `eza` and `12.8 MiB` for `lsd`), and reproduction steps.

## Documentation

| Guide | Contents |
| --- | --- |
| [INSTALL.md](INSTALL.md) | All installation channels, prebuilt archives, Cachix binary cache, completions, and man pages |
| [docs/OPTIONS.md](docs/OPTIONS.md) | Complete CLI flag reference (also available offline via `man lez`) |
| [docs/MIGRATING_FROM_EZA.md](docs/MIGRATING_FROM_EZA.md) | Breaking changes and behavioural differences when switching from `eza` |
| [docs/CONFIGURATION.md](docs/CONFIGURATION.md) | `config.toml` / `.lez.toml`, environment variables, custom themes, and IDE JSON Schema |
| [docs/BENCHMARKS.md](docs/BENCHMARKS.md) | Full benchmark table, memory footprint, methodology, and reproduction commands |
| [CHANGELOG.md](CHANGELOG.md) | Release history ([docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md) for the release-notes guide) |
| [man/](man/) | Manual page sources for `lez(1)`, `lez_colors(5)`, and `lez_colors-explanation(5)` |

## Contributing

Contributions are welcome. Branch off `dev` and open pull requests against `dev` (`main` tracks releases).

- [CONTRIBUTING.md](CONTRIBUTING.md) — development setup and PR workflow
- [AGENTS.md](AGENTS.md) — repository architecture, conventions, and verification rules
- [TESTING.md](TESTING.md) — running and adding unit, integration, and snapshot tests
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — community expectations

## Lineage & license

`lez` is a fork of [eza](https://github.com/eza-community/eza), itself a maintained fork of [exa](https://github.com/ogham/exa) by Benjamin Sago. Most of the foundational codebase comes from Benjamin Sago, Christina Sørensen, and the `eza` contributors, and `lez` continues to review and port upstream issues and pull requests (tracked in [docs/UPSTREAM_TRIAGE.md](docs/UPSTREAM_TRIAGE.md)).

- **exa** — Benjamin Sago ([ogham/exa](https://github.com/ogham/exa)), MIT
- **eza** — Christina Sørensen and contributors ([eza-community/eza](https://github.com/eza-community/eza)), EUPL-1.2
- **lez** — [fxrdhan](https://github.com/fxrdhan), EUPL-1.2

Licensed under the [EUPL-1.2](LICENSE.txt), with original `exa` files remaining under the MIT license per their SPDX headers. *(The project was named `lsr` through v0.24.1 before renaming to avoid colliding with [rockorager/lsr](https://github.com/rockorager/lsr) on crates.io.)*
