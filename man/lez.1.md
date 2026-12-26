% lez(1) $version

<!-- This is the lez(1) man page, written in Markdown. -->
<!-- To generate the roff version, run `just man`, -->
<!-- and the man page will appear in the ‘target’ directory. -->


NAME
====

lez — a modern, fast, and feature-rich replacement for ls written in Rust


SYNOPSIS
========

`lez [options] [files...]`

**lez** is a fast, modern replacement for `ls` written in Rust.
It uses colours for information by default, helping you distinguish between many types of files, such as whether you are the owner, or in the owning group.

It also has extra features not present in the original `ls`, such as viewing the Git status for a directory, or recursing into directories with a tree view, Lines of Code statistics (`--code`), and disk block allocation sorting (`--sort=blocks`).


EXAMPLES
========

`lez`
: Lists the contents of the current directory in a grid.

`lez --oneline --reverse --sort=size`
: Displays a list of files with the largest at the top.

`lez --long --header --inode --git`
: Displays a table of files with a header, showing each file’s metadata, inode, and Git status.

`lez --long --tree --level=3`
: Displays a tree of files, three levels deep, as well as each file’s metadata.

`lez --code`
: Displays a summary of lines of code by language across the tree.


META OPTIONS
===============

`--help`, `-?`
: Show list of command-line options with syntax-highlighted ANSI colors.

`--version`
: Show version of lez.

`-v`
: Sort numerically within names, the way `ls -v` does. This is already the
  default ordering, since sorting by name runs the collator with numeric
  awareness on; the flag exists so the reflex works. Up to and including
  v0.26.1, `-v` was an alias for `--version`.

`--config=PATH`
: Load default options from the specified configuration file (`.toml`, `.yaml`, or `.yml`).

`--no-config`
: Do not load any global or per-directory configuration files, nor a theme file other than one named by `--theme`.

`--completions=SHELL`
: Print the completion script for `SHELL` and exit: `bash`, `zsh`, `fish`, `nushell` (or `nu`) or `powershell` (or `pwsh`). It is the script the release ships under `completions/`, built into the binary for installs that bring the binary alone. Like `--version`, it reads no configuration file and lists nothing.

`--stdin`
: When you wish to pipe directories to lez/read from stdin. Separate one per line or define custom separation char in `LEZ_STDIN_SEPARATOR` / `EZA_STDIN_SEPARATOR` env variable.

`--stdin0`
: Like `--stdin`, but paths are separated by NUL (`\0`) characters, as produced by `find -print0` or `fd -0`. Always uses NUL, ignoring `LEZ_STDIN_SEPARATOR` / `EZA_STDIN_SEPARATOR`. Overrides `--stdin` and vice versa; the last one given wins.


DISPLAY OPTIONS
===============

`-1`, `--oneline`
: Display one entry per line.

Symbolic link targets are not displayed in this mode, so output stays clean when piped into other commands such as `xargs`; use a details view (`-l`) to see them.

`--oneline` and `--long` take each other's place: of the two, the one given last decides the view, so `-l -1` lists one name per line and `-1 -l` gives the long view. Beside `--grid` it wins wherever it is given, and beside `--tree` it changes nothing.

`--absolute[=WHEN]`
: Display entries with their absolute path.

Valid settings are '`on`', '`follow`', and '`off`'.
When used without a value, defaults to '`on`'. Note: when providing an explicit value, an equals sign is required (`--absolute=WHEN`).

'`on`': Show absolute paths for all entries.
'`follow`': Show absolute paths and resolve symbolic links to their targets. Where a link's target is shown after `->` (the long view), or `--dereference` is in effect, the link keeps its own name and only the directories leading to it are resolved.
'`off`': Show relative paths (default behavior).

`-F`, `--classify[=WHEN]`
: Display file kind indicators next to file names.

Valid settings are ‘`always`’, ‘`automatic`’ (or ‘`auto`’ for short), and ‘`never`’.
When used without a value, defaults to ‘`automatic`’. An explicit value requires an equals sign (`-F=always` or `--classify=always`). In `lez -F always`, `always` is a path.

`automatic` or `auto` will display file kind indicators only when the standard output is connected to a real terminal; when it is redirected to a file or piped into another program, they are not used. Setting this option to ‘`always`’ causes `lez` to always display file kind indicators, while ‘`never`’ disables the use of file kind indicators. Can also be configured via `[display] classify` in the configuration file.

`-G`, `--grid`
: Display entries as a grid (default).

`-l`, `--long`
: Display extended file metadata as a table.

Given with `--oneline`, the later of the two decides the view. With `--grid` it makes a grid of long entries, and with `--tree` a tree of them.

`-R`, `--recurse`
: Recurse into directories. On macOS, online-only cloud directories (`SF_DATALESS`) encountered below the listed root are skipped without descending or reporting `os error 11`.

`-T`, `--tree`
: Recurse into directories as a tree. On macOS, online-only cloud directories (`SF_DATALESS`) encountered below the listed root are shown as leaves without descending or reporting `os error 11`.

`--code[=MODE]`
: Print a lines-of-code summary by language instead of listing files, in the spirit of tools like `tokei` and `cloc`.

: The given paths (or the current directory) are walked recursively, honouring a git repository’s `.gitignore` when one is present, and each recognised language (including Odin, Rust, C/C++, Python, Go, and 100+ others) is reported with its file, line, code, comment, and blank counts, plus a bar visualising its share of the code. Valid modes are ‘`lines`’, ‘`percent`’, and ‘`both`’ (the default).

: It takes the place of every layout: `--long`, `--tree`, `--grid`, `--oneline` and `--json` given beside it change nothing, and strict mode refuses them. There is no JSON summary.

`--json`
: Output file listing and metadata as structured JSON for easy parsing and scripting. With `--long`, each file's columns become its fields. See **JSON OUTPUT** below for the format.

`--explain`
: List each entry with the rule that chose the color of its name and the one that chose its icon: a glob, named with the variable it was given in, an entry of the theme file, a built-in file type, or a file kind such as `di` or `ex`, each with the codes it gives. The colors are worked out as a terminal would get them, even when the output is not one; `--color=never` and `NO_COLOR` still turn them off. It takes the place of every layout, and strict mode refuses one beside it. See **lez_colors**(5) for the rules and their order.

`--follow-symlinks`
: Drill down into symbolic links that point to directories.

`--zero`
: End each output entry with a NUL byte (`\0`) instead of a newline, emitting raw unquoted file names with no terminal colors (useful with `xargs -0`). In strict mode, combining `--zero` with another layout flag is an error.

`--one-file-system`
: Do not cross filesystem boundaries when recursing (`-R`, `-T`, `--json -R`) or computing recursive directory sizes (`--total-size`). Each directory argument passed on the command line anchors its own starting filesystem.

`-X`, `--dereference`
: Dereference symbolic links when displaying information and sorting (e.g. resolving target file size with `--sort=size`).

`-x`, `--across`
: Sort the grid across, rather than downwards.

`--color=WHEN`, `--colour=WHEN`
: When to use terminal colors.

Valid settings are ‘`always`’, ‘`automatic`’ (‘`auto`’ for short), and ‘`never`’. Note: when providing an explicit value, an equals sign is required (`--color=WHEN`).

`--color-scale[=FIELDS]`, `--colour-scale[=FIELDS]`
: Highlight levels of the selected fields distinctly using a color scale.

Valid fields are a comma-separated list of ‘`age`’ and ‘`size`’, or ‘`all`’ (for example, `--color-scale=age,size`).
When used without a value, defaults to ‘`all`’. Note: when providing an explicit value, an equals sign is required (`--color-scale=FIELDS`).

The shades are 24-bit colors where the terminal says it takes them: `COLORTERM` set to `truecolor` or `24bit`, a `TERM` ending in `-direct` or `-truecolor`, or a Windows console. Anywhere else they are the nearest colors of the 256-color palette, since a terminal that does not take a 24-bit color may show another one altogether. See `COLORTERM` below.

`--color-scale-mode=MODE`, `--colour-scale-mode=MODE`
: Mode of color scale.

Valid options are `fixed` to use a fixed color (disabling color scale), or `gradient` to use an automatic darker (old/small file) to lighter (recent/big file) gradient of colors.
When used without a value, defaults to `gradient`.

The size gradient runs over orders of magnitude rather than bytes, so a single large file does not flatten every ordinary one to the same shade. The age gradient runs over elapsed time directly.

`--theme=NAME`
: Use the theme `NAME` instead of `theme.yml`: the file `themes/NAME.yml` or `themes/NAME.yaml` in the configuration directory (see `LEZ_CONFIG_DIR`), or `themes/NAME` when `NAME` already ends in `.yml` or `.yaml`. A name holding a directory, such as `./night.yml` or `~/themes/night.yml`, is the path to the theme file. A theme that is not there is an error. It overrides `LEZ_THEME` and the configuration file, and is honoured under `--no-config`. See **lez_colors-explanation**(5).

`--icons[=WHEN]`
: Display icons next to file names.

Valid settings are ‘`always`’, ‘`automatic`’ (‘`auto`’ for short), and ‘`never`’.
When used without a value, defaults to ‘`automatic`’. Note: when providing an explicit value, an equals sign is required (`--icons=WHEN`).
The icons are Nerd Font glyphs, so the terminal has to use a Nerd Font (`https://www.nerdfonts.com`); with any other font they show as boxes or question marks.

`automatic` or `auto` will display icons only when the standard output is connected to a real terminal; when it is redirected to a file or piped into another program, they are not used. Setting this option to ‘`always`’ causes `lez` to always display icons, while ‘`never`’ disables the use of icons.

On macOS, online-only cloud files and directories (`SF_DATALESS`) show cloud icons instead of regular file/folder icons. Customize them in `theme.yml` under `extensions` with `.default_file_cloud` and `.default_directory_cloud`; see **lez_colors-explanation**(5).

`--probe-empty-dirs[=WHEN]`
: Control when `lez` probes directories (`stat` and, when link count does not settle it, a one-entry `read_dir`) to distinguish empty directories from populated ones for icons and theme `.default_directory_empty` overrides.

Valid settings are ‘`always`’, ‘`automatic`’ (‘`auto`’ for short, the default), and ‘`never`’. When given without a value, defaults to ‘`always`’. Note: when providing an explicit value, an equals sign is required (`--probe-empty-dirs=WHEN`).

In ‘`auto`’ mode, local filesystems are probed while remote, FUSE (such as Unraid `shfs`, `sshfs`, `s3fs`, and `bindfs`), and automount filesystems are skipped unless listed under `[icons] probe_empty_dirs_paths` in your configuration file. ‘`always`’ probes even on remote, FUSE, and automount filesystems, and ‘`never`’ skips probing everywhere. In ‘`never`’ mode (or with `LEZ_NO_EMPTY_DIR_ICON`), per-directory `stat` calls are skipped as well, so macOS online-only cloud directories (`SF_DATALESS`) only show cloud icons when metadata is already loaded (such as in `--long`). Overrides `LEZ_PROBE_EMPTY_DIRS`, `LEZ_NO_EMPTY_DIR_ICON`, and `[icons] probe_empty_dirs`.

`--quotes=WHEN`
: When to quote file names. The default, `auto`, quotes names holding anything a shell gives a meaning to, the same characters `ls` quotes for: a space, `` ! " $ & ' ( ) * ; < = > ? [ \ ^ ` | ``, a control character, a byte that is not UTF-8, or a leading `#` or `~` (on Windows, where `\` separates paths, `\` and `[` are left bare, as are `?` and `*`, which a name there cannot hold and which appear only in a `\\?\` path prefix); `always` quotes every name; `never` quotes nothing (like `ls -N`).

A quoted name is written so a shell reads back the name on disk. Single quotes are used by default, double quotes for a name holding an apostrophe and nothing double quotes would still expand (`` " $ ` \ ! ``), and otherwise the single quotes are broken out of for each apostrophe, as `ls` does: `julia's "file".txt` prints as `'julia'\''s "file".txt'`. A name holding a control character, such as a newline, is written in ANSI-C quotes, which bash, zsh and ksh read: the character as `\n`, `\t`, `\r`, `\a`, `\b`, `\v` or `\f`, or else as the octal escapes of its bytes, with `\'` and `\\` for an apostrophe and a backslash, so `new<newline>line` prints as `$'new\nline'`. A name that is not UTF-8, which Linux allows, is written in the same quotes, with each byte that is part of no character as its octal escape: the bytes `C2 DF` print as `$'\302\337'`, and the shell reads them back as those bytes. With `never`, and on Windows, whose shells have no such quotes, a control character is shown as an escape such as `\n` or `\u{85}` that is not read back, and such a byte as `\xc2`.

`-N`, `--literal`
: Print file names without quoting, as `ls -N` does: the same as `--quotes=never`. Of `--quotes`, `--no-quotes` and `--literal`, the last one given wins.

`--spacing=SPACES`
: Number of spaces to print between columns. The default is `2` in the grid views and `1` in the long view; a value above `1000` is taken as `1000`.

`--short-nix`
: Abbreviate Nix store hashes in file names and paths.

: A path component beginning with a Nix store hash — exactly 32 characters of Nix’s base32 alphabet followed by a dash, like `vlkia5wk0svsikwv50554mh06iayg2m2-source.drv` — is displayed with the hash shortened to its first 8 characters and an ellipsis, painted dim so the name stands out: `vlkia5wk…-source.drv`. This applies to listed names, symbolic link targets, and absolute paths.

`--no-symlink-targets`
: Do not show symlink targets (the `-> ...`) in the long and tree views, the two that show them, nor their `Target` in long JSON.

`--summary`
: Display total summary statistics of entries (directories count, files count, symlinks count, and total count).

`--print-total`
: Print the total number of files and directories listed at the bottom of the output, in any view.

`--hyperlink[=WHEN]`
: Display entries as hyperlinks.

Valid settings are ‘`always`’, ‘`automatic`’ (‘`auto`’ for short), and ‘`never`’.
When used without a value, defaults to ‘`automatic`’. Note: when providing an explicit value, an equals sign is required (`--hyperlink=WHEN`).

`--mime-types`
: Determine file MIME types to better inform styling decisions and icon selection (Unix only). Can also be enabled via the `LEZ_MIME_TYPES` or `EZA_MIME_TYPES` environment variable.

`-w`, `--width=COLS`
: Set screen width in columns (clamped to the safe range `1..65535` to prevent integer overflow and division-by-zero).


FILTERING AND SORTING OPTIONS
=============================

`-a`, `--all`
: Show hidden and “dot” files.
Use this twice to also show the ‘`.`’ and ‘`..`’ directories.

`-A`, `--almost-all`
: Equivalent to --all; included for compatibility with `ls -A`.

`--show-dotfiles`
: Show dot-prefixed files without showing other hidden files.

`--no-system`
: Do not show system files (Windows only).
Aliases: `--hide-system`, `--no-system-files`.

`--no-hidden-attrib`
: Do not show entries with the Windows hidden attribute (Windows only).
Aliases: `--hide-hidden-attrib`, `--no-hidden-attributes`.

`--no-hidden-links`
: Do not show Windows hidden profile links / junctions (Windows only).
Alias: `--no-junctions`.

`-d`, `--treat-dirs-as-files`
: This flag, inherited from `ls`, changes how `lez` handles directory arguments.

: Instead of recursing into directories and listing their contents (the default behavior), it treats directories as regular files and lists information about the directory entry itself.

: This is useful when you want to see metadata about the directory (e.g., permissions, size, modification time) rather than its contents.

: For simply listing only directories and not files, consider using the `--only-dirs` (`-D`) option as an alternative.

`-L`, `--level=DEPTH`
: Limit the depth of recursion.

`-r`, `--reverse`
: Reverse the sort order.

`-s`, `--sort=SORT_FIELD`
: Which field to sort by.

Valid sort fields are ‘`name`’, ‘`Name`’, ‘`lexicographic`’, ‘`Lexicographic`’, ‘`extension`’, ‘`Extension`’, ‘`path`’, ‘`Path`’, ‘`size`’, ‘`block`’ [Unix only], ‘`modified`’, ‘`changed`’, ‘`accessed`’, ‘`created`’, ‘`inode`’, ‘`type`’, and ‘`none`’.

The ‘`size`’ sort field has the aliases ‘`filesize`’, ‘`loc`’, ‘`code`’, ‘`lines`’, ‘`percent`’, and ‘`percentage`’. When used with ‘`--code`’, it controls ascending or descending sort order for lines of code and percentages.

The ‘`block`’ sort field has the aliases ‘`blocks`’ and ‘`blocksize`’.

The ‘`lexicographic`’ and ‘`Lexicographic`’ sort fields have the aliases ‘`lex`’ (‘`Lex`’) and ‘`lg`’ (‘`Lg`’). They compare names one code point at a time, without the natural ordering of digit runs that every other name field applies and without locale collation, so ‘`--sort=Lexicographic`’ gives the same order as ‘`ls`’ under the C locale. Use them for names that only look numeric, such as hexadecimal identifiers, where treating digit runs as numbers scatters related files.

The ‘`path`’ and ‘`Path`’ sort fields have the aliases ‘`relative-path`’ (‘`Relative-path`’, ‘`Relative-Path`’), ‘`relpath`’ (‘`Relpath`’), and ‘`relative_path`’ (‘`Relative_path`’).

The `modified` sort field has the aliases ‘`date`’, ‘`time`’, ‘`mod`’, ‘`old`’, and ‘`oldest`’, and its reverse order has the aliases ‘`age`’, ‘`new`’, and ‘`newest`’.

Sort fields starting with a capital letter will sort uppercase before lowercase: ‘A’ then ‘B’ then ‘a’ then ‘b’. Fields starting with a lowercase letter will mix them: ‘A’ then ‘a’ then ‘B’ then ‘b’.

`-t`
: Sort by modification time, newest first (`--sort=age`). With a field argument, select the timestamp to display as described under `--time`.

`-I`, `--ignore-glob=GLOBS`
: Glob patterns, pipe-separated, of files to ignore.

`--ignore-glob-ci=GLOBS`
: Glob patterns, pipe-separated, of files to ignore, matched case-insensitively.

`--include-glob=GLOBS`
: Glob patterns, pipe-separated, of files to list: a file that matches none of them is left out. Patterns are written as for `--ignore-glob`, which still applies, and the option may be given more than once. Directories are always listed, so that `--recurse` and `--tree` reach the files inside them; add `--only-files` to list the matching files alone. A link to a directory is listed as one under `--dereference` or `--follow-symlinks`, or when it is named on the command line.

`--git-ignore` [if lez was built with git support]
: Do not list files that are ignored by Git.

`--no-git-ignore`
: Do not ignore files mentioned in `.gitignore` (overrides `--git-ignore` and `[filter] git_ignore = true` in the config file while keeping `--git` status output).

`--cachedir-ignore`
: Do not list directories that contain a `CACHEDIR.TAG` file carrying the correct signature (see <https://bford.info/cachedir/>).

`--ignore-submodule-contents` [if built with git support]
: Do not list the contents of Git submodules.

`-W`, `--warn-hidden`
: After the listing, print a tally of hidden and Git-ignored entries. Give the option twice (`-WW`) to always print the tally, even when nothing was filtered.

`--since=DURATION`
: Filter and display only files created or modified within the specified duration window (e.g. `10m`, `1h`, `2d`, `1w`).

`--group-directories-first`
: List directories before other files.

`--group-directories-last`
: List directories after other files.

`--group-dotfiles-first`
: List names starting with a dot before the rest, within each group that `--group-directories-first` or `--group-directories-last` makes, or across the whole listing without them. `--sort` orders each part, and `--reverse` reverses each part while the groups keep their places, so `--group-directories-first --group-dotfiles-first --sort=extension` lists directories, then dotfiles, then the other files by extension.

`-D`, `--only-dirs`
: List only directories, not files.

`-f`, `--only-files`
: List only files, not directories.

`--show-symlinks`
: Explicitly show symbolic links (when used with `--only-files` | `--only-dirs`).

`--no-symlinks`
: Do not show symbolic links.

`--show-dotfiles`
: Explicitly show dotfiles even if hidden.


LONG VIEW OPTIONS
=================

These options are available when running with `--long` (`-l`):

`-b`, `--binary`
: List file sizes with binary prefixes. Overrides preceding `-B`/`--bytes` flags.

`-B`, `--bytes`
: List file sizes in bytes, without any prefixes. Overrides preceding `-b`/`--binary` flags.

`--size-digits=(NUM)`, `--digits=(NUM)`
: Number of digits to display for file sizes, the decimal point counting as one (1..=8, default: 3, as in `2.3M`). Can also be set via the `LEZ_SIZE_DIGITS` environment variable.

`--percent-digits=(NUM)`, `--precision-percent=(NUM)`
: Number of decimal digits to display for percentages (0..=8, default: 1). Can also be set via the `LEZ_PERCENT_DIGITS` environment variable or `[loc] percent_digits` in configuration.

`--changed`
: Use the changed timestamp field.

`-g`, `--group`
: List each file’s group.

`--smart-group`
: Only show group if it has a different name from owner. Modifies `--group` (`-g`) and does not enable the group column on its own.

`-h`, `--header`
: Add a header row to each column.

`-H`, `--links`
: List each file’s number of hard links.

`-i`, `--inode`
: List each file’s inode number.

`--loc[=MODE]`
: Add a language column and a lines-of-code column to the long view.

: Only regular files in a recognised programming language (including Janet, Odin, Rust, C/C++, Python, Go, and 100+ others) are counted; counting is comment-aware, so the code column excludes comment and blank lines.

: Valid modes are ‘`lines`’ (the count of code lines), ‘`percent`’ (each file’s share of the code in the whole tree), and ‘`both`’ (the default). In `percent` and `both` modes the denominator is the total code across the recursed tree, or the git repository if one is present.

`-m`, `--modified`
: Use the modified timestamp field.

`-M`, `--mounts`
: Show mount details (Linux and macOS only).

`-n`, `--numeric`
: List numeric user and group IDs.

`--owner-width=COLS`
: Cut user and group names wider than `COLS` display columns, ending them in an ellipsis in the last column, so `firstname.lastname` becomes `firstna…` under `--owner-width=8`. A number, from `--numeric` or for an ID with no name, is never cut, nor is `--json` output, and `--smart-group` compares the names before they are cut. `COLS` is at least `1`.

`-O`, `--flags`
: List file flags on Linux, macOS, and BSD systems, and file attributes on Windows systems. On Linux systems, lists inode flags/attributes (`FS_IOC_GETFLAGS`, equivalent to `lsattr`). On BSD systems see chflags(1) for a list of file flags and their meanings. By default, attributes are displayed in a long form. To display attributes as single-character abbreviations, set the environment variable `LEZ_FLAGS_FORMAT=short` (or `LEZ_WINDOWS_ATTRIBUTES=short`).

`-S`, `--blocksize`
: List the allocated size of each file, in bytes.

`--blocks`
: List the allocated size of each file, in blocks.

`-t`, `--time=WORD`
: Which timestamp field to list.

: Valid timestamp fields are ‘`modified`’ (aliases: ‘`mod`’, ‘`m`’), ‘`changed`’ (alias: ‘`ch`’), ‘`accessed`’ (alias: ‘`acc`’), and ‘`created`’ (alias: ‘`cr`’).

With `-l` or `--long`, both `lez -lt acc` and `lez -l -t acc` show access times unless a path named `acc` exists. Use `lez -lt=acc` or `lez -l --time acc` to force the field, or `lez -lt -- acc` to force the path.

An existing path takes precedence for short aliases and for any field after grouped flags such as `-lt`. A full field name after a separate `-t` selects the field when another path is present, as in `lez -l -t accessed foo` or `lez -l foo -t accessed`.

`--time-style=STYLE`
: How to format timestamps.

: Valid timestamp styles are ‘`default`’, ‘`iso`’, ‘`long-iso`’, ‘`full-iso`’, ‘`relative`’, ‘`relative-recent`’, or a custom style ‘`+<FORMAT>`’ (e.g., ‘`+%Y-%m-%d %H:%M`’ => ‘`2023-09-30 13:00`’).

‘`relative-recent`’ writes a time from the last 7 days as ‘`relative`’ does (‘`3 hours`’) and an older one in the default style. ‘`relative-recent:DAYS`’ sets the window, as in ‘`relative-recent:30`’.

`<FORMAT>` is a strftime format. These are its specifiers, with what each writes for 00:34:59.02649 on Sunday 8 July 2001, nine and a half hours ahead of UTC:

- Date: `%Y` year (`2001`), `%C` century (`20`), `%y` year in two digits (`01`), `%q` quarter (`3`), `%m` month (`07`), `%b` or `%h` month name (`Jul`), `%B` full month name (`July`), `%d` day (`08`), `%e` space-padded day (` 8`), `%a` weekday (`Sun`), `%A` full weekday (`Sunday`), `%w` weekday counted from Sunday as 0 (`0`), `%u` weekday counted from Monday as 1 (`7`), `%U` and `%W` week of the year counted from its first Sunday or first Monday (`27`), `%G`, `%g` and `%V` ISO 8601 week-based year, its last two digits and its week (`2001`, `01`, `27`), `%j` day of the year (`189`).
- Time: `%H` hour (`00`), `%k` space-padded hour (` 0`), `%I` and `%l` hour on the 12-hour clock, zero- and space-padded (`12`), `%p` and `%P` (`AM`, `am`), `%M` minute (`34`), `%S` second (`59`), `%f` nanoseconds (`026490000`), `%.f` fraction of a second in 3, 6 or 9 digits, as many as it needs (`.026490`), `%.3f`, `%.6f` and `%.9f` the fraction in that many digits (`.026`), `%3f`, `%6f` and `%9f` the same without the point (`026`).
- Zone: `%Z` abbreviation (`ACST`), `%z` offset (`+0930`), `%:z` (`+09:30`), `%::z` (`+09:30:00`), `%:::z` (`+09`).
- Combinations: `%D` and `%x` (`07/08/01`), `%F` (`2001-07-08`), `%v` (` 8-Jul-2001`), `%R` (`00:34`), `%T` and `%X` (`00:34:59`), `%r` (`12:34:59 AM`), `%c` (`Sun Jul  8 00:34:59 2001`), `%+` RFC 3339 (`2001-07-08T00:34:59.026490+09:30`), `%s` seconds since 1970 began in UTC (`994518299`).
- `%t` a tab, `%n` a newline, `%%` a percent sign.

Between the `%` and the letter of a number, `-` drops its padding, `_` pads it with spaces and `0` with zeroes: `%-d` writes `8` and `%_m` writes ` 7`.

The names and templates for `%a`, `%A`, `%b`/`%h`, `%B`, `%p`, `%P`, `%c`, `%x`, `%X`, `%r`, and `%v` follow the time locale (`LC_ALL`, `LC_TIME`, or `LANG` on Unix; the user's regional format on Windows when unset). `%D` and `%T` remain fixed. Under `C` or `POSIX`, an unknown or non-UTF-8 locale, or an OS template with unsupported modifiers, English names or POSIX templates are used instead.

Alternatively, `<FORMAT>` can be a two line string, the first line will be used for non-recent files and the second for recent files. E.g., if `<FORMAT>` is "`%Y-%m-%d %H<newline>--%m-%d %H:%M`", non-recent files => "`2022-12-30 13`", recent files => "`--09-30 13:34`".

`--total-size`
: Show recursive directory size (unix only). The sizes are worked out only where they are used: in the long view's size and block columns, and when sorting by size or block size, which then orders directories by their contents in any view.

`-u`, `--accessed`
: Use the accessed timestamp field.

`-U`, `--created`
: Use the created timestamp field.

`--utc`
: Show the time in the UTC timezone.

`--no-permissions`
: Suppress the permissions field.

`-o`, `--octal-permissions`
: List each file's permissions in octal format.

`--no-filesize`
: Suppress the file size field.

`--no-user`
: Suppress the user field.

`--no-time`
: Suppress the time field.

`--no-language`
: Suppress the programming language field when `--loc` is enabled.

`-@`, `--extended`
: List each file’s extended attributes, ACL entries, and sizes. Files with extended attributes are marked with `@`, and files with ACLs are marked with `+`.

`--no-extended`
: Don’t show the `@` or `+` markers indicating extended attributes or ACLs.

`-e`, `--tags`
: List each file’s color tags, read from the extended attributes that macOS Finder writes. Tagged names are painted with the tag’s color.

`--inspect-archives` [if built with inspect-archives support]
: In the long view, list the entries of supported archives (uncompressed `.tar`, and `.zip`, whose central directory is read without decompressing anything) below the archive itself. Directories inside an archive are left out, and at most 500 entries are listed. Detection is extension-based; corrupt archives are listed like regular files. Each entry's own file name is colored by type as a normal listing would color it, while the archive path and the entry size stay in the punctuation style; names the theme has no rule for stay punctuation too.

`-Z`, `--context`
: List each file's security context: its SELinux label, or `?` where it has none, as on every system but Linux.

`--git` [if lez was built with git support]
: List each file’s Git status, if tracked.
This adds a two-character column indicating the staged and unstaged statuses respectively. The status character can be ‘`-`’ for not modified, ‘`M`’ for a modified file, ‘`N`’ for a new file, ‘`D`’ for deleted, ‘`R`’ for renamed, ‘`T`’ for type-change, ‘`I`’ for ignored, and ‘`U`’ for conflicted. Directories will be shown to have the status of their contents, which is how ‘deleted’ is possible if a directory contains a file that has a certain status, it will be shown to have that status.

`--git-glyphs` [if lez was built with git support]
: Display Git status with Nerd Font glyphs / icons instead of standard ASCII characters.

`--git-repos` [if lez was built with git support]
: List each directory’s Git status, if tracked.
Symbols shown are `|` for clean and `+` for dirty; a directory that is not a repository shows `-`.

`--git-repos-no-status` [if lez was built with git support]
: List if a directory is a Git repository, but not its status.
All Git repository directories will be shown as (themed) `-` without status indicated.

`--no-git`
: Don't show Git status or filter by `.gitignore` (always overrides `--git`, `--git-repos`, `--git-repos-no-status`, and `--git-ignore`).


ENVIRONMENT VARIABLES
=====================

If an environment variable prefixed with `LEZ_` is not set, for backward compatibility, it will default to its counterpart starting with `EZA_` or `EXA_`.

lez responds to the following environment variables:

## `COLUMNS`

Overrides the width of the terminal, in characters, however, `-w` takes precedence.

For example, ‘`COLUMNS=80 lez`’ will show a grid view with a maximum width of 80 characters.

This option won’t do anything when lez’s output doesn’t wrap, such as when using the `--long` view.

## `TIME_STYLE`

The time style for the long view when `--time-style` is not given, read as GNU `ls` reads it, which shares it: any value `--time-style` accepts, `locale` for the default format, or `posix-STYLE`, which is STYLE unless times are formatted for the POSIX locale (`LC_ALL`, else `LC_TIME`, else `LANG`, is `C` or `POSIX`, or none is set), where it is the default format. Any other value is an error. The `time_style` key of the config file comes after it.

## `LC_ALL`, `LC_NUMERIC`, `LANG`

The locale sizes and counts are written in on Unix, the first of them set: its separator between groups of digits, and the one before a fraction. `C` and `POSIX`, or none set, group no digits, so 15003 bytes read `15003` and 1500 read `1.5k`; under `de_DE.UTF-8` they read `15.003` and `1,5k`. A locale the system does not have falls back to English grouping. On Windows the user's regional format is used instead.

## `LC_ALL`, `LC_TIME`, `LANG`

The locale timestamp names and templates are written in for the default style and custom `--time-style=+FORMAT` (and `TIME_STYLE=+FORMAT`) formats, the first non-empty one set. `C` and `POSIX`, an unknown or non-UTF-8 locale, or a composite OS template using unsupported modifiers fall back to English names or POSIX templates. On Windows, the user's regional format is used when none of those variables is set.

## `LEZ_STRICT`, `EZA_STRICT`

Enables _strict mode_, which will make lez error when two command-line options are incompatible.

Usually, options can override each other going right-to-left on the command line, so that lez can be given aliases: creating an alias ‘`lez=lez --sort=ext`’ then running ‘`lez --sort=size`’ with that alias will run ‘`lez --sort=ext --sort=size`’, and the sorting specified by the user will override the sorting specified by the alias.

In strict mode, the two options will not co-operate, and lez will error.

This option is intended for use with automated scripts and other situations where you want to be certain you’re typing in the right command.

## `LEZ_GRID_ROWS`, `EZA_GRID_ROWS`

Limits the grid-details view (‘`lez --grid --long`’) so it’s only activated when at least the given number of rows of output would be generated.

With widescreen displays, it’s possible for the grid to look very wide and sparse, on just one or two lines with none of the columns lining up.
By specifying a minimum number of rows, you can only use the view if it’s going to be worth using.

## `LEZ_ICON_SPACING`, `EZA_ICON_SPACING`

Specifies the number of spaces to print between an icon (see the ‘`--icons`’ option) and its file name.

Different terminals display icons differently, as they usually take up more than one character width on screen, so there’s no “standard” number of spaces that lez can use to separate an icon from text. One space may place the icon too close to the text, and two spaces may place it too far away. So the choice is left up to the user to configure depending on their terminal emulator.

## `LEZ_PROBE_EMPTY_DIRS`

Set to `always`, `auto` (`automatic`), or `never` to control when `lez` probes directories for emptiness (for empty-directory icons and theme `.default_directory_empty` overrides). Overrides `LEZ_NO_EMPTY_DIR_ICON` when set to a recognized value, and is overridden by `--probe-empty-dirs`.

## `LEZ_NO_EMPTY_DIR_ICON`, `EZA_NO_EMPTY_DIR_ICON`

Set to any value to give every directory the same icon, instead of a different one when it is empty.

Telling the two apart means asking the filesystem about each directory listed: its link count, and — when that does not settle the question — a read of its contents. On a local disk this is not worth thinking about. On a FUSE mount or a network share every one of those is a round trip, and a directory of a few thousand subdirectories can take long enough that lez looks like it has hung. This is the way to stop paying for a distinction you may not want.

## `LEZ_SIZE_DIGITS`, `EZA_SIZE_DIGITS`

Specifies the default number of digits (from 1 to 8) to display for formatted file sizes, the decimal point counting as one (default: `3`).

For example, setting `LEZ_SIZE_DIGITS=4` causes sizes like `2.3Gi` to be formatted with higher precision as `2.34Gi`.

## `LEZ_PERCENT_DIGITS`, `EZA_PERCENT_DIGITS`

Specifies the default number of decimal digits (from 0 to 8) to display for code percentages in `--code` and `--loc=percent` (default: `1`).

For example, setting `LEZ_PERCENT_DIGITS=0` yields integer percentages (`68%`), while `LEZ_PERCENT_DIGITS=3` gives high precision (`68.317%`).

## `NO_COLOR`

Disables colours in the output when set to anything but an empty string. `--color=always` overrides it.

See `https://no-color.org/` for details.

## `LS_COLORS`, `LEZ_COLORS`, `EZA_COLORS`

Specifies the colour scheme used to highlight files based on their name and kind, as well as highlighting metadata and parts of the UI.

When lez reads a theme file, `LS_COLORS` is left unread, and `LEZ_COLORS` or `EZA_COLORS` is laid over the theme.

For more information on the format of these environment variables, see the **lez_colors**(5) manual page.

## `LEZ_OVERRIDE_GIT`, `EZA_OVERRIDE_GIT`

Acts as `--no-git` whenever it is set: Git status and `.gitignore` filtering stay off, whatever `--git`, `--git-repos` or `--git-ignore` say.

## `LEZ_MIN_LUMINANCE`, `EZA_MIN_LUMINANCE`

Specifies the minimum luminance to use when color-scale is active. Its value can be between -100 to 100; anything else is an error.

## `LEZ_MAX_LUMINANCE`, `EZA_MAX_LUMINANCE`

Specifies the maximum luminance to use when color-scale is active. Its value can be between -100 to 100; anything else is an error.

## `COLORTERM`, `TERM`

Read for one thing: whether `--color-scale` may write 24-bit colors. It does when `COLORTERM` is `truecolor` or `24bit`, or when `TERM` ends in `-direct` or `-truecolor`, and keeps to the 256-color palette otherwise.

A terminal that takes 24-bit color sets `COLORTERM` itself, but the variable is not carried into a session over `ssh` or through `sudo`. Set it there to have the finer scale back.

## `LEZ_ICONS_AUTO`, `EZA_ICONS_AUTO`

If set, automates the same behavior as using `--icons` or `--icons=auto`. Useful for if you always want to have icons enabled.

Any explicit use of the `--icons=WHEN` flag overrides this behavior.

## `LEZ_STDIN_SEPARATOR`, `EZA_STDIN_SEPARATOR`

Specifies the separator to use when file names are piped from stdin with `--stdin`. Ignored by `--stdin0`. Defaults to newline. Supports escape sequences such as `\0` or `\x00` for null delimiter, `\n`, `\t`, `\r`, `\\`, and keywords `null`/`nul`.

## `LEZ_CONFIG_FILE`, `EZA_CONFIG_FILE`

Explicitly specifies the path to a configuration file to load (`.toml`, `.yaml`, or `.yml`). Overrides standard discovery. An empty value names no file and is passed over, as if it were unset.

## `LEZ_THEME`, `EZA_THEME`

Names the theme to use instead of `theme.yml`, as `--theme` does, which overrides it. An empty value names none. It in turn overrides `name` under `[theme]` in the configuration file, and is not read under `--no-config`.

## `LEZ_CONFIG_DIR`, `EZA_CONFIG_DIR`

Specifies the directory where lez will look for its configuration and theme files. Defaults to `$XDG_CONFIG_HOME/lez` when `XDG_CONFIG_HOME` is set to an absolute path, otherwise the platform's configuration directory: `~/.config/lez` on Linux, `~/Library/Application Support/lez` on macOS and `%APPDATA%\lez` on Windows. In either place an existing `eza` directory is used when there is no `lez` one.

## `LEZ_QUOTING_STYLE`, `EZA_QUOTING_STYLE`

Specifies when file names are quoted, as if `--quotes` had been given. Valid values are `always`, `auto`, and `never`; an invalid value is passed over, as if the variable were unset. `--quotes=never` is equivalent to `ls -N`, and the command-line option overrides this variable.

## `QUOTING_STYLE`

GNU `ls`'s quoting style, read in its own words when neither `LEZ_QUOTING_STYLE` nor `EZA_QUOTING_STYLE` gives a style: `literal` is `--quotes=never`, `shell` and `shell-escape` are `auto`, and `shell-always` and `shell-escape-always` are `always`. Its other styles, `c`, `escape` and `locale`, have no counterpart here and are passed over. Like the variables above, it overrides the configuration file and is overridden by the command line.

## `LEZ_DEBUG`, `EZA_DEBUG`

Set to anything but an empty string to log what lez is doing to standard error, or to `trace` to log more.


CONFIGURATION FILES
===================

`lez` supports both global and per-directory configuration files written in TOML or YAML format.

## Discovery and Precedence

Configuration is evaluated in the following precedence order:
1. Command-line arguments
2. Environment variables (`LEZ_*`, `EZA_*`, `LS_COLORS`, etc.)
3. Local (per-directory) configuration file (`.lez.toml`, `.lez.yaml`, `.lez.yml`, `.eza.toml`, `.eza.yaml` in the current working directory)
4. Global configuration file: the first of `config.toml`, `lez.toml`, `config.yaml` and `config.yml` in the configuration directory (see `LEZ_CONFIG_DIR`)
5. Built-in defaults

A file named by `--config` or `LEZ_CONFIG_FILE` is loaded instead of both discovered files. Passing `--no-config` disables loading both global and per-directory configuration files.

For full schema and example configuration options, refer to `docs/config.example.toml`.


JSON OUTPUT
===========

`--json` prints the listing as one JSON document, ended by a newline. Its shape follows what is listed:

One directory, or files named on the command line
: Without `--long`, an array of the file names, such as `["Cargo.toml","src"]`. With `--long`, an object that maps each name to an object of that file's fields, such as `{"Cargo.toml":{"Permissions":".rw-r--r--","Size":"4.8k","User":"root","Date Modified":"6 Oct 22:16"}}`. When two of the files share a name, their paths are the keys instead.

Several directories
: An object that maps each directory, as it was given, to its listing.

Files and directories together
: An object with the files under `"files"` and the directories under `"directories"`.

`--recurse` or `--tree`
: An object that maps each directory to an object with its files under `"files"` and its subdirectories, each in the same shape, under `"directories"`. The directories at the depth where `--level` stops are listed with the files.

A field holds what the long view prints in a column, as a string, so the options that shape the long view shape it too: `--bytes` and `--binary` the size, `--time-style` and `--utc` the timestamps, and `--numeric` the user and group. A field the long view leaves empty, such as the size of a directory, is left out. What the long view prints under or beside a name, such as extended attributes, mount details or the files in an archive, is not part of the document.

The fields are named after the columns, and the options that add a column add its field:

`"Permissions"`
: The file type and permissions. It is named `"Mode"` on Windows, and `--no-permissions` leaves it out.

`"Octal"`
: The permissions in octal, with `--octal-permissions`.

`"Size"`
: The size, unless `--no-filesize` is given.

`"Blocksize"`, `"Blocks"`
: The allocated size, in bytes with `--blocksize` or in blocks with `--blocks`.

`"User"`, `"Group"`
: The owner, unless `--no-user` is given, and the group, with `--group`.

`"Links"`, `"inode"`
: The number of hard links, with `--links`, and the inode number, with `--inode`.

`"Date Modified"`, `"Date Changed"`, `"Date Accessed"`, `"Date Created"`
: The timestamps chosen with `--modified`, `--changed`, `--accessed`, `--created` or `--time`. Without any of them the modified time is shown, unless `--no-time` is given.

`"Git"`, `"Git Repo"`
: The Git status of a file, with `--git`, and of the repository a directory holds, with `--git-repos` or `--git-repos-no-status`.

`"Security Context"`, `"Flags"`
: The security context, with `--context`, and the file flags, with `--flags`.

`"Language"`, `"Code"`, `"Code %"`
: With `--loc`, the language, unless `--no-language` is given, and the lines of code as a count, a share of the listing's total, or both.

`"Target"`
: Where a symbolic link points, unless `--no-symlink-targets` is given.

Later versions may add fields, so a program that reads the document should pass over those it does not know.


EXIT STATUSES
=============

0
: If everything goes OK.

1
: If there was an I/O error during operation.

2
: If a path given on the command line does not exist.

3
: If there was a problem with the command-line arguments.

13
: If permission is denied to access a path.


AUTHOR
======

lez is maintained by fxrdhan <https://github.com/fxrdhan>.

**Source code:** `https://github.com/fxrdhan/lez` \
**Contributors:** `https://github.com/fxrdhan/lez/graphs/contributors`

Lineage: `exa` (by Benjamin Sago) ➔ `eza` (community fork) ➔ `lez` (by fxrdhan).


SEE ALSO
========

**lez_colors**(5), **lez_colors-explanation**(5)
