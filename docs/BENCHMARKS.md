<!--
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-License-Identifier: EUPL-1.2
-->
# Benchmarks

Measured on **`lez` v0.31.0** (release build from this repository) against [eza](https://github.com/eza-community/eza) v0.23.5 (Homebrew, the upstream release `lez` forked from) and [lsd](https://github.com/lsd-rs/lsd) v1.2.0 (Homebrew).

## Environment and methodology

- **Platform**: macOS (`arm64`, Apple silicon), warm page cache, `stdout` and `stderr` redirected to `/dev/null`.
- **Execution**: interleaved runs via Python `subprocess.run` (`time.perf_counter_ns`), running one iteration of each binary per round to reduce thermal and scheduling drift (5 warmups + 25 runs per binary; 3 warmups + 15 runs for the 10,000-file long view).
- **Flags**: `--color=always` on all three binaries to reflect interactive styling cost; `--no-config` on `lez` and `--ignore-config` on `lsd` (`eza` 0.23.5 has no config-file flag); `--icon=never` on `lsd` because `lsd` enables icons by default while `lez` and `eza` do not.

## Wall-clock runtime

Lower is faster. Ratios compare each binary's mean against `lez` v0.31.0 (`> 1.00×` means `lez` was faster).

| Workload | `lez` 0.31.0 (mean ± σ) | `eza` 0.23.5 (mean ± σ) | `lsd` 1.2.0 (mean ± σ) | vs `eza` | vs `lsd` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Grid view, 10,000 files (`-G`) | **26.5 ± 0.4 ms** | 61.9 ± 1.6 ms | 440.5 ± 25.7 ms | 2.34× | 16.6× |
| Grid view, 10,000 files (`--sort=lexicographic`) | **25.4 ± 0.5 ms** | — | — | 2.44× | 17.3× |
| Directory-grouped, 10,000 entries incl. 3,000 symlinks | **48.6 ± 2.4 ms** | 140.0 ± 4.3 ms | 461.4 ± 34.2 ms | 2.88× | 9.49× |
| Recursive tree, 10,000 files (100 × 100) | **36.5 ± 1.7 ms** | 84.1 ± 4.7 ms | 437.0 ± 27.3 ms | 2.30× | 12.0× |
| Long view, 10,000 files (`-l`) | **148.0 ± 2.6 ms** | 246.3 ± 4.5 ms | 498.5 ± 26.0 ms | 1.66× | 3.37× |
| Long view with Git status, this repository (`-l --git`) | 23.9 ± 1.9 ms | 22.9 ± 1.6 ms | **21.7 ± 2.3 ms** | 0.96× | 0.91× |

On the small Git repository listing, total time is dominated by Git status discovery and all three binaries finish within ~2 ms of each other.

Note that `lez` sorts through an ICU collator by default so accents, case, and digit runs order naturally. Passing `--sort=lexicographic` switches to raw code-point comparison when you want slightly lower sorting overhead.

## Memory footprint

Measured on the 10,000-file grid view (`--color=always`) using `/usr/bin/time -l` on macOS (median of 5 runs):

| Binary | Max RSS | Peak memory footprint |
| --- | ---: | ---: |
| `lsd` 1.2.0 | **12.8 MiB** | **9.4 MiB** |
| `lez` 0.31.0 | 20.2 MiB | 16.3 MiB |
| `eza` 0.23.5 | 26.1 MiB | 22.4 MiB |

`lez` uses roughly 23% less peak RSS (and 27% less peak memory footprint) than `eza` on this workload, while `lsd` uses the least memory overall.

## Where `lez`'s speedups come from

- **Lazy metadata and timezone loading**: file metadata is populated behind `OnceLock` only when a view needs it, and the local timezone database is loaded only when rendering timestamps (such as `-l` or `--json`).
- **In-memory styling before disk probes**: extension and filename styles are resolved before checking mode bits or executability, avoiding unnecessary `stat` calls.
- **Symlink memoization and parallel sorting**: directory-target lookups for symlinks are memoized during grouping, and large listings (above 2,048 entries) sort in parallel across cores.

## Reproducing

With `hyperfine` installed:

```sh
mkdir -p /tmp/lez-bench && seq -w 1 10000 | xargs -I{} touch /tmp/lez-bench/file_{}.txt

hyperfine --warmup 5 \
  'lez -G --no-config --color=always /tmp/lez-bench' \
  'eza -G --color=always /tmp/lez-bench' \
  'lsd --ignore-config --color=always --icon=never /tmp/lez-bench'

hyperfine --warmup 3 \
  'lez -l --no-config --color=always /tmp/lez-bench' \
  'eza -l --color=always /tmp/lez-bench' \
  'lsd -l --ignore-config --color=always --icon=never /tmp/lez-bench'
```

If you add icons when comparing against `eza`, pass `--icons=auto` rather than a bare `--icons`; `eza` treats the argument after bare `--icons` as the flag's value and rejects a path, while `lez` accepts both.

To check peak memory on macOS:

```sh
/usr/bin/time -l lez -G --no-config --color=always /tmp/lez-bench >/dev/null
```
