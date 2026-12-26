// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
//! Parsing command-line strings into exa options.
//!
//! This module imports exa’s configuration types, such as `View` (the details
//! of displaying multiple files) and `DirAction` (what to do when encountering
//! a directory), and implements `deduce` methods on them so they can be
//! configured using command-line options.
//!
//!
//! ## Useless and overridden options
//!
//! Let’s say exa was invoked with just one argument: `exa --inode`. The
//! `--inode` option is used in the details view, where it adds the inode
//! column to the output. But because the details view is *only* activated with
//! the `--long` argument, adding `--inode` without it would not have any
//! effect.
//!
//! For a long time, exa’s philosophy was that the user should be warned
//! whenever they could be mistaken like this. If you tell exa to display the
//! inode, and it *doesn’t* display the inode, isn’t that more annoying than
//! having it throw an error back at you?
//!
//! However, this doesn’t take into account *configuration*. Say a user wants
//! to configure exa so that it lists inodes in the details view, but otherwise
//! functions normally. A common way to do this for command-line programs is to
//! define a shell alias that specifies the details they want to use every
//! time. For the inode column, the alias would be:
//!
//! `alias exa="exa --inode"`
//!
//! Using this alias means that although the inode column will be shown in the
//! details view, you’re now *only* allowed to use the details view, as any
//! other view type will result in an error. Oops!
//!
//! Another example is when an option is specified twice, such as `exa
//! --sort=Name --sort=size`. Did the user change their mind about sorting, and
//! accidentally specify the option twice?
//!
//! Again, exa rejected this case, throwing an error back to the user instead
//! of trying to guess how they want their output sorted. And again, this
//! doesn’t take into account aliases being used to set defaults. A user who
//! wants their files to be sorted case-insensitively may configure their shell
//! with the following:
//!
//! `alias exa="exa --sort=Name"`
//!
//! Just like the earlier example, the user now can’t use any other sort order,
//! because exa refuses to guess which one they meant. It’s *more* annoying to
//! have to go back and edit the command than if there were no error.
//!
//! Fortunately, there’s a heuristic for telling which options came from an
//! alias and which came from the actual command-line: aliased options are
//! nearer the beginning of the options array, and command-line options are
//! nearer the end. This means that after the options have been parsed, exa
//! needs to traverse them *backwards* to find the last-most-specified one.
//!
//! For example, invoking exa with `exa --sort=size` when that alias is present
//! would result in a full command-line of:
//!
//! `exa --sort=Name --sort=size`
//!
//! `--sort=size` should override `--sort=Name` because it’s closer to the end
//! of the arguments array. In fact, because there’s no way to tell where the
//! arguments came from — it’s just a heuristic — this will still work even
//! if no aliases are being used!
//!
//! Finally, this isn’t just useful when options could override each other.
//! Creating an alias `exal="exa --long --inode --header"` then invoking `exal
//! --grid --long` shouldn’t complain about `--long` being given twice when
//! it’s clear what the user wants.

use clap::ArgMatches;
use clap::parser::ValueSource;

use crate::fs::dir_action::DirAction;
use crate::fs::feature::git::GitEnv;
use crate::fs::filter::{FileFilter, GitIgnore};
use crate::options::stdin::FilesInput;
use crate::output::{Mode, View, details, grid_details, json};
use crate::theme::Options as ThemeOptions;

mod dir_action;
mod duration;
mod error;
mod file_name;
mod filter;
#[rustfmt::skip] // this module becomes unreadable with rustfmt
mod theme;
mod view;

pub use self::error::{NumberSource, OptionsError};

pub mod completions;
pub mod parser;

pub mod vars;
pub use self::vars::Vars;
pub mod config;
pub mod file_config;
pub mod stdin;
/// These **options** represent a parsed, error-checked versions of the
/// user’s command-line options.
#[derive(Debug)]
pub struct Options {
    /// The action to perform when encountering a directory rather than a
    /// regular file.
    pub dir_action: DirAction,

    /// How to sort and filter files before outputting them.
    pub filter: FileFilter,

    /// The user’s preference of view to use (lines, grid, details, or
    /// grid-details) along with the options on how to render file names.
    /// If the view requires the terminal to have a width, and there is no
    /// width, then the view will be downgraded.
    pub view: View,

    /// The options to make up the styles of the UI and file names.
    pub theme: ThemeOptions,

    /// Whether to read file names from stdin instead of the command-line
    pub stdin: FilesInput,

    /// Whether Git operations and ignore checks should be completely suppressed.
    pub no_git: bool,

    /// Caller-provided `GIT_DIR` / `GIT_WORK_TREE` overrides captured via `Vars`.
    pub git_env: GitEnv,

    /// First non-empty entry of `LC_ALL`, `LC_TIME`, and `LANG` captured via `Vars`.
    pub time_locale_env: Option<String>,
}

impl Options {
    /// Whether the View specified in this set of options includes a Git
    /// status column. It’s only worth trying to discover a repository if the
    /// results will end up being displayed.
    #[must_use]
    pub fn should_scan_for_git(&self) -> bool {
        if self.filter.git_ignore == GitIgnore::CheckAndIgnore {
            return true;
        }
        if self.filter.ignore_submodule_contents {
            return true;
        }

        match self.view.mode {
            Mode::Details(details::Options {
                table: Some(ref table),
                ..
            })
            | Mode::GridDetails(grid_details::Options {
                details:
                    details::Options {
                        table: Some(ref table),
                        ..
                    },
                ..
            })
            | Mode::Json(json::Options {
                details:
                    Some(details::Options {
                        table: Some(ref table),
                        ..
                    }),
                ..
            }) => table.columns.git,
            _ => false,
        }
    }

    /// Determines the complete set of options based on the given command-line
    /// arguments, after they’ve been parsed, loading any configuration file.
    pub fn deduce<V: Vars>(matches: &ArgMatches, vars: &V) -> Result<Self, OptionsError> {
        let custom_config = matches
            .get_one::<std::path::PathBuf>("config")
            .map(|p| p.as_path());
        let no_config = matches.get_flag("no-config");
        let config = file_config::FileConfig::load_merged(custom_config, no_config, vars, None);
        Self::deduce_with_config(matches, vars, &config)
    }

    /// Determines the complete set of options with an explicitly loaded `FileConfig`.
    pub fn deduce_with_config<V: Vars>(
        matches: &ArgMatches,
        vars: &V,
        config: &file_config::FileConfig,
    ) -> Result<Self, OptionsError> {
        if cfg!(not(feature = "git")) && (matches.get_flag("git") || matches.get_flag("git-ignore"))
        {
            return Err(OptionsError::Unsupported(String::from(
                "Options --git and --git-ignore can't be used because `git` feature was disabled in this build of lez",
            )));
        }
        let strict = vars
            .get(vars::LEZ_STRICT)
            .or_else(|| vars.get_with_fallback(vars::EZA_STRICT, vars::EXA_STRICT))
            .is_some();

        let mut view = View::deduce(matches, vars, strict, config)?;
        let dir_action = DirAction::deduce(
            matches,
            matches!(view.mode, Mode::Details(_) | Mode::Json(_)),
            strict,
            config,
        )?;
        let filter = FileFilter::deduce(matches, strict, vars, config)?;

        // A directory's total size is a walk of everything under it, so it
        // is taken only where it shows: in a size column, or in the order a
        // size sort gives.
        if view.total_size && !view.mode.shows_sizes() && !filter.sort_field.compares_sizes() {
            if strict
                && !matches!(view.mode, Mode::Json(_) | Mode::Code(_))
                && matches.value_source("total-size") == Some(ValueSource::CommandLine)
            {
                return Err(OptionsError::Useless("total-size", false, "long"));
            }
            view.total_size = false;
        }
        let mut theme = ThemeOptions::deduce(matches, vars, config)?;
        if matches!(view.mode, Mode::Zero) {
            theme.use_colours = crate::theme::UseColours::Never;
        }
        let stdin = FilesInput::deduce(matches, vars);
        let no_git = matches.get_flag("no-git")
            || vars
                .get(vars::LEZ_OVERRIDE_GIT)
                .or_else(|| vars.get_with_fallback(vars::EZA_OVERRIDE_GIT, vars::EXA_OVERRIDE_GIT))
                .is_some();
        let git_env = GitEnv {
            git_dir: vars.get(vars::GIT_DIR).map(std::path::PathBuf::from),
            git_work_tree: vars.get(vars::GIT_WORK_TREE).map(std::path::PathBuf::from),
        };
        let time_locale_env = [vars::LC_ALL, vars::LC_TIME, vars::LANG]
            .into_iter()
            .find_map(|name| vars.get(name).filter(|value| !value.is_empty()))
            .map(|value| value.to_string_lossy().into_owned());

        Ok(Self {
            dir_action,
            filter,
            view,
            theme,
            stdin,
            no_git,
            git_env,
            time_locale_env,
        })
    }
}

#[cfg(test)]
mod test {
    use std::ffi::OsString;

    use super::*;
    use crate::options::file_config::FileConfig;
    use crate::options::parser::test::mock_cli;
    use crate::options::vars::test::MockVars;

    /// Whether the deduced view takes directories' total sizes.
    fn total_size(args: &[&str], strict: bool, config: &FileConfig) -> Result<bool, OptionsError> {
        let vars = MockVars {
            strict: OsString::from(if strict { "1" } else { "" }),
            ..MockVars::default()
        };
        Options::deduce_with_config(&mock_cli(args.to_vec()), &vars, config)
            .map(|options| options.view.total_size)
    }

    /// A total size is a walk of the whole directory, so it is taken only
    /// for a size column or a size sort.
    #[test]
    fn total_sizes_are_taken_only_where_they_show() {
        let none = FileConfig::default();
        for args in [
            &["--total-size", "-l"][..],
            &["--total-size", "-l", "--grid"],
            &["--total-size", "-l", "-T"],
            &["--total-size", "--json", "-l"],
            &["--total-size", "-s", "size"],
            &["--total-size", "-s", "size", "-T"],
            &["--total-size", "-s", "size", "--json"],
            #[cfg(unix)]
            &["--total-size", "-s", "blocksize", "-1"],
        ] {
            assert_eq!(total_size(args, false, &none), Ok(true), "{args:?}");
        }
        for args in [
            &["--total-size"][..],
            &["--total-size", "-1"],
            &["--total-size", "--grid"],
            &["--total-size", "-T"],
            &["--total-size", "--json"],
            &["--total-size", "-s", "name", "-1"],
            &["--total-size", "--code"],
            &["-l"],
        ] {
            assert_eq!(total_size(args, false, &none), Ok(false), "{args:?}");
        }

        let mut config = FileConfig::default();
        config.display.total_size = Some(true);
        assert_eq!(total_size(&["-l"], false, &config), Ok(true));
        assert_eq!(total_size(&[], false, &config), Ok(false));
        assert_eq!(total_size(&["-1"], false, &config), Ok(false));
    }

    /// Strict mode refuses `--total-size` where it has no effect, and takes
    /// it beside a size sort, whose order it changes.
    #[test]
    fn strict_mode_takes_total_size_beside_a_size_sort() {
        let none = FileConfig::default();
        let useless = Err(OptionsError::Useless("total-size", false, "long"));
        assert_eq!(total_size(&["--total-size"], true, &none), useless);
        assert_eq!(total_size(&["--total-size", "-1"], true, &none), useless);
        assert_eq!(total_size(&["--total-size", "-T"], true, &none), useless);
        assert_eq!(
            total_size(&["--total-size", "-s", "size"], true, &none),
            Ok(true)
        );
        assert_eq!(total_size(&["--total-size", "-l"], true, &none), Ok(true));

        // A configured total size is the user's standing choice, not a flag
        // given for this run, so strict mode does not hold it against them.
        let mut config = FileConfig::default();
        config.display.total_size = Some(true);
        assert_eq!(total_size(&["-1"], true, &config), Ok(false));
    }

    #[test]
    fn time_locale_env_follows_lc_all_lc_time_lang_precedence() {
        let deduce = |pairs: &[(&'static str, &str)]| {
            let mut vars = MockVars::default();
            for &(key, value) in pairs {
                vars.set(key, &OsString::from(value));
            }
            Options::deduce_with_config(&mock_cli(vec!["-l"]), &vars, &FileConfig::default())
                .expect("deduce options")
                .time_locale_env
        };

        assert_eq!(deduce(&[]), None);
        assert_eq!(
            deduce(&[
                (vars::LC_ALL, "fr_FR.UTF-8"),
                (vars::LC_TIME, "de_DE.UTF-8"),
                (vars::LANG, "ja_JP.UTF-8"),
            ]),
            Some("fr_FR.UTF-8".to_owned())
        );
        assert_eq!(
            deduce(&[
                (vars::LC_ALL, ""),
                (vars::LC_TIME, "de_DE.UTF-8"),
                (vars::LANG, "ja_JP.UTF-8"),
            ]),
            Some("de_DE.UTF-8".to_owned())
        );
        assert_eq!(
            deduce(&[
                (vars::LC_ALL, ""),
                (vars::LC_TIME, ""),
                (vars::LANG, "ja_JP.UTF-8"),
            ]),
            Some("ja_JP.UTF-8".to_owned())
        );
        assert_eq!(
            deduce(&[(vars::LC_ALL, "C"), (vars::LC_TIME, "fr_FR.UTF-8")]),
            Some("C".to_owned())
        );
    }
}
