<!--
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-License-Identifier: EUPL-1.2
-->
# Migrating from `eza`

`lez` is a fork of `eza` v0.23.5 (`471bfbc7`). Most everyday commands, flags, `theme.yml` files, and `EZA_*` / `EXA_*` environment variables still work as fallbacks. This guide lists the breaking changes and intentional behavioural differences between `eza` v0.23.5 and `lez` v0.32.0, plus unreleased changes currently on `dev`.

## What carries over unchanged

- **Environment variables**: `EZA_*` and `EXA_*` variables remain supported as fallbacks behind `LEZ_*` (see [CONFIGURATION.md](CONFIGURATION.md)).
- **Configuration directory**: If no `lez` config directory exists yet, `lez` falls back to your existing `eza` directory (`$XDG_CONFIG_HOME/eza` or OS config dir) and reads `theme.yml`.
- **Standard flags and layouts**: `-l`, `-a`, `-T`, `-R`, `-G`, `-1`, `--git`, `--group-directories-first`, `--time-style`, and most long flags keep their names.

*(The project was named `lsr` through v0.24.1 before renaming to `lez` in v0.25.0 to avoid colliding with `rockorager/lsr` on crates.io.)*

## Summary of differences

| Area | `eza` v0.23.5 | `lez` | How to migrate |
| --- | --- | --- | --- |
| Optional-value flags | `-F always`, `--color always`, `--icons auto` accepted spaces | All 10 optional-value flags require `=` (v0.24.0+, `--probe-empty-dirs` on `dev`) | Write `-F=always`, `--color=always`, `--icons=auto`, `--color-scale=age,size` |
| `-t` / `-lt` | Always expects a time field (`-lt` alone errors; `-lt acc` selects access time) | Bare `-t`, `-lt`, and `-ltr` sort by modification time like GNU `ls` (v0.24.0+); on `dev`, spaced `-lt <field>` and `-l -t <field>` select a field (short or full name) unless an entry with that name exists on disk | Keep `-lt` / `-ltr` for sorting; use `-lt=acc`, `-l -t=accessed`, or `--time acc` to force a field, `-lt -- acc` to force a path |
| `-v` | Prints version and exits | Sorts numerically within names like `ls -v` (v0.27.0+) | Use `lez --version` |
| `--sort=newest` / `oldest` | `new`/`newest` sorted oldest first; `old`/`oldest` sorted newest first | `new`/`newest` sorts newest first; `old`/`oldest` sorts oldest first (v0.24.0+) | Swap if a script relied on `eza`'s inverted order |
| Piped stdin | Automatically reads filenames from stdin whenever stdin is not a TTY | Reads stdin only when `--stdin` or `--stdin0` is given (v0.24.0+) | Add `--stdin` (or `--stdin0` for NUL-separated input) |
| `theme.yml` + `LS_COLORS` | Layered together | Loading a theme ignores `LS_COLORS`; `LEZ_COLORS` / `EZA_COLORS` still layer on top (v0.29.0+) | Put overrides in `theme.yml` or `LEZ_COLORS`, or pass `--no-config` without `--theme` |
| `LS_COLORS` case variants | Case-insensitive | Case-differing pairs (`*.c=33:*.C=36`) each match their own case like GNU `ls` 9.2+ (v0.29.0+) | No change unless relying on the last rule winning regardless of case |
| `--color-scale` colours | Always emitted 24-bit truecolor | Falls back to 256-colour unless truecolor is advertised (v0.30.0+) | Set `COLORTERM=truecolor` over `ssh` or `sudo` if needed |
| Quoting & non-UTF-8 bytes | Basic quoting; `U+FFFD` replacement for invalid UTF-8 | Shell-safe ANSI-C `$'...'` quoting for control chars, BiDi controls (v0.32.0+), and invalid UTF-8 on Unix (v0.30.0+) | Use `-N` / `--literal` / `--quotes=never` for unquoted names, or `--zero` for NUL-delimited scripts |
| `QUOTING_STYLE` | Ignored | Honoured after `LEZ_QUOTING_STYLE` / `EZA_QUOTING_STYLE` (v0.29.0+) | Set `LEZ_QUOTING_STYLE` or pass `--quotes` to override shell defaults |
| Local config files | Not supported | `.lez.toml` / `.eza.toml` disabled by default since v0.32.0 | Opt in with `LEZ_ALLOW_LOCAL_CONFIG=1` or `[config]` in global `config.toml` |
| `TIME_STYLE` & env validation | Invalid `TIME_STYLE` fell back to `default`; no `locale` / `posix-` support | Honours GNU `locale` / `posix-STYLE`; invalid `TIME_STYLE`, luminance bounds, or `COLUMNS` exit `3` (v0.28.5+); invalid `TZ` falls back to UTC (v0.30.0+) | Fix invalid env values; replace `chrono`-only `%#z` in custom `--time-style=+...` |
| Exit code on denied dirs | Printed error message and returned `0` | Returns `13` when directories are skipped due to permission denied (v0.24.0+) | Handle exit `13` in scripts that ignore unreadable subtrees |
| `-Z` / `--context` | Silently dropped on macOS and Windows | Prints a `?` column on macOS and Windows (v0.28.5+) | Omit `-Z` on platforms without security contexts if you don't want `?` |
| Empty-directory icon probing | Probed every directory | Skips remote, FUSE, and automount mounts by default (v0.32.0+); configurable on `dev` | Pass `--probe-empty-dirs=always` or configure `[icons] probe_empty_dirs_paths` (on `dev`) |
| `--smart-group` | Passive modifier (only affected `--group` / `-g`) | Implied `--group` in v0.24.0–v0.32.0; restored to passive modifier on `dev` | Pass `-g --smart-group` when using `dev` or newer releases |
| `--loc` / `--code` + `--git-ignore` | Dropped explicitly passed ignored entries from totals | Aligns denominator and `--code` totals with listed entries, including tracked files inside ignored directories (on `dev`) | Expect percentages to match the listed entries rather than exceeding `100%` |

## Key migration details

### 1. Optional-value flags require `=`

In `eza`, optional-value flags consumed the next space-separated word, so commands like `eza --color *.md` failed and `eza -T --absolute /some/path` swallowed the path. `lez` requires `=` for explicit values on all 10 optional-value flags:

- `-F`, `--classify[=WHEN]` (`always`, `auto`, `automatic`, `never`)
- `--color[=WHEN]`, `--colour[=WHEN]` (`always`, `auto`, `automatic`, `never`)
- `--color-scale[=FIELDS]`, `--colour-scale[=FIELDS]` (comma-separated: `all`, `age`, `size`)
- `--icons[=WHEN]` (`always`, `auto`, `automatic`, `never`)
- `--hyperlink[=WHEN]` (`always`, `auto`, `automatic`, `never`)
- `--quotes[=WHEN]` (`always`, `auto`, `automatic`, `never`)
- `--absolute[=MODE]` (`on`, `yes`, `off`, `no`, `follow`)
- `--code[=MODE]` (`lines`, `percent`, `both`)
- `--loc[=MODE]` (`lines`, `percent`, `both`)
- `--probe-empty-dirs[=WHEN]` (`always`, `auto`, `automatic`, `never`; added on `dev`)

```sh
# eza
eza -F always
eza -lF always
eza --color auto *.md
eza --color-scale age,size
eza --icons always --hyperlink auto src

# lez
lez -F=always
lez -lF=always
lez --color=auto *.md
lez --color-scale=age,size
lez --icons=always --hyperlink=auto src
```

If a space-separated word after one of these bare flags does not exist on disk and matches a valid value for that flag, `lez` still exits `2` as a missing path and prints a hint on stderr:

```text
"always": No such file or directory (os error 2)
lez: optional values require '='; did you mean '-lF=always'?
```

Passing `--` (for example `lez -F -- always`) forces the word to be treated as a path and suppresses the hint.

### 2. `-t` follows GNU `ls` sorting

`lez` treats bare `-t`, `-lt`, and `-ltr` as sorting by modification time (`--sort=age`, newest first; `-r` reverses to oldest first).

With `-l` or `--long`, any spaced timestamp field name (short or full: `mod`/`m`/`modified`, `acc`/`accessed`, `ch`/`changed`, `cr`/`created`) after `-t` or grouped `-lt` selects that field on `dev` (after v0.32.0) unless an entry with that name exists on disk. If an entry with that name does exist, `lez` always lists the entry rather than swallowing it. Use explicit syntax whenever you want no ambiguity:

```sh
# Sort by modification time (newest first / oldest first)
lez -lt
lez -ltr

# Always select a timestamp field even if a file shares that name
lez -lt=acc foo
lez -l -t=accessed foo
lez --time acc foo

# Always treat `acc` as a path
lez -lt -- acc foo
```

### 3. `-v` sorts numerically instead of printing the version

Starting in v0.27.0, `-v` sorts embedded numbers by value (`--sort=name`, matching `ls -v`). Replace `eza -v` with `lez --version`.

### 4. `--sort=newest` and `--sort=oldest`

In `eza` v0.23.5, `new`/`newest` sorted oldest first and `old`/`oldest` sorted newest first. In `lez`, `new`/`newest` puts the newest entries first and `old`/`oldest` puts the oldest entries first.

### 5. Piped input requires `--stdin` or `--stdin0`

`eza` v0.23.5 switched to reading paths from stdin whenever stdin was not a TTY, including when redirected from `/dev/null`. `lez` reads stdin only when asked:

```sh
# eza
find . -maxdepth 2 | eza -l

# lez
find . -maxdepth 2 | lez -l --stdin
fd -0 | lez -l --stdin0
```

`--stdin0` reads NUL-separated paths regardless of `LEZ_STDIN_SEPARATOR`.

### 6. Themes, `LS_COLORS`, and `--color-scale`

- **Themes replace `LS_COLORS`** (v0.29.0+): When `theme.yml` or `--theme=NAME` is loaded, `LS_COLORS` is ignored so system `dircolors` defaults do not override the theme. `LEZ_COLORS` and `EZA_COLORS` still layer on top. Run `lez --no-config` (without `--theme`) to use `LS_COLORS` directly.
- **Case-sensitive `LS_COLORS` globs** (v0.29.0+): Pairs that differ only in case (`*.c=33:*.C=36`) each match only their own case.
- **256-colour fallback for `--color-scale`** (v0.30.0+): `lez` emits 24-bit truecolor when `COLORTERM` is `truecolor` or `24bit`, `TERM` ends in `-direct` or `-truecolor`, or on a Windows console. Elsewhere it maps shades to the nearest 256-colour entry. Export `COLORTERM=truecolor` over `ssh` or `sudo` if you want 24-bit gradients.

### 7. Quoting, non-UTF-8 names, and `QUOTING_STYLE`

- `--quotes=auto` uses shell-safe quoting matching GNU `ls`, including ANSI-C `$'...'` escapes for control characters, Unicode bidirectional (BiDi) control characters (v0.32.0+), and invalid UTF-8 bytes on Unix (v0.30.0+) instead of `U+FFFD`.
- `QUOTING_STYLE` is honoured when `LEZ_QUOTING_STYLE` and `EZA_QUOTING_STYLE` are unset (`literal` → `never`, `shell` / `shell-escape` → `auto`, `shell-always` / `shell-escape-always` → `always`).
- Use `-N` / `--literal` (or `--quotes=never`) for unquoted names, or `--zero` for raw NUL-delimited output with colours disabled.

### 8. Environment variables, config files, and time parsing

- **Precedence**: `LEZ_*` > `EZA_*` > `EXA_*` > generic variables (`TIME_STYLE`, `QUOTING_STYLE`, `COLUMNS`, `NO_COLOR`).
- **Config directory**: `$LEZ_CONFIG_DIR` / `$EZA_CONFIG_DIR`, then `$XDG_CONFIG_HOME/lez` (or OS config dir), falling back to `eza` if `lez` does not exist.
- **Local config opt-in** (v0.32.0+): Per-directory `.lez.toml`, `.lez.yaml`, `.lez.yml`, `.eza.toml`, and `.eza.yaml` files are disabled by default. Opt in via `LEZ_ALLOW_LOCAL_CONFIG=1` or `[config]` (`allow_local = true` / `trusted_dirs = [...]`) in your global config. See [CONFIGURATION.md](CONFIGURATION.md).
- **Stricter validation**:
  - `TIME_STYLE` accepts GNU `locale` and `posix-<STYLE>`, and invalid values exit `3` instead of falling back to `default`.
  - Invalid `LEZ_MIN_LUMINANCE`, `LEZ_MAX_LUMINANCE`, or `COLUMNS` values exit `3`.
  - Invalid `TZ` falls back to `UTC` (matching GNU `ls`).
  - Custom `--time-style=+...` uses `jiff`'s `strftime` parser (v0.30.0+); `chrono`-only `%#z` is rejected when options are read.

### 9. Exit codes and platform behaviour

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Runtime I/O error |
| `2` | Missing input path |
| `3` | Invalid CLI option or environment value |
| `13` | Permission denied (including unreadable directories skipped during traversal) |

Other platform notes:

- `-Z` / `--context` renders `?` on macOS and Windows instead of being silently dropped.
- Empty-directory icon probing skips remote, FUSE, and automount filesystems by default (v0.32.0+); on `dev`, use `--probe-empty-dirs=always`, `LEZ_PROBE_EMPTY_DIRS`, or `[icons] probe_empty_dirs_paths` to override.

### 10. Shell setup and completions

```sh
alias ls=lez

# Load completions directly from the binary (bash, zsh, fish, nushell, powershell)
lez --completions=zsh
```

For full details on flags, config keys, installation channels, and version-by-version history, see [OPTIONS.md](OPTIONS.md), [CONFIGURATION.md](CONFIGURATION.md), [../INSTALL.md](../INSTALL.md), and [../CHANGELOG.md](../CHANGELOG.md).
