<!--
SPDX-FileCopyrightText: 2023-2024 Christina Sørensen
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-FileContributor: Christina Sørensen
SPDX-FileContributor: fxrdhan

SPDX-License-Identifier: EUPL-1.2
-->
# Configuration, Environment Variables & Themes

`lez` can be configured through structured configuration files (TOML or YAML), environment variables, and custom theme files. Command-line flags always override defaults set in configuration files.

## Configuration files

### Discovery and precedence

From highest to lowest priority:

1. **CLI flag**: `--config <PATH>` (or `--no-config` to skip all config files)
2. **Environment variable**: `LEZ_CONFIG_FILE`
3. **Per-directory (local) config** *(disabled by default for security)*: `.lez.toml`, `.lez.yaml`, `.lez.yml`, `.eza.toml`, or `.eza.yaml` in the current working directory. Loaded only when explicitly opted in via `LEZ_ALLOW_LOCAL_CONFIG=1` or `[config]` (`allow_local = true` or `trusted_dirs = [...]`) in the global config file. Local configs must not be symlinks, must be at most 1 MiB, and on Unix must be regular files owned by the current effective UID, not group- or world-writable, and not inside a world-writable non-sticky directory.
4. **Global config**: `config.toml`, `lez.toml`, `config.yaml`, or `config.yml` in the configuration directory (`$LEZ_CONFIG_DIR`, then `$XDG_CONFIG_HOME/lez`, otherwise `~/.config/lez` on Linux, `~/Library/Application Support/lez` on macOS, or `%APPDATA%\lez` on Windows)
5. **Built-in defaults**

### Example `config.toml`

```toml
[display]
header = true
time_style = "relative-recent"

[icons]
icons = "auto"
spacing = 1
probe_empty_dirs = "auto"
probe_empty_dirs_paths = ["/mnt/user/projects"]

[filter]
git_ignore = true

[git]
git_glyphs = true
```

See the full annotated sample in [config.example.toml](config.example.toml).

## Environment variables

Most `lez`-specific variables follow the lookup order `LEZ_*`, then `EZA_*`, then `EXA_*` (when supported), then standard generic variables.

| Variable | Description |
| --- | --- |
| `LEZ_CONFIG_FILE` / `EZA_CONFIG_FILE` / `EXA_CONFIG_FILE` | Explicit path to a configuration file (`.toml`, `.yaml`, or `.yml`). |
| `LEZ_ALLOW_LOCAL_CONFIG` | Opt in (`1`, `true`, `yes`) or explicitly disable (`0`, `false`, `no`) loading per-directory config files such as `.lez.toml` from the current working directory (default: disabled). |
| `LEZ_CONFIG_DIR` / `EZA_CONFIG_DIR` | Directory containing `config.toml` and `theme.yml` (default: `$XDG_CONFIG_HOME/lez`, or OS config directory). |
| `LEZ_THEME` / `EZA_THEME` | Name of a theme in the `themes/` folder of the configuration directory, replacing `theme.yml` (`--theme` overrides it). |
| `LEZ_COLORS` / `EZA_COLORS` / `EXA_COLORS` / `LS_COLORS` | Colour and extension styling using ANSI escape codes. `LS_COLORS` is ignored when a theme file is loaded; `LEZ_COLORS` and `EZA_COLORS` still layer over the theme. |
| `LEZ_MIN_LUMINANCE` / `LEZ_MAX_LUMINANCE` | Minimum and maximum luminance (`-100..=100`) for `--color-scale`. |
| `COLORTERM` / `TERM` | `--color-scale` emits 24-bit truecolor when `COLORTERM` is `truecolor` or `24bit`, or `TERM` ends in `-direct` or `-truecolor`; otherwise it maps to the nearest 256-colour entry. |
| `NO_COLOR` | Disables colours when set to any non-empty string; `--color=always` overrides it. |
| `LEZ_ICONS_AUTO` / `EZA_ICONS_AUTO` / `EXA_ICONS_AUTO` | Enables `--icons=auto` when set (overridden by an explicit `--icons=WHEN`). |
| `LEZ_ICON_SPACING` / `EZA_ICON_SPACING` / `EXA_ICON_SPACING` | Spaces inserted after Nerd Font icons (default: `1`). |
| `LEZ_PROBE_EMPTY_DIRS` | Controls when directories are probed for emptiness (`always`, `auto`/`automatic`, or `never`). Overrides `LEZ_NO_EMPTY_DIR_ICON` when set to a recognized value. |
| `LEZ_NO_EMPTY_DIR_ICON` / `EZA_NO_EMPTY_DIR_ICON` / `EXA_NO_EMPTY_DIR_ICON` | Gives every directory the same icon when set, avoiding per-directory `stat`/read round trips on FUSE or network mounts (legacy alias for `LEZ_PROBE_EMPTY_DIRS=never`). |
| `LEZ_QUOTING_STYLE` / `EZA_QUOTING_STYLE` | Default quoting style for names with spaces or special characters (`always`, `auto`, `never`). |
| `QUOTING_STYLE` | GNU `ls` quoting style, consulted when `LEZ_QUOTING_STYLE` and `EZA_QUOTING_STYLE` are unset (`literal` -> `never`, `shell`/`shell-escape` -> `auto`, `shell-always`/`shell-escape-always` -> `always`). |
| `LEZ_STDIN_SEPARATOR` / `EZA_STDIN_SEPARATOR` | Delimiter for paths read with `--stdin` (ignored by `--stdin0`; default: `\n`). Supports escapes (`\0`, `\n`, `\t`, `\x00`) and `null`/`nul`. |
| `LEZ_SIZE_DIGITS` / `EZA_SIZE_DIGITS` / `EXA_SIZE_DIGITS` | Default digits (`1..=8`) for formatted file sizes, counting the decimal point (default: `3`). |
| `LEZ_PERCENT_DIGITS` / `EZA_PERCENT_DIGITS` / `EXA_PERCENT_DIGITS` | Default decimal digits (`0..=8`) for percentages in `--code` and `--loc` (default: `1`). |
| `LEZ_GRID_ROWS` / `EZA_GRID_ROWS` / `EXA_GRID_ROWS` | Minimum number of rows required before `--grid --long` activates. |
| `LEZ_FLAGS_FORMAT` / `EZA_FLAGS_FORMAT` | Display format for file flags (`short` or `long`). |
| `LEZ_WINDOWS_ATTRIBUTES` / `EZA_WINDOWS_ATTRIBUTES` | Display format for Windows file attributes (`short` or `long`). |
| `LEZ_MIME_TYPES` / `EZA_MIME_TYPES` | Enables MIME-type detection for styling (Unix only). |
| `LEZ_OVERRIDE_GIT` / `EZA_OVERRIDE_GIT` / `EXA_OVERRIDE_GIT` | Overrides Git integration behaviour. |
| `LEZ_STRICT` / `EZA_STRICT` / `EXA_STRICT` | Enables strict argument checking (refuses duplicate or conflicting flags) when non-empty. |
| `LEZ_DEBUG` / `EZA_DEBUG` / `EXA_DEBUG` | Prints diagnostic logging to stderr when non-empty. |
| `TIME_STYLE` | Default timestamp style (`default`, `iso`, `long-iso`, `full-iso`, `relative`, `relative-recent`, `+<FORMAT>`, `locale`, or `posix-<STYLE>`). Invalid values exit with code `3`. |
| `COLUMNS` | Overrides terminal width when determining grid layout. |
| `LC_ALL` / `LC_COLLATE` / `LC_TIME` / `LANG` | POSIX locale collation, number formatting, and time formatting. |

## Custom themes

Place a `theme.yml` file in your configuration directory (or an existing `eza` configuration directory, used as fallback when no `lez` directory exists) to customise colours and icons without encoding `LS_COLORS` strings by hand. See the annotated sample in [theme.yml](theme.yml).

### Named themes

Store multiple themes under `themes/NAME.yml` or `themes/NAME.yaml` inside the configuration directory and select one using (in order):

1. `--theme=NAME` (or a path containing a directory separator, such as `--theme=./night.yml`)
2. `LEZ_THEME=NAME`
3. `name = "NAME"` under `[theme]` in your configuration file

Naming a theme that does not exist exits with an error.

### Interaction with `LS_COLORS`

When a theme file is active, `LS_COLORS` is not read—so system defaults set by `dircolors` do not overwrite your theme. `LEZ_COLORS` and `EZA_COLORS` are still layered on top of the theme. Use `--explain` on any listing to inspect which rule coloured a file name and chose its icon.

### Schema validation in IDEs

Enable autocomplete and validation in VS Code, Neovim, or Zed by adding the bundled JSON Schema directive at the top of `theme.yml`:

```yaml
# yaml-language-server: $schema=https://raw.githubusercontent.com/fxrdhan/lez/main/docs/theme-schema.json

filekinds:
  directory: { foreground: Blue, is_bold: true }
  symlink: { foreground: Cyan }
```

For full styling syntax, see [`lez_colors-explanation(5)`](../man/lez_colors-explanation.5.md) and [`lez_colors(5)`](../man/lez_colors.5.md).
