<!--
SPDX-FileCopyrightText: 2023-2024 Christina Sørensen
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-FileContributor: Christina Sørensen
SPDX-FileContributor: fxrdhan

SPDX-License-Identifier: EUPL-1.2
-->
# Command-line options

Complete reference for `lez`'s CLI flags. The same documentation ships offline in the [`lez(1)` manual page](../man/lez.1.md) (`man lez`) and in `lez --help`.

Paired flags (such as `--binary` / `--bytes` or `--blocks` / `--blocksize`) follow last-flag-wins semantics. Use `=` to supply an optional value, as in `--classify=always`. Options with a required value, such as `--time`, also accept a space (`--time acc`).

## Display options

- **-1**, **--oneline**: display one entry per line (given with `--long`, the later of the two wins)
- **-G**, **--grid**: display entries as a grid (default)
- **-l**, **--long**: display extended details and attributes
- **-R**, **--recurse**: recurse into directories
- **-T**, **--tree**: recurse into directories as a tree
- **--follow-symlinks**: drill down into symbolic links that point to directories
- **--zero**: end each output entry with a NUL byte instead of a newline, emitting raw unquoted file names with no colors
- **--one-file-system**: do not cross filesystem boundaries when recursing or computing `--total-size`
- **--code[=MODE]**: print lines-of-code summary by language (modes: `lines`, `percent`, `both`)
- **--json**: output file listing and metadata as structured JSON (described under `JSON OUTPUT` in [`lez(1)`](../man/lez.1.md))
- **--explain**: list each entry with the rule that chose the colour of its name (a glob in `LS_COLORS` or `LEZ_COLORS`, a theme entry, a built-in file type, `di`, `ex`…) and the one that chose its icon
- **-x**, **--across**: sort the grid across, rather than downwards
- **-F**, **--classify[=(when)]**: display file type indicators (`always`, `auto`, `never`). Use `-F=always` to set the mode. In `-F always`, `always` is a path.
- **--color=(when)**, **--colour=(when)**: when to use terminal colours (`always`, `auto`, `never`)
- **--color-scale[=(fields)]**, **--colour-scale[=(fields)]**: highlight levels of `fields` distinctly using a comma-separated list of `age` and `size`, or `all` (defaults to `all`; e.g. `--color-scale=age,size`)
- **--color-scale-mode=(mode)**, **--colour-scale-mode=(mode)**: use gradient or fixed colours in `--color-scale` (`fixed` or `gradient`)
- **--theme=(name)**: use the theme `name` from the `themes` folder of the configuration directory instead of `theme.yml` (also `LEZ_THEME`, or `name` under `[theme]` in the configuration file)
- **--icons[=(when)]**: when to display icons (`always`, `auto`, `never`). Icons are [Nerd Font](https://www.nerdfonts.com/) glyphs; without a Nerd Font they render as boxes or question marks
- **--probe-empty-dirs[=(when)]**: when to probe directories to distinguish empty directories from populated ones (`always`, `auto`, `never`; bare flag defaults to `always`). Default `auto` probes local filesystems and skips remote, FUSE, and automount mounts unless listed under `[icons] probe_empty_dirs_paths` in your config file; overrides `LEZ_PROBE_EMPTY_DIRS`, `LEZ_NO_EMPTY_DIR_ICON`, and `[icons] probe_empty_dirs`
- **--spacing=(spaces)**: number of spaces between columns (default: `2` in grid views, `1` in long view; at most `1000`)
- **--no-symlink-targets**: do not show symlink targets (the `-> ...`)
- **--quotes=(when)**: when to quote file names (`always`, `auto`, `never`)
- **-N**, **--literal**: print file names without quoting, as `ls -N` does (equivalent to `--quotes=never`)
- **--summary**: display total summary statistics of entries (directories, files, symlinks, and total)
- **--hyperlink[=(when)]**: when to display entries as OSC 8 hyperlinks (`always`, `auto`, `never`)
- **--absolute=(mode)**: display entries with their absolute path (`on`, `follow`, `off`)
- **--short-nix**: abbreviate Nix store hashes in file names and paths
- **--print-total**: print the total number of files and directories listed
- **--mime-types**: determine file MIME types to better inform styling decisions (Unix only)
- **-w**, **--width=(columns)**: set screen width in columns (clamped to `1..65535`)

## Filtering options

- **-a**, **--all**: show hidden and dot files (use twice to also show `.` and `..`)
- **-A**, **--almost-all**: equivalent to `--all`; included for compatibility with `ls -A`
- **--show-dotfiles**: show dot-prefixed files without showing other hidden files
- **-d**, **--treat-dirs-as-files**: list directories like regular files
- **-L**, **--level=(depth)**: limit the depth of recursion
- **-r**, **--reverse**: reverse the sort order
- **-s**, **--sort=(field)**: field to sort by (see [Parameter values](#parameter-values))
- **-t**: sort by modification time, newest first (`--sort=age`). With a [time field](#time-fields-and-paths), select the timestamp to display.
- **--group-directories-first**: list directories before other files
- **--group-directories-last**: list directories after other files
- **--group-dotfiles-first**: list dotfiles before other files within each directory group
- **-D**, **--only-dirs**: list only directories
- **-f**, **--only-files**: list only files
- **--no-symlinks**: do not show symbolic links
- **--show-symlinks**: explicitly show links (with `--only-dirs` and `--only-files`)
- **--no-system**: do not show system files (Windows only)
- **--no-hidden-attrib**: do not show entries with the hidden attribute (Windows only)
- **--no-hidden-links**: do not show hidden profile links and junctions (Windows only)
- **--git-ignore**: ignore files mentioned in `.gitignore`
- **--no-git-ignore**: do not ignore files mentioned in `.gitignore` (overrides `--git-ignore` and `[filter] git_ignore = true` while keeping `--git`)
- **-W**, **--warn-hidden**: print a tally of hidden and gitignored entries; give twice to always print it
- **--cachedir-ignore**: ignore directories containing a `CACHEDIR.TAG` file
- **--ignore-submodule-contents**: do not list the contents of Git submodules
- **--since=(duration)**: filter and display only files created or modified within the specified duration window (e.g. `10m`, `1h`, `2d`, `1w`)
- **-I**, **--ignore-glob=(globs)**: pipe-separated glob patterns of files to ignore; patterns containing `/` match paths relative to the listing root and the flag may be given multiple times
- **--ignore-glob-ci=(globs)**: pipe-separated glob patterns of files to ignore (case-insensitive)
- **--include-glob=(globs)**: pipe-separated glob patterns of files to list, leaving out files that match none; directories stay listed so `--recurse` and `--tree` can descend into them, and the flag may be given multiple times

## Long view options

Available when running with `--long` (`-l`):

- **-b**, **--binary**: list file sizes with binary prefixes (overrides `--bytes` if passed after)
- **-B**, **--bytes**: list file sizes in bytes, without prefixes (overrides `--binary` if passed after)
- **--size-digits=(NUM)**, **--digits=(NUM)**: number of digits to display for file sizes, counting the decimal point (`1..=8`, default: `3`, as in `2.3M`; also `LEZ_SIZE_DIGITS`)
- **--percent-digits=(NUM)**, **--precision-percent=(NUM)**: number of decimal digits for code shares in `--code` and `--loc` (`0..=8`, default: `1`; also `LEZ_PERCENT_DIGITS`)
- **-g**, **--group**: list each file's group
- **--smart-group**: only show group if it differs from the owner (modifies `--group`; does not enable the group column on its own)
- **-n**, **--numeric**: show user and group as numeric IDs
- **--owner-width=(COLS)**: truncate user and group names wider than `COLS` columns with an ellipsis (`firstname.lastname` becomes `firstna…` under `--owner-width=8`); numeric IDs and `--json` stay whole
- **-h**, **--header**: add a header row to each column
- **-H**, **--links**: list each file's number of hard links
- **-i**, **--inode**: list each file's inode number
- **--loc[=MODE]**: display language and lines-of-code columns (modes: `lines`, `percent`, `both`)
- **-m**, **--modified**: use the modified timestamp field
- **-M**, **--mounts**: show mount details (Linux and macOS only)
- **-S**, **--blocksize**: list the allocated size of each file, in bytes
- **--blocks**: list the allocated size of each file, in blocks
- **-t**, **--time=(field)**: timestamp field to use (`modified` [`mod`, `m`], `accessed` [`acc`], `changed` [`ch`], `created` [`cr`]). See [time fields and paths](#time-fields-and-paths).
- **-u**, **--accessed**: use the accessed timestamp field
- **-U**, **--created**: use the created timestamp field
- **--changed**: use the changed timestamp field
- **--utc**: show timestamps in UTC
- **-X**, **--dereference**: dereference symlinks for file information and sorting
- **-Z**, **--context**: list each file's security context
- **-O**, **--flags**: list file flags and attributes (Linux, macOS, BSD, and Windows)
- **-@**, **--extended**: list each file's extended attributes, ACL entries, and sizes (marks extended attributes with `@` and ACLs with `+`)
- **--no-extended**: do not show the `@` or `+` markers indicating extended attributes or ACLs
- **-e**, **--tags**: list each file's colour tags stored in extended attributes (macOS Finder tags)
- **--inspect-archives**: list the contents of supported archives (`.tar`, `.zip`) in long view, with each entry's file name coloured by type
- **--git**: list each file's Git status, if tracked or ignored
- **--git-glyphs**: display Git status with Nerd Font glyphs instead of ASCII characters
- **--git-repos**: list each directory's Git status, if tracked
- **--git-repos-no-status**: list whether a directory is a Git repository without computing its status (faster)
- **--no-git**: suppress all Git fields and `.gitignore` handling (overrides `--git`, `--git-repos`, `--git-repos-no-status`, `--git-ignore`)
- **--time-style**: timestamp format style (see [Parameter values](#parameter-values) and [`lez(1)`](../man/lez.1.md))
- **--total-size**: show recursive directory size
- **-o**, **--octal-permissions**: list each file's permissions in octal format
- **--no-permissions**: suppress the permissions field
- **--no-filesize**: suppress the file size field
- **--no-user**: suppress the user field
- **--no-time**: suppress the time field
- **--no-language**: suppress the language field when `--loc` is enabled

## Meta options

Available in every view:

- **--stdin**: read file names from stdin
- **--stdin0**: read NUL-separated file names from stdin (e.g. `find -print0 | lez --stdin0` or `fd -0 | lez --stdin0`)
- **--config**: load default options from a specified configuration file (`.toml`, `.yaml`, or `.yml`)
- **--no-config**: do not load any global or per-directory configuration files, nor a theme file other than one named by `--theme`
- **--completions=SHELL**: print the bundled completion script for `bash`, `zsh`, `fish`, `nushell` (`nu`), or `powershell` (`pwsh`) and exit (e.g. `source <(lez --completions=bash)`)

## Parameter values

- **`--colo[u]r`**: `always`, `automatic` (`auto`), or `never`.
- **`--sort`**: `accessed`, `changed`, `created`, `extension`, `Extension`, `inode`, `lexicographic`, `Lexicographic`, `modified`, `name`, `Name`, `path`, `Path`, `size`, `block`, `type`, or `none`. Capitalised variants sort uppercase before lowercase. `modified` aliases: `date`, `time`, `mod`, `old`, `oldest` (reverse aliases: `age`, `new`, `newest`). `block` aliases: `blocks`, `blocksize`. `path` aliases: `relative-path`, `relpath`, `relative_path`. `lexicographic` (`lex`, `lg`) compares code point by code point—no natural digit ordering or locale collation—so `Lexicographic` matches `ls` under the `C` locale.
- **`--time`**: `modified`, `changed`, `accessed`, or `created`.
- **`--time-style`**: `default`, `iso`, `long-iso`, `full-iso`, `relative`, `relative-recent` (relative times for the last 7 days, default style before that; `relative-recent:DAYS` sets the window), or a custom `+<FORMAT>` using `strftime` specifiers.

## Time fields and paths

`lez -lt` lists the most recently modified entries first. With `-l` or `--long`, you can also pass a field after `-t`. For example, `lez -lt acc` and `lez -l -t acc` show access times unless an entry named `acc` exists.

- To select a field regardless of file names, use `lez -lt=acc` or `lez -l --time acc`.
- To list a path regardless of whether it exists, use `lez -lt -- acc` or `lez -lt ./acc`.

An existing path wins for short aliases such as `acc` and for any field after grouped flags such as `-lt`. A full field name after a separate `-t` selects the field when another path is present. Both `lez -l -t accessed foo` and `lez -l foo -t accessed` show the access time of `foo`, even if `accessed` exists.
