// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use clap::{
    Error, ValueEnum, arg,
    builder::{
        PossibleValue,
        styling::{AnsiColor, Effects, Styles},
    },
    value_parser,
};

use crate::{
    fs::filter::{SortCase, SortField},
    options::completions::Shell,
    output::{file_name::Absolute, time::TimeFormat},
};

const HELP_STYLES: Styles = Styles::styled()
    .header(AnsiColor::BrightGreen.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::BrightGreen.on_default().effects(Effects::BOLD))
    .literal(AnsiColor::BrightCyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::Cyan.on_default())
    .error(AnsiColor::BrightRed.on_default().effects(Effects::BOLD))
    .valid(AnsiColor::BrightCyan.on_default().effects(Effects::BOLD))
    .invalid(AnsiColor::Yellow.on_default().effects(Effects::BOLD));

const SORT_FIELDS_HELP: &str = "[default: name] [possible values:
  name, Name, .name, .Name, lexicographic, Lexicographic,
  ext, Ext, path, Path, created,
  date, age, accessed, changed,
  size, inode, type, none]";

const TIME_FIELDS_HELP: &str = "[possible values:
  mod|m|modified, acc|accessed, ch|changed, cr|created]";

const FORMAT_STYLE_FIELDS_HELP: &str = "[possible values:
  default, iso, long-iso, full-iso, relative, relative-recent, \"+<CUSTOM_FORMAT>\"]";

pub fn get_command() -> clap::Command {
    let command = clap::Command::new(clap::crate_name!())
        .author(clap::crate_authors!())
        .about(clap::crate_description!())
        .version(include_str!(concat!(
            env!("OUT_DIR"),
            "/version_string.txt"
        )))
        .disable_help_flag(true)
        .disable_version_flag(true)
        .args_override_self(true)
        .styles(HELP_STYLES)
        .arg(
            arg!([FILE]...)
                .value_parser(clap::value_parser!(OsString))
                .hide_short_help(true),
        );

    // Each heading's arguments are added by a function of its own. In a
    // debug build every value in a builder chain keeps a stack slot of its
    // own, and one chain of all of them took a frame of nearly a mebibyte,
    // the whole of a Windows main thread's stack.
    let command = meta_options(command);
    let command = layout_options(command);
    let command = display_options(command);
    let command = filtering_options(command);
    let command = sorting_options(command);
    long_view_options(command)
}

fn meta_options(command: clap::Command) -> clap::Command {
    command
        .next_help_heading("META OPTIONS")
        .arg(arg!(--stdin "read file names from stdin").overrides_with("stdin0"))
        .arg(arg!(--stdin0 "read NUL-separated file names from stdin").overrides_with("stdin"))
        .arg(
            arg!(--config <PATH> "load custom configuration file")
                .value_parser(value_parser!(PathBuf)),
        )
        .arg(arg!(--"no-config" "do not read any configuration file"))
        .arg(
            arg!(--completions <SHELL> "print the completion script for SHELL and exit")
                .value_parser(value_parser!(Shell)),
        )
        .arg(arg!(-'?' --help "Print help").action(clap::ArgAction::HelpShort))
        .arg(arg!(--version "Print version").action(clap::ArgAction::Version))
        // `ls -v` orders embedded numbers by value, which is what sorting by
        // name already does here -- the collator runs with `Numeric::On`. The
        // flag exists so that reflex does the expected thing rather than
        // printing a version string and exiting, which is what it used to do.
        .arg(arg!(v: -v "sort numerically within names, as `ls -v` does (the default)"))
}

fn layout_options(command: clap::Command) -> clap::Command {
    command
        .next_help_heading("LAYOUT OPTIONS")
        .arg(arg!(-'1' --oneline "display one entry per line"))
        .arg(arg!(-l --long "display extended file metadata as a table"))
        .arg(arg!(-G --grid "display entries as a grid (default)"))
        .arg(arg!(-x --across "sort the grid across, rather than downwards"))
        .arg(arg!(-R --recurse "recurse into directories"))
        .arg(arg!(-T --tree "recurse into directories as a tree"))
        .arg(arg!(-L --level <DEPTH> "limit the depth of recursion")
            .value_parser(value_parser!(usize)))
        .arg(arg!(--code <MODE> "summarise lines of code by language, recursing the tree or git repo")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(CodeContent))
            .default_missing_value("both")
            .hide_possible_values(true))
        .arg(arg!(--"follow-symlinks" "drill down into symbolic links that point to directories"))
        .arg(arg!(--zero "end each output line with NUL, not newline (raw unquoted names)"))
        .arg(arg!(--"one-file-system" "do not cross filesystem boundaries when recursing or computing total size"))
        .arg(arg!(-w --width <COLS> "set screen width in columns")
            .value_parser(value_parser!(usize)))
        .arg(arg!(--spacing <SPACES> "set number of spaces between columns")
            .value_parser(value_parser!(usize)))
        .arg(arg!(--json "display as a json object"))
        .arg(arg!(--explain "list each entry with the rules behind its color and icon"))
}

fn display_options(command: clap::Command) -> clap::Command {
    command
        .next_help_heading("DISPLAY OPTIONS")
        .arg(arg!(-F --classify [WHEN] "display file type indicators. An explicit value requires '=' (e.g. -F=always)")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(ShowWhen))
            .default_missing_value("auto"))
        .arg(arg!(-X --dereference  "dereference symbolic links when displaying information"))
        .arg(arg!(--absolute "display entries with their absolute path")
            .num_args(0..=1)
            .require_equals(true)
            .action(clap::ArgAction::Set)
            .value_parser(value_parser!(Absolute))
            .default_missing_value("on")
            .default_value("off")
            .hide_default_value(true))
        .arg(arg!(--color <WHEN> "when to use terminal colors")
            .visible_alias("colour")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(ShowWhen))
            .default_missing_value("auto")
            .default_value("auto"))
        .arg(arg!(--"color-scale" <FIELDS> "highlight value of FIELDS distinctly")
            .visible_alias("colour-scale")
            .num_args(0..)
            .require_equals(true)
            .value_parser(value_parser!(ColorScaleArgs))
            .default_missing_value("all")
            .value_delimiter(','))
        .arg(arg!(--"color-scale-mode" <MODE> "mode for --color-scale")
            .visible_alias("colour-scale-mode")
            .num_args(1)
            .value_parser(value_parser!(ColorScaleModeArgs))
            .default_value("gradient"))
        .arg(arg!(--theme <NAME> "use themes/NAME.yml from the configuration directory")
            .value_parser(value_parser!(OsString)))
        .arg(arg!(--icons <WHEN> "when to display icons")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(ShowWhen))
            .default_missing_value("auto"))
        .arg(arg!(--"probe-empty-dirs" <WHEN> "when to probe directories for emptiness")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(ShowWhen))
            .default_missing_value("always"))
        .arg(arg!(--hyperlink <WHEN> "when to display entries as hyperlinks")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(ShowWhen))
            .default_missing_value("auto"))
        .arg(arg!(--quotes <WHEN> "when to quote file names (always, auto, never)")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(ShowWhen))
            .default_missing_value("auto")
            .hide_default_value(true)
            .overrides_with_all(["no-quotes", "literal"]))
        .arg(arg!(--"no-quotes" "don't quote file names with spaces")
            .hide(true)
            .overrides_with_all(["quotes", "literal"]))
        .arg(arg!(-N --literal "print file names without quoting, as `ls -N` does")
            .overrides_with_all(["quotes", "no-quotes"]))
        .arg(arg!(--"short-nix" "abbreviate Nix store hashes in file names and paths"))
        .arg(arg!(--"no-symlink-targets" "do not show symlink targets (the `-> ...`)"))
        .arg(arg!(--summary "display total summary statistics of entries"))
        .arg(arg!(--"mime-types" "determine file MIME types to better inform styling decisions (unix only)"))
}

fn filtering_options(command: clap::Command) -> clap::Command {
    command
        .next_help_heading("FILTERING OPTIONS")
        .arg(arg!(-a --all... "show hidden files. Use this twice to also show the '.' and '..' directories"))
        .arg(arg!(-A --"almost-all" "equivalent to --all; included for compatibility with `ls -A`"))
        .arg(arg!(--"show-dotfiles" "show dot-prefixed files without showing other hidden files"))
        .arg(arg!(--"no-system" "do not show system files (Windows only)")
            .alias("hide-system")
            .alias("no-system-files"))
        .arg(arg!(--"no-hidden-attrib" "do not show entries with the Windows hidden attribute (Windows only)")
            .alias("hide-hidden-attrib")
            .alias("no-hidden-attributes"))
        .arg(arg!(--"no-hidden-links" "do not show Windows hidden profile links / junctions (Windows only)")
            .alias("no-junctions"))
        .arg(arg!(-d --"treat-dirs-as-files" "treat directories as files; don't list their contents")
            .alias("list-dirs") // TODO: compat alias to remove (above flag published in v0.23.4 / 2025-10-03)
            .conflicts_with_all(["recurse", "tree"]))
        .arg(arg!(-D --"only-dirs" "list only directories")
            .overrides_with("only-files"))
        .arg(arg!(-f --"only-files" "list only files")
            .overrides_with("only-dirs"))
        .arg(arg!(--"show-symlinks" "explicitly show symbolic links (with --only-dirs and --only-files)")
            .overrides_with("no-symlinks"))
        .arg(arg!(--"no-symlinks" "do not show symbolic links")
            .overrides_with("show-symlinks"))
        .arg(arg!(-I --"ignore-glob" <GLOBS> "glob patterns (pipe-separated) of files to ignore")
            .action(clap::ArgAction::Append))
        .arg(arg!(--"ignore-glob-ci" <GLOBS> "glob patterns (pipe-separated) of files to ignore (case-insensitive)")
            .action(clap::ArgAction::Append))
        .arg(arg!(--"include-glob" <GLOBS> "glob patterns (pipe-separated) of files to list; directories are always listed")
            .action(clap::ArgAction::Append))
        .arg(arg!(--"git-ignore" "ignore files mentioned in '.gitignore'")
            .overrides_with_all(["no-git", "no-git-ignore"]))
        .arg(arg!(--"no-git-ignore" "do not ignore files mentioned in '.gitignore'")
            .overrides_with("git-ignore"))
        .arg(arg!(--"cachedir-ignore" "ignore directories with a 'CACHEDIR.TAG' file"))
        .arg(arg!(-'W' --"warn-hidden" "print a message showing the number of hidden and ignored items; give twice to always print")
            .action(clap::ArgAction::Count))
        .arg(arg!(--"ignore-submodule-contents" "do not list contents of submodules"))
        .arg(arg!(--since <DURATION> "filter and display only files created or modified within the specified duration window")
            .value_parser(super::duration::parse_duration))
}

fn sorting_options(command: clap::Command) -> clap::Command {
    command
        .next_help_heading("SORTING OPTIONS")
        .arg(arg!(--"group-directories-first" "list directories before other files")
            .id("dirs-first")
            .overrides_with("dirs-last"))
        .arg(arg!(--"group-directories-last" "list directories after other files")
            .id("dirs-last")
            .overrides_with("dirs-first"))
        .arg(arg!(--"group-dotfiles-first" "list dotfiles before other files, within the directory groups"))
        .arg(arg!(-s --sort <FIELD>)
            .help(format!("which field to sort by {SORT_FIELDS_HELP}"))
            .value_parser(value_parser!(SortField))
            .default_value("name")
            .hide_default_value(true)
            .hide_possible_values(true))
        .arg(arg!(-r --reverse "reverse the sort order"))
}

fn long_view_options(command: clap::Command) -> clap::Command {
    command
        .next_help_heading("LONG VIEW OPTIONS")
        .arg(arg!(-h --header "add a header row to each column"))
        .arg(arg!(-i --inode "list each file's inode number"))
        .arg(arg!(--loc <MODE> "add lines-of-code and language columns [modes: lines, percent, both]")
            .num_args(0..=1)
            .require_equals(true)
            .value_parser(value_parser!(CodeContent))
            .default_missing_value("both")
            .hide_possible_values(true))
        .arg(arg!(-o --"octal-permissions" "list each file's permission in octal format"))
        .arg(arg!(-H --links "list each file's number of hard links"))
        .arg(arg!(-b --binary "show file sizes with binary prefixes")
            .overrides_with("bytes"))
        .arg(arg!(-B --bytes "show file sizes in bytes, without any prefixes")
            .overrides_with("binary"))
        .arg(arg!(--"total-size" "show the size of a directory as the one of its content (unix only)"))
        .arg(arg!(-S --blocksize "list size of allocated file system blocks in bytes")
            .overrides_with("blocks"))
        .arg(arg!(--blocks "list number of allocated file system blocks")
            .overrides_with("blocksize"))
        .arg(arg!(-g --group "list each file's group"))
        .arg(arg!(--"smart-group" "only show group if it has a different name from owner (with --group)"))
        .arg(arg!(-n --numeric "show user and group as their numeric IDs"))
        .arg(arg!(--"owner-width" <COLS> "cut user and group names to COLS columns, ending in an ellipsis")
            .value_parser(value_parser!(u16).range(1..)))
        .arg(arg!(-t --time <FIELD>)
            .help(format!("show a timestamp (-lt acc, or -lt=acc if acc is a path).\nBare -t sorts by modification time, newest first. {TIME_FIELDS_HELP}"))
            .value_parser(value_parser!(TimeArgs))
            .hide_possible_values(true))
        .arg(arg!(-m --modified "show the modified timestamp field (replace default field, combinable)"))
        .arg(arg!(-u --accessed "show the accessed timestamp field (replace default field, combinable)"))
        .arg(arg!(--changed "show the changed timestamp field (replace default field, combinable)"))
        .arg(arg!(-U --created "show the created timestamp field (replace default field, combinable)"))
        .arg(arg!(--utc "show the time in the UTC timezone"))
        .arg(arg!(--"time-style" <STYLE>)
            .help(format!("how to format timestamps {FORMAT_STYLE_FIELDS_HELP}"))
            .value_parser(TimeFormatParser)
            .hide_possible_values(false))
        .arg(arg!(-O --flags "list file flags (Linux, macOS, BSD, and Windows)").id("file-flags"))
        .arg(arg!(-Z --context "list each file's security context").id("security-context"))
        .arg(arg!(--git "list each file's Git status, if tracked or ignored")
            .overrides_with("no-git"))
        .arg(arg!(--"git-glyphs" "display Git status with Nerd Font glyphs / icons"))
        .arg(arg!(--"git-repos" "list root of git-tree status")
            .overrides_with_all(["git-repos-no-status", "no-git"]))
        .arg(arg!(--"git-repos-no-status" "list each git-repos branch name (much faster)")
            .overrides_with_all(["git-repos", "no-git"]))
        .arg(arg!(-M --mounts "show mount details (Linux and macOS only)"))
        .arg(arg!(-'@' --extended "list each file's extended attributes and sizes"))
        .arg(arg!(--"no-extended" "don't show the marker that a file has extended attributes"))
        .arg(arg!(--"inspect-archives" "list the contents of supported archives (.tar, .zip) in long view"))
        .arg(arg!(-e --tags "list each file's color tags stored in extended attributes"))
        .arg(arg!(--"no-permissions" "suppress the permissions field"))
        .arg(arg!(--"no-filesize" "suppress the filesize field"))
        .arg(arg!(--"size-digits" <NUM> "number of digits to display for file sizes (1..=8, default: 3)")
            .alias("digits")
            .value_parser(value_parser!(u8).range(1..=8)))
        .arg(arg!(--"percent-digits" <NUM> "number of decimal digits to display for percentages (0..=8, default: 1)")
            .alias("precision-percent")
            .value_parser(value_parser!(u8).range(0..=8)))
        .arg(arg!(--"no-user" "suppress the user field"))
        .arg(arg!(--"no-time" "suppress the time field"))
        .arg(arg!(--"no-language" "suppress the language field in --loc"))
        .arg(arg!(--"no-git" "suppress Git fields (overrides --git, --git-repos, --git-repos-no-status, --git-ignore)")
            .overrides_with_all(["git", "git-repos", "git-repos-no-status", "git-ignore"]))
        .arg(arg!(--"print-total" "display total number of entries"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowWhen {
    // icons, colors, quotes, headers ? eventually
    Always,
    Auto,
    Never,
}

impl ValueEnum for ShowWhen {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self::Always, Self::Auto, Self::Never]
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(match self {
            Self::Always => PossibleValue::new("always"),
            Self::Auto => PossibleValue::new("auto").alias("automatic"),
            Self::Never => PossibleValue::new("never"),
        })
    }

    fn from_str(s: &str, _ignore_case: bool) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "" | "auto" | "automatic" => Ok(Self::Auto),
            "always" => Ok(Self::Always),
            "never" => Ok(Self::Never),
            e => Err(String::from(e)),
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum ColorScaleArgs {
    All,
    Age,
    Size,
}

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum ColorScaleModeArgs {
    Fixed,
    Gradient,
}

pub use crate::loc::CodeContent;

impl ValueEnum for CodeContent {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self::Lines, Self::Percent, Self::Both]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(match self {
            Self::Lines => PossibleValue::new("lines"),
            Self::Percent => PossibleValue::new("percent"),
            Self::Both => PossibleValue::new("both"),
        })
    }
}

impl ValueEnum for SortField {
    fn value_variants<'a>() -> &'a [Self] {
        &[
            Self::Name(SortCase::AaBbCc),
            Self::Name(SortCase::ABCabc),
            Self::NameMixHidden(SortCase::AaBbCc),
            Self::NameMixHidden(SortCase::ABCabc),
            Self::NameLexicographic(SortCase::AaBbCc),
            Self::NameLexicographic(SortCase::ABCabc),
            Self::Path(SortCase::AaBbCc),
            Self::Path(SortCase::ABCabc),
            Self::Size,
            #[cfg(unix)]
            Self::BlockSize,
            Self::Extension(SortCase::AaBbCc),
            Self::Extension(SortCase::ABCabc),
            Self::ModifiedDate,
            Self::ModifiedAge,
            Self::ChangedDate,
            Self::AccessedDate,
            Self::CreatedDate,
            #[cfg(unix)]
            Self::FileInode,
            Self::FileType,
            Self::Unsorted,
        ]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(match self {
            Self::Name(SortCase::AaBbCc) => PossibleValue::new("name").alias("filename"),
            Self::Name(SortCase::ABCabc) => PossibleValue::new("Name").alias("Filename"),
            Self::NameMixHidden(SortCase::AaBbCc) => PossibleValue::new(".name").alias(".filename"),
            Self::NameMixHidden(SortCase::ABCabc) => PossibleValue::new(".Name").alias(".Filename"),
            Self::NameLexicographic(SortCase::AaBbCc) => {
                PossibleValue::new("lexicographic").aliases(["lex", "lg"])
            }
            Self::NameLexicographic(SortCase::ABCabc) => {
                PossibleValue::new("Lexicographic").aliases(["Lex", "Lg"])
            }
            Self::Path(SortCase::AaBbCc) => PossibleValue::new("path").aliases([
                "relative-path",
                "relpath",
                "relative_path",
                "path-ignorecase",
                "relative-path-ignorecase",
            ]),
            Self::Path(SortCase::ABCabc) => PossibleValue::new("Path").aliases([
                "Relative-path",
                "Relative-Path",
                "Relpath",
                "Relative_path",
                "path-case",
                "relative-path-case",
            ]),
            Self::Size => PossibleValue::new("size").aliases([
                "filesize",
                "loc",
                "code",
                "lines",
                "percent",
                "percentage",
            ]),
            #[cfg(unix)]
            Self::BlockSize => PossibleValue::new("blocks").aliases(vec!["block", "blocksize"]),
            Self::Extension(SortCase::AaBbCc) => PossibleValue::new("ext").alias("extension"),
            Self::Extension(SortCase::ABCabc) => PossibleValue::new("Ext").alias("Extension"),
            // “old” and “oldest” sort oldest files at the top and newest at the bottom.
            Self::ModifiedDate => {
                PossibleValue::new("date").aliases(vec!["time", "mod", "modified", "old", "oldest"])
            }
            // “age”, “new”, and “newest” sort files with least age (the newest files) at the top.
            Self::ModifiedAge => PossibleValue::new("age").aliases(vec!["new", "newest"]),
            Self::ChangedDate => PossibleValue::new("changed").alias("ch"),
            Self::AccessedDate => PossibleValue::new("accessed").alias("acc"),
            Self::CreatedDate => PossibleValue::new("created").alias("cr"),
            #[cfg(unix)]
            Self::FileInode => PossibleValue::new("inode"),
            Self::FileType => PossibleValue::new("type"),
            Self::Unsorted => PossibleValue::new("none"),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimeArgs {
    Modified,
    Changed,
    Accessed,
    Created,
}

impl ValueEnum for TimeArgs {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self::Modified, Self::Changed, Self::Accessed, Self::Created]
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(match self {
            Self::Modified => PossibleValue::new("modified").aliases(vec!["mod", "m"]),
            Self::Changed => PossibleValue::new("changed").alias("ch"),
            Self::Accessed => PossibleValue::new("accessed").alias("acc"),
            Self::Created => PossibleValue::new("created").alias("cr"),
        })
    }
}

#[allow(unused)]
#[derive(Debug, Clone)]
pub struct TimeFormatParser;

impl clap::builder::ValueParserFactory for TimeFormat {
    type Parser = TimeFormatParser;
    fn value_parser() -> Self::Parser {
        TimeFormatParser
    }
}

impl clap::builder::TypedValueParser for TimeFormatParser {
    type Value = TimeFormat;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        _arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<Self::Value, Error> {
        let s = value.to_str().ok_or_else(|| {
            // A raw error is printed as it is, so it carries its own end,
            // worded as clap words the other invalid values.
            Error::raw(
                clap::error::ErrorKind::InvalidUtf8,
                format!(
                    "invalid value '{}' for '--time-style <STYLE>': not valid UTF-8\n\n\
                     For more information, try '--help'.\n",
                    value.to_string_lossy()
                ),
            )
            .with_cmd(cmd)
        })?;
        match TimeFormat::try_from_str(s) {
            Err(s) => Err(Error::raw(clap::error::ErrorKind::InvalidValue, s).with_cmd(cmd)),
            Ok(v) => Ok(v),
        }
    }
}

impl ValueEnum for Absolute {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self::On, Self::Off, Self::Follow]
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(match self {
            Self::On => PossibleValue::new("on").alias("yes"),
            Self::Off => PossibleValue::new("off").alias("no"),
            Self::Follow => PossibleValue::new("follow"),
        })
    }
}

// A flag like `-F[=WHEN]` leaves both the next word and the next flag in
// a group such as `-lFt` alone.
fn takes_separate_value(arg: &clap::Arg) -> bool {
    arg.get_action().takes_values() && !arg.is_require_equals_set()
}

fn long_takes_separate_value(command: &clap::Command, name: &str) -> bool {
    !name.contains('=')
        && command.get_arguments().any(|arg| {
            takes_separate_value(arg)
                && (arg.get_long() == Some(name)
                    || arg
                        .get_all_aliases()
                        .is_some_and(|aliases| aliases.contains(&name)))
        })
}

fn is_value_free_short(command: &clap::Command, short: char) -> bool {
    command
        .get_arguments()
        .find(|arg| arg.get_short() == Some(short))
        .is_some_and(|arg| !takes_separate_value(arg))
}

fn is_time_value(value: &str) -> bool {
    TimeArgs::from_str(value, false).is_ok()
}

#[derive(Default)]
struct TimeContext {
    // No explicit layout, -l, or -1. The last of -l and -1 wins.
    long: Option<bool>,
    has_path: bool,
}

impl TimeContext {
    // Only needed for a separate word that could be a timestamp. Look on
    // both sides of -t, skipping option values and the program name.
    fn from_args(args: &[OsString], command: &clap::Command) -> Self {
        let mut context = Self::default();
        let mut words = args
            .iter()
            .skip(usize::from(!command.is_no_binary_name_set()))
            .peekable();
        while let Some(word) = words.next() {
            let s = word.to_string_lossy();
            if s == "--" {
                context.has_path |= words.next().is_some();
                break;
            }
            if let Some(long) = s.strip_prefix("--") {
                match long {
                    "long" => context.long = Some(true),
                    "oneline" => context.long = Some(false),
                    _ if long_takes_separate_value(command, long) => {
                        words.next();
                    }
                    _ => {}
                }
            } else if let Some(shorts) = s.strip_prefix('-').filter(|v| !v.is_empty()) {
                let mut chars = shorts.chars();
                while let Some(c) = chars.next() {
                    match c {
                        'l' => context.long = Some(true),
                        '1' => context.long = Some(false),
                        't' => {
                            let rest = chars.as_str();
                            if rest.is_empty() {
                                words.next_if(|v| v.to_str().is_some_and(is_time_value));
                            } else if rest.starts_with('=') || is_time_value(rest) {
                                break;
                            }
                        }
                        _ if !is_value_free_short(command, c) => {
                            if chars.as_str().is_empty() {
                                words.next();
                            }
                            break;
                        }
                        _ => {}
                    }
                }
            } else {
                context.has_path = true;
            }
        }
        context
    }

    fn selects_field(&self, word: &str, standalone: bool) -> bool {
        // Preserve `-t accessed FILE` and `FILE -t accessed` even if there
        // is also an entry named `accessed`. Short aliases and grouped -t
        // must never take an existing path out of a multi-file listing.
        let full_field =
            standalone && matches!(word, "modified" | "accessed" | "changed" | "created");
        match self.long {
            Some(false) => return false,
            None if !full_field => return false,
            Some(true) if full_field && self.has_path => return true,
            _ => {}
        }

        // A dangling link is a path too. Leave errors other than a missing
        // entry to the normal file handling code.
        std::fs::symlink_metadata(word).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    }
}

/// Split a possible sort flag from its neighbours. Attached time values
/// (`-ltacc`, `-t=acc`) and values of other flags (`-stime`) belong to clap.
fn short_time_group<'a>(arg: &'a OsStr, command: &clap::Command) -> Option<(&'a str, &'a str)> {
    let shorts = arg.to_str()?.strip_prefix('-')?;
    let (before, after) = shorts.split_once('t')?;
    if shorts.starts_with('-') || !before.chars().all(|c| is_value_free_short(command, c)) {
        return None;
    }
    if !after.is_empty()
        && (after.starts_with('=')
            || is_time_value(after)
            || !after.chars().all(|c| is_value_free_short(command, c)))
    {
        return None;
    }
    Some((before, after))
}

pub fn normalize_args<I, T>(itr: I, command: &clap::Command) -> Vec<OsString>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let args: Vec<OsString> = itr.into_iter().map(Into::into).collect();
    let context = std::cell::LazyCell::new(|| TimeContext::from_args(&args, command));
    let mut normalized = Vec::with_capacity(args.len());
    for (i, arg) in args.iter().enumerate() {
        if arg == "--" {
            normalized.extend_from_slice(&args[i..]);
            break;
        }

        if let Some((before, after)) = short_time_group(arg, command) {
            if after.is_empty()
                && let Some(word) = args.get(i + 1).and_then(|v| v.to_str())
                && is_time_value(word)
                && context.selects_field(word, before.is_empty())
            {
                normalized.push(arg.clone());
                continue;
            }

            if !before.is_empty() {
                normalized.push(OsString::from(format!("-{before}")));
            }
            normalized.push(OsString::from("--sort=age"));
            if !after.is_empty() {
                normalized.push(OsString::from(format!("-{after}")));
            }
        } else {
            normalized.push(arg.clone());
        }
    }
    normalized
}

fn find_optional_long_arg<'a>(command: &'a clap::Command, name: &str) -> Option<&'a clap::Arg> {
    command.get_arguments().find(|arg| {
        arg.is_require_equals_set()
            && (arg.get_long() == Some(name)
                || arg
                    .get_all_aliases()
                    .is_some_and(|aliases| aliases.contains(&name)))
    })
}

fn find_optional_short_arg(command: &clap::Command, short: char) -> Option<&clap::Arg> {
    command
        .get_arguments()
        .find(|arg| arg.is_require_equals_set() && arg.get_short() == Some(short))
}

fn matches_optional_arg_value(arg: &clap::Arg, candidate: &OsStr) -> bool {
    let Some(text) = candidate.to_str() else {
        return false;
    };
    if text.is_empty() || text.starts_with('-') {
        return false;
    }
    let Some(possible_iter) = arg.get_value_parser().possible_values() else {
        return false;
    };
    let possible_values: Vec<_> = possible_iter.collect();
    if possible_values.is_empty() {
        return false;
    }
    let matches_one =
        |part: &str| !part.is_empty() && possible_values.iter().any(|pv| pv.matches(part, false));
    if let Some(delim) = arg.get_value_delimiter() {
        text.split(delim).all(matches_one)
    } else {
        matches_one(text)
    }
}

/// Scans post-`normalize_args` CLI arguments for words immediately following a
/// bare `require_equals` flag that match one of that flag's accepted values.
///
/// Used to emit a `did you mean '<flag>=<value>'?` diagnostic only if that
/// argument later fails with `ErrorKind::NotFound`.
pub fn optional_value_hints(
    args: &[OsString],
    command: &clap::Command,
) -> HashMap<OsString, String> {
    let mut hints = HashMap::new();
    let mut i = usize::from(!command.is_no_binary_name_set());

    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            break;
        }
        if let Some(s) = arg.to_str() {
            if let Some(long) = s.strip_prefix("--") {
                if long.contains('=') {
                    i += 1;
                    continue;
                }
                if long_takes_separate_value(command, long) {
                    i += 2;
                    continue;
                }
                if let Some(opt_arg) = find_optional_long_arg(command, long)
                    && let Some(next) = args.get(i + 1)
                    && matches_optional_arg_value(opt_arg, next)
                {
                    hints.entry(next.clone()).or_insert_with(|| {
                        format!(
                            "optional values require '='; did you mean '{s}={}'?",
                            next.to_string_lossy()
                        )
                    });
                }
            } else if let Some(shorts) = s.strip_prefix('-').filter(|v| !v.is_empty()) {
                let mut chars = shorts.chars();
                let mut trailing_optional: Option<&clap::Arg> = None;
                let mut consumes_next = false;

                while let Some(c) = chars.next() {
                    if c == '=' {
                        trailing_optional = None;
                        break;
                    }
                    if !is_value_free_short(command, c) {
                        if chars.as_str().is_empty() {
                            consumes_next = true;
                        }
                        trailing_optional = None;
                        break;
                    }
                    if chars.as_str().is_empty() {
                        trailing_optional = find_optional_short_arg(command, c);
                    }
                }

                if consumes_next {
                    i += 2;
                    continue;
                }
                if let Some(opt_arg) = trailing_optional
                    && let Some(next) = args.get(i + 1)
                    && matches_optional_arg_value(opt_arg, next)
                {
                    hints.entry(next.clone()).or_insert_with(|| {
                        format!(
                            "optional values require '='; did you mean '{s}={}'?",
                            next.to_string_lossy()
                        )
                    });
                }
            }
        }
        i += 1;
    }

    hints
}

#[cfg(test)]
pub mod test {
    use super::*;

    pub fn mock_cli<I, T>(itr: I) -> clap::ArgMatches
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        let command = get_command().no_binary_name(true);
        let args = normalize_args(itr, &command);
        command.get_matches_from(args)
    }

    pub fn mock_cli_try<I, T>(itr: I) -> Result<clap::ArgMatches, clap::error::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        let command = get_command().no_binary_name(true);
        let args = normalize_args(itr, &command);
        command.try_get_matches_from(args)
    }

    #[test]
    fn deduce_files() {
        let cli = mock_cli(vec!["file1", "file2"]);
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["file1", "file2"]
        );
    }

    #[test]
    fn accepts_automatic_color_value() {
        let cli = mock_cli_try(["--color=automatic"]).unwrap();
        assert_eq!(cli.get_one::<ShowWhen>("color"), Some(&ShowWhen::Auto));
    }

    #[test]
    fn accepts_colour_scale_aliases() {
        let cli = mock_cli_try(["--colour-scale=size", "--colour-scale-mode=fixed"]).unwrap();
        assert_eq!(
            cli.get_many::<ColorScaleArgs>("color-scale")
                .unwrap()
                .collect::<Vec<_>>(),
            [&ColorScaleArgs::Size]
        );
        assert_eq!(
            cli.get_one::<ColorScaleModeArgs>("color-scale-mode"),
            Some(&ColorScaleModeArgs::Fixed)
        );
    }

    /// `--help` spells it "color" throughout and names each `--colour`
    /// alias, so searching it for either spelling finds every colour option.
    #[test]
    fn help_spells_color_and_names_the_colour_aliases() {
        let command = get_command();
        for (long, alias) in [
            ("color", "colour"),
            ("color-scale", "colour-scale"),
            ("color-scale-mode", "colour-scale-mode"),
        ] {
            let arg = command
                .get_arguments()
                .find(|arg| arg.get_long() == Some(long))
                .unwrap();
            assert_eq!(arg.get_visible_aliases(), Some(vec![alias]), "--{long}");
        }

        let help = get_command().render_help().to_string();
        let british: Vec<&str> = help
            .lines()
            .filter(|line| line.contains("colour") && !line.contains("--colour"))
            .collect();
        assert!(british.is_empty(), "{british:?}");
    }

    #[test]
    fn classify_does_not_consume_positional_files() {
        let cli = mock_cli(vec!["-alF", "."]);
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["."]
        );
        assert_eq!(cli.get_one::<ShowWhen>("classify"), Some(&ShowWhen::Auto));

        let cli_multiple = mock_cli(vec!["-F", "path1", "path2"]);
        assert_eq!(
            cli_multiple
                .get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["path1", "path2"]
        );
        assert_eq!(
            cli_multiple.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Auto)
        );

        let cli_long = mock_cli(vec!["--classify", "path1", "path2"]);
        assert_eq!(
            cli_long
                .get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["path1", "path2"]
        );
        assert_eq!(
            cli_long.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Auto)
        );
    }

    #[test]
    fn classify_does_not_consume_keyword_named_files() {
        let cli = mock_cli(vec!["-F", "auto", "never", "always"]);
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["auto", "never", "always"]
        );
        assert_eq!(cli.get_one::<ShowWhen>("classify"), Some(&ShowWhen::Auto));
    }

    #[test]
    fn classify_accepts_explicit_values() {
        let cli_always = mock_cli(vec!["--classify=always", "."]);
        assert_eq!(
            cli_always.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Always)
        );
        assert_eq!(
            cli_always
                .get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["."]
        );

        let cli_never = mock_cli(vec!["--classify=never", "."]);
        assert_eq!(
            cli_never.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Never)
        );

        let cli_auto = mock_cli(vec!["--classify=auto", "."]);
        assert_eq!(
            cli_auto.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Auto)
        );

        let cli_short_always = mock_cli(vec!["-F=always", "."]);
        assert_eq!(
            cli_short_always.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Always)
        );

        let cli_short_never = mock_cli(vec!["-F=never", "."]);
        assert_eq!(
            cli_short_never.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Never)
        );

        let cli_short_auto = mock_cli(vec!["-F=auto", "."]);
        assert_eq!(
            cli_short_auto.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Auto)
        );
    }

    #[test]
    fn classify_short_flag_clustering() {
        let cli = mock_cli(vec!["-Fa", "path1"]);
        assert_eq!(cli.get_one::<ShowWhen>("classify"), Some(&ShowWhen::Auto));
        assert_eq!(cli.get_count("all"), 1);
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["path1"]
        );

        let cli_laf = mock_cli(vec!["-laF", "path1"]);
        assert_eq!(
            cli_laf.get_one::<ShowWhen>("classify"),
            Some(&ShowWhen::Auto)
        );
        assert!(cli_laf.get_flag("long"));
        assert_eq!(cli_laf.get_count("all"), 1);
        assert_eq!(
            cli_laf
                .get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["path1"]
        );
    }

    #[test]
    fn help_uses_cargo_style_colors() {
        let command = get_command();
        let styles = command.get_styles();
        assert_eq!(
            styles.get_header(),
            &AnsiColor::BrightGreen.on_default().effects(Effects::BOLD)
        );
        assert_eq!(
            styles.get_usage(),
            &AnsiColor::BrightGreen.on_default().effects(Effects::BOLD)
        );
        assert_eq!(
            styles.get_literal(),
            &AnsiColor::BrightCyan.on_default().effects(Effects::BOLD)
        );
        assert_eq!(styles.get_placeholder(), &AnsiColor::Cyan.on_default());
        assert_eq!(
            styles.get_error(),
            &AnsiColor::BrightRed.on_default().effects(Effects::BOLD)
        );
        assert_eq!(
            styles.get_valid(),
            &AnsiColor::BrightCyan.on_default().effects(Effects::BOLD)
        );
        assert_eq!(
            styles.get_invalid(),
            &AnsiColor::Yellow.on_default().effects(Effects::BOLD)
        );
    }

    #[test]
    fn help_renders_correctly() {
        let mut command = get_command();
        let help_output = command.render_help().to_string();
        assert!(help_output.contains("Usage:"));
        assert!(help_output.contains("META OPTIONS"));
        assert!(help_output.contains("LAYOUT OPTIONS"));
        assert!(help_output.contains("DISPLAY OPTIONS"));
        assert!(help_output.contains("FILTERING OPTIONS"));
        assert!(help_output.contains("SORTING OPTIONS"));
        assert!(help_output.contains("LONG VIEW OPTIONS"));
    }

    #[test]
    fn icons_without_equals_does_not_consume_file() {
        let cli = mock_cli(vec!["--icons", "file1"]);
        assert_eq!(cli.get_one::<ShowWhen>("icons"), Some(&ShowWhen::Auto));
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["file1"]
        );
    }

    #[test]
    fn hyperlink_without_equals_does_not_consume_file() {
        let cli = mock_cli(vec!["--hyperlink", "file1"]);
        assert_eq!(cli.get_one::<ShowWhen>("hyperlink"), Some(&ShowWhen::Auto));
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["file1"]
        );
    }

    #[test]
    fn icons_and_hyperlink_do_not_consume_keyword_named_files() {
        let cli = mock_cli(vec!["--icons", "--hyperlink", "auto", "never", "always"]);
        assert_eq!(cli.get_one::<ShowWhen>("icons"), Some(&ShowWhen::Auto));
        assert_eq!(cli.get_one::<ShowWhen>("hyperlink"), Some(&ShowWhen::Auto));
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["auto", "never", "always"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn time_style_rejects_non_utf8() {
        use std::os::unix::ffi::OsStringExt;
        let args = vec![
            OsString::from("--time-style"),
            OsString::from_vec(b"\xff\xfe".to_vec()),
        ];
        let err = mock_cli_try(args).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidUtf8);
    }

    #[test]
    fn time_style_rejects_invalid_value() {
        let args = vec!["--time-style", "invalid_format_name"];
        let err = mock_cli_try(args).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn time_style_rejects_empty_custom_format() {
        let args = vec!["--time-style", "+"];
        let err = mock_cli_try(args).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn time_style_accepts_relative_recent() {
        let args = vec!["--time-style", "relative-recent"];
        assert!(mock_cli_try(args).is_ok());
    }

    #[test]
    fn time_style_accepts_relative_recent_with_days() {
        let args = vec!["--time-style", "relative-recent:14"];
        assert!(mock_cli_try(args).is_ok());
    }

    #[test]
    fn time_style_rejects_invalid_relative_recent_days() {
        let args = vec!["--time-style", "relative-recent:abc"];
        let err = mock_cli_try(args).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn ignore_glob_ci_arg_parsed() {
        let args = vec!["--ignore-glob-ci", "*.txt|*.md"];
        let matches = mock_cli(args);
        assert_eq!(
            matches
                .get_one::<String>("ignore-glob-ci")
                .map(String::as_str),
            Some("*.txt|*.md")
        );
    }

    #[test]
    fn time_aliases_parsed_correctly() {
        assert_eq!(
            mock_cli(vec!["--time=modified"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["--time=mod"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["--time=m"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["--time=accessed"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Accessed)
        );
        assert_eq!(
            mock_cli(vec!["--time=acc"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Accessed)
        );
        assert_eq!(
            mock_cli(vec!["--time=changed"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Changed)
        );
        assert_eq!(
            mock_cli(vec!["--time=ch"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Changed)
        );
        assert_eq!(
            mock_cli(vec!["--time=created"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Created)
        );
        assert_eq!(
            mock_cli(vec!["--time=cr"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Created)
        );
        assert_eq!(
            mock_cli(vec!["-t=modified"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["-t=mod"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["-t=m"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["-tmodified"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["-tmod"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["-t", "modified"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Modified)
        );
        assert_eq!(
            mock_cli(vec!["-t", "accessed"]).get_one::<TimeArgs>("time"),
            Some(&TimeArgs::Accessed)
        );
    }

    #[test]
    fn time_short_flag_clustering_ltr() {
        let cli = mock_cli(vec!["-ltr"]);
        assert!(cli.get_flag("long"));
        assert_eq!(cli.get_one::<TimeArgs>("time"), None);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedAge)
        );
        assert!(cli.get_flag("reverse"));
    }

    #[test]
    fn the_lexicographic_sort_field_answers_to_all_its_spellings() {
        for spelling in ["lexicographic", "lex", "lg"] {
            let cli = mock_cli(vec!["--sort", spelling]);
            assert_eq!(
                cli.get_one::<SortField>("sort"),
                Some(&SortField::NameLexicographic(SortCase::AaBbCc)),
                "--sort={spelling} should fold case",
            );
        }

        for spelling in ["Lexicographic", "Lex", "Lg"] {
            let cli = mock_cli(vec!["--sort", spelling]);
            assert_eq!(
                cli.get_one::<SortField>("sort"),
                Some(&SortField::NameLexicographic(SortCase::ABCabc)),
                "--sort={spelling} should sort uppercase first",
            );
        }
    }

    #[test]
    fn normalize_args_bare_short_t() {
        let cli = mock_cli(vec!["-t"]);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedAge)
        );
        assert_eq!(cli.get_one::<TimeArgs>("time"), None);
    }

    #[test]
    fn normalize_args_clustered_1tr() {
        let cli = mock_cli(vec!["-1tr"]);
        assert!(cli.get_flag("oneline"));
        assert!(cli.get_flag("reverse"));
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedAge)
        );
    }

    #[test]
    fn normalize_args_clustered_ltra() {
        let cli = mock_cli(vec!["-ltra"]);
        assert!(cli.get_flag("long"));
        assert!(cli.get_flag("reverse"));
        assert_eq!(cli.get_count("all"), 1);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedAge)
        );
    }

    #[test]
    fn normalize_args_positional_file_after_t() {
        let cli = mock_cli(vec!["-t", "file1.txt", "file2.txt"]);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedAge)
        );
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["file1.txt", "file2.txt"]
        );
    }

    #[test]
    fn normalize_args_precedence_t_then_sort() {
        let cli = mock_cli(vec!["-t", "--sort=name"]);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::Name(SortCase::AaBbCc))
        );
    }

    #[test]
    fn normalize_args_precedence_sort_then_t() {
        let cli = mock_cli(vec!["--sort=name", "-t"]);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedAge)
        );
    }

    #[test]
    fn normalize_args_attached_sort_protection() {
        let cli = mock_cli(vec!["-stime"]);
        assert_eq!(
            cli.get_one::<SortField>("sort"),
            Some(&SortField::ModifiedDate)
        );
    }

    #[test]
    fn normalize_args_positional_separator_double_dash() {
        let cli = mock_cli(vec!["--", "-ltra"]);
        assert!(!cli.get_flag("long"));
        assert_eq!(
            cli.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["-ltra"]
        );
    }

    #[test]
    fn normalize_args_raw_expansions() {
        let cmd = get_command();
        assert_eq!(
            normalize_args(vec!["-t"], &cmd),
            vec![OsString::from("--sort=age")]
        );
        assert_eq!(
            normalize_args(vec!["-ltra"], &cmd),
            vec![
                OsString::from("-l"),
                OsString::from("--sort=age"),
                OsString::from("-ra")
            ]
        );
        assert_eq!(
            normalize_args(vec!["-1tr"], &cmd),
            vec![
                OsString::from("-1"),
                OsString::from("--sort=age"),
                OsString::from("-r")
            ]
        );
        assert_eq!(
            normalize_args(vec!["-t", "modified"], &cmd),
            vec![OsString::from("-t"), OsString::from("modified")]
        );
        assert_eq!(
            normalize_args(vec!["-tmodified"], &cmd),
            vec![OsString::from("-tmodified")]
        );
        assert_eq!(
            normalize_args(vec!["-t=modified"], &cmd),
            vec![OsString::from("-t=modified")]
        );
        assert_eq!(
            normalize_args(vec!["-t", "foo.txt"], &cmd),
            vec![OsString::from("--sort=age"), OsString::from("foo.txt")]
        );
        assert_eq!(
            normalize_args(vec!["--", "-t"], &cmd),
            vec![OsString::from("--"), OsString::from("-t")]
        );
    }

    #[test]
    fn blocks_and_blocksize_flags_parsed_correctly() {
        assert!(mock_cli(vec!["-S"]).get_flag("blocksize"));
        assert!(mock_cli(vec!["--blocksize"]).get_flag("blocksize"));
        assert!(mock_cli(vec!["--blocks"]).get_flag("blocks"));
        assert!(!mock_cli(vec!["--blocks"]).get_flag("blocksize"));
        // Overrides: last flag wins
        let matches = mock_cli(vec!["--blocksize", "--blocks"]);
        assert!(matches.get_flag("blocks"));
        assert!(!matches.get_flag("blocksize"));
        let matches_rev = mock_cli(vec!["--blocks", "--blocksize"]);
        assert!(matches_rev.get_flag("blocksize"));
        assert!(!matches_rev.get_flag("blocks"));
    }

    /// Every flag whose value is optional has to be given that value with an
    /// equals sign, so that a bare flag can never swallow the path that
    /// follows it. `--icons`, `--hyperlink` and `--classify` were already
    /// covered; `--absolute`, `--color` and `--color-scale` were not, and
    /// rejected `lez --color *.md` outright.
    #[test]
    fn optional_value_flags_leave_the_following_path_alone() {
        for flag in [
            "--classify",
            "-F",
            "--icons",
            "--hyperlink",
            "--absolute",
            "--color",
            "--colour",
            "--color-scale",
            "--colour-scale",
        ] {
            let cli = mock_cli_try(vec![flag, "file1.txt", "file2.txt"])
                .unwrap_or_else(|e| panic!("{flag} rejected the paths that follow it: {e}"));
            assert_eq!(
                cli.get_many("FILE")
                    .unwrap_or_default()
                    .map(OsString::as_os_str)
                    .collect::<Vec<_>>(),
                ["file1.txt", "file2.txt"],
                "flag: {flag}"
            );
        }
    }

    /// The same holds when the flag is the only thing between the path and a
    /// layout flag, which is how `-T --absolute <path>` reaches the parser.
    #[test]
    fn optional_value_flags_leave_the_following_path_alone_in_a_tree() {
        let cli = mock_cli_try(vec!["-T", "--absolute", "/tmp/somewhere"])
            .expect("--absolute rejected the tree root that follows it");
        assert!(cli.get_flag("tree"));
        assert_eq!(
            cli.get_one::<Absolute>("absolute"),
            Some(&Absolute::On),
            "a bare --absolute keeps its default"
        );
        assert_eq!(
            cli.get_many("FILE")
                .unwrap_or_default()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["/tmp/somewhere"]
        );
    }

    #[test]
    fn optional_value_flags_still_read_an_attached_value() {
        assert_eq!(
            mock_cli(vec!["--color=never"]).get_one::<ShowWhen>("color"),
            Some(&ShowWhen::Never)
        );
        assert_eq!(
            mock_cli(vec!["--colour=always"]).get_one::<ShowWhen>("color"),
            Some(&ShowWhen::Always)
        );
        assert_eq!(
            mock_cli(vec!["--absolute=follow"]).get_one::<Absolute>("absolute"),
            Some(&Absolute::Follow)
        );
        assert_eq!(
            mock_cli(vec!["--color-scale=age,size"])
                .get_many::<ColorScaleArgs>("color-scale")
                .unwrap()
                .collect::<Vec<_>>(),
            [&ColorScaleArgs::Age, &ColorScaleArgs::Size]
        );
    }

    #[test]
    fn bare_optional_value_flags_fall_back_to_their_defaults() {
        assert_eq!(
            mock_cli(vec!["--color"]).get_one::<ShowWhen>("color"),
            Some(&ShowWhen::Auto)
        );
        assert_eq!(
            mock_cli(vec!["--absolute"]).get_one::<Absolute>("absolute"),
            Some(&Absolute::On)
        );
        assert_eq!(
            mock_cli(vec!["--color-scale"])
                .get_many::<ColorScaleArgs>("color-scale")
                .unwrap()
                .collect::<Vec<_>>(),
            [&ColorScaleArgs::All]
        );
    }

    /// A value given with a space is a path, exactly as it is for `ls
    /// --color always`. The flag falls back to its default and the word is
    /// listed, rather than the parser erroring out.
    #[test]
    fn a_spaced_value_is_treated_as_a_path() {
        let cli = mock_cli_try(vec!["--color", "always"])
            .expect("--color rejected a spaced value instead of treating it as a path");
        assert_eq!(
            cli.get_one::<ShowWhen>("color"),
            Some(&ShowWhen::Auto),
            "the flag keeps its default"
        );
        assert_eq!(
            cli.get_many("FILE")
                .unwrap_or_default()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["always"],
            "the word becomes a path"
        );
    }

    /// Building the command fits a small stack in a debug build. A Windows
    /// main thread has one mebibyte for everything lez does, and when every
    /// argument was added in one builder chain its frame alone took nearly
    /// all of it, so each new flag risked a stack overflow before a single
    /// option was read. A heading that outgrows this wants splitting.
    #[test]
    fn the_command_is_built_within_half_a_mebibyte_of_stack() {
        std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(get_command)
            .expect("spawn a thread")
            .join()
            .expect("build the command");
    }

    #[test]
    fn reciprocal_flags_overrides_with() {
        // --group-directories-first / --group-directories-last
        let cli1 = mock_cli(vec![
            "--group-directories-first",
            "--group-directories-last",
        ]);
        assert!(!cli1.get_flag("dirs-first"));
        assert!(cli1.get_flag("dirs-last"));

        let cli2 = mock_cli(vec![
            "--group-directories-last",
            "--group-directories-first",
        ]);
        assert!(cli2.get_flag("dirs-first"));
        assert!(!cli2.get_flag("dirs-last"));

        // --show-symlinks / --no-symlinks
        let cli3 = mock_cli(vec!["--show-symlinks", "--no-symlinks"]);
        assert!(!cli3.get_flag("show-symlinks"));
        assert!(cli3.get_flag("no-symlinks"));

        let cli4 = mock_cli(vec!["--no-symlinks", "--show-symlinks"]);
        assert!(cli4.get_flag("show-symlinks"));
        assert!(!cli4.get_flag("no-symlinks"));

        // --git / --no-git
        let cli5 = mock_cli(vec!["--git", "--no-git"]);
        assert!(!cli5.get_flag("git"));
        assert!(cli5.get_flag("no-git"));

        let cli6 = mock_cli(vec!["--no-git", "--git"]);
        assert!(cli6.get_flag("git"));
        assert!(!cli6.get_flag("no-git"));

        // --git-repos / --git-repos-no-status
        let cli7 = mock_cli(vec!["--git-repos", "--git-repos-no-status"]);
        assert!(!cli7.get_flag("git-repos"));
        assert!(cli7.get_flag("git-repos-no-status"));

        let cli8 = mock_cli(vec!["--git-repos-no-status", "--git-repos"]);
        assert!(cli8.get_flag("git-repos"));
        assert!(!cli8.get_flag("git-repos-no-status"));

        // --no-git / --git-repos
        let cli9 = mock_cli(vec!["--git-repos", "--no-git"]);
        assert!(!cli9.get_flag("git-repos"));
        assert!(cli9.get_flag("no-git"));

        let cli10 = mock_cli(vec!["--no-git", "--git-repos"]);
        assert!(cli10.get_flag("git-repos"));
        assert!(!cli10.get_flag("no-git"));

        // --quotes / --no-quotes
        let cli13 = mock_cli(vec!["--quotes=always", "--no-quotes"]);
        assert!(!cli13.contains_id("quotes"));
        assert!(cli13.get_flag("no-quotes"));

        let cli14 = mock_cli(vec!["--no-quotes", "--quotes=always"]);
        assert!(cli14.contains_id("quotes"));
        assert!(!cli14.get_flag("no-quotes"));

        // --git-ignore / --no-git
        let cli15 = mock_cli(vec!["--git-ignore", "--no-git"]);
        assert!(!cli15.get_flag("git-ignore"));
        assert!(cli15.get_flag("no-git"));

        let cli16 = mock_cli(vec!["--no-git", "--git-ignore"]);
        assert!(cli16.get_flag("git-ignore"));
        assert!(!cli16.get_flag("no-git"));
    }

    #[test]
    fn probe_empty_dirs_flag_requires_equals_and_defaults_to_always() {
        let bare = mock_cli(vec!["--probe-empty-dirs", "auto"]);
        assert_eq!(
            bare.get_one::<ShowWhen>("probe-empty-dirs"),
            Some(&ShowWhen::Always)
        );
        assert_eq!(
            bare.get_many("FILE")
                .unwrap()
                .map(OsString::as_os_str)
                .collect::<Vec<_>>(),
            ["auto"]
        );

        assert_eq!(
            mock_cli(vec!["--probe-empty-dirs=always"]).get_one::<ShowWhen>("probe-empty-dirs"),
            Some(&ShowWhen::Always)
        );
        assert_eq!(
            mock_cli(vec!["--probe-empty-dirs=auto"]).get_one::<ShowWhen>("probe-empty-dirs"),
            Some(&ShowWhen::Auto)
        );
        assert_eq!(
            mock_cli(vec!["--probe-empty-dirs=automatic"]).get_one::<ShowWhen>("probe-empty-dirs"),
            Some(&ShowWhen::Auto)
        );
        assert_eq!(
            mock_cli(vec!["--probe-empty-dirs=never"]).get_one::<ShowWhen>("probe-empty-dirs"),
            Some(&ShowWhen::Never)
        );
        assert_eq!(
            mock_cli(vec![
                "--probe-empty-dirs=always",
                "--probe-empty-dirs=never"
            ])
            .get_one::<ShowWhen>("probe-empty-dirs"),
            Some(&ShowWhen::Never)
        );
    }

    fn hints_for(raw: &[&str], with_binary_name: bool) -> HashMap<OsString, String> {
        let command = if with_binary_name {
            get_command()
        } else {
            get_command().no_binary_name(true)
        };
        let args = normalize_args(raw, &command);
        optional_value_hints(&args, &command)
    }

    #[test]
    fn optional_value_hints_cover_all_require_equals_flags_and_aliases() {
        let cases = [
            ("-F", "always"),
            ("--classify", "auto"),
            ("--classify", "automatic"),
            ("--color", "never"),
            ("--colour", "always"),
            ("--color-scale", "age"),
            ("--color-scale", "age,size"),
            ("--colour-scale", "size"),
            ("--icons", "always"),
            ("--hyperlink", "auto"),
            ("--quotes", "never"),
            ("--absolute", "on"),
            ("--absolute", "yes"),
            ("--absolute", "follow"),
            ("--code", "lines"),
            ("--code", "percent"),
            ("--code", "both"),
            ("--loc", "lines"),
            ("--loc", "percent"),
            ("--loc", "both"),
            ("--probe-empty-dirs", "always"),
            ("--probe-empty-dirs", "never"),
        ];

        for (flag, value) in cases {
            let hints = hints_for(&[flag, value], false);
            assert_eq!(
                hints.get(OsStr::new(value)).map(String::as_str),
                Some(
                    format!("optional values require '='; did you mean '{flag}={value}'?").as_str()
                ),
                "{flag} {value}"
            );
        }

        // Works with binary name at index 0 as invoked from `main`.
        let with_bin = hints_for(&["lez", "-lF", "always"], true);
        assert_eq!(
            with_bin.get(OsStr::new("always")).map(String::as_str),
            Some("optional values require '='; did you mean '-lF=always'?")
        );

        // Post-`normalize_args`, `-ltF` splits into `-l`, `--sort=age`, `-F`.
        let split = hints_for(&["lez", "-ltF", "always"], true);
        assert_eq!(
            split.get(OsStr::new("always")).map(String::as_str),
            Some("optional values require '='; did you mean '-F=always'?")
        );
    }

    #[test]
    fn optional_value_hints_skip_invalid_ambiguous_and_non_utf8_cases() {
        for args in [
            &["-F", "--", "always"][..],
            &["-F=auto", "always"],
            &["-F", "Always"],
            &["-F", ""],
            &["-F", "nonexistent"],
            &["--code", "always"],
            &["--color-scale", "always"],
            &["--color-scale", "age,"],
            &["--color-scale", ",size"],
            &["--color-scale", "age,,size"],
            &["--ignore-glob", "-F", "always"],
            &["-IF", "always"],
            &["-Fl", "always"],
            &["-l", "always"],
        ] {
            assert!(
                hints_for(args, false).is_empty(),
                "{args:?} should produce no hints"
            );
        }

        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let command = get_command().no_binary_name(true);
            let args = vec![OsString::from("-F"), OsString::from_vec(vec![0xff, 0xfe])];
            assert!(optional_value_hints(&args, &command).is_empty());
        }
    }
}
