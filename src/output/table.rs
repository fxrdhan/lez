// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use std::cmp::max;
use std::ops::Deref;
use std::sync::OnceLock;

use jiff::Timestamp;

use log::debug;

#[cfg(unix)]
use crate::fs::accounts::ConcurrentUsersCache;
use crate::fs::feature::git::GitCache;
use crate::fs::feature::xattr::ExtendedHints;
use crate::fs::{File, fields as f};
use crate::loc::{CodeContent, LocCounts};
use crate::output::cell::TextCell;
use crate::output::color_scale::ColorScaleInformation;
use crate::output::loc_adapter;
#[cfg(unix)]
use crate::output::render::{GroupRender, OctalPermissionsRender, UserRender};
use crate::output::render::{LanguageRender, LocRender, PermissionsPlusRender, TimeRender};
use crate::output::time::{TimeContext, TimeFormat};
use crate::theme::Theme;

/// Mode for displaying allocated size: either formatted bytes or raw block count.
#[derive(PartialEq, Eq, Debug, Copy, Clone, Default)]
pub enum AllocatedSizeMode {
    #[default]
    Bytes,
    Blocks,
}

/// Options for displaying a table.
#[derive(PartialEq, Eq, Debug)]
pub struct Options {
    pub size_format: SizeFormat,
    pub size_digits: u8,
    pub percent_digits: u8,
    pub time_format: TimeFormat,
    pub user_format: UserFormat,
    pub group_format: GroupFormat,
    /// The most columns a user or group name takes before it is cut.
    pub owner_width: Option<usize>,
    pub flags_format: FlagsFormat,
    pub allocated_size_mode: AllocatedSizeMode,
    pub columns: Columns,
    pub use_utc: bool,
    pub spaces: usize,
}

/// Extra columns to display in the table.
#[allow(clippy::struct_excessive_bools)]
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub struct Columns {
    /// At least one of these timestamps will be shown.
    pub time_types: TimeTypes,

    // The rest are just on/off
    pub inode: bool,
    pub links: bool,
    pub blocksize: bool,
    pub group: bool,
    pub git: bool,
    pub git_glyphs: bool,
    pub subdir_git_repos: bool,
    pub subdir_git_repos_no_stat: bool,
    pub octal: bool,
    pub security_context: bool,
    pub file_flags: bool,

    // Defaults to true:
    pub permissions: bool,
    pub filesize: bool,
    pub user: bool,
    pub language: bool,

    /// If set, add a language column and a lines-of-code column (in the
    /// requested style) to the long view.
    pub loc: Option<CodeContent>,
}

impl Columns {
    #[must_use]
    pub fn collect(
        &self,
        actually_enable_git: bool,
        git_repos: bool,
        _allocated_size_mode: AllocatedSizeMode,
    ) -> Vec<Column> {
        let mut columns = Vec::with_capacity(4);

        if self.inode {
            #[cfg(unix)]
            columns.push(Column::Inode);
        }

        if self.octal {
            #[cfg(unix)]
            columns.push(Column::Octal);
        }

        if self.permissions {
            columns.push(Column::Permissions);
        }

        if self.links {
            #[cfg(unix)]
            columns.push(Column::HardLinks);
        }

        if self.filesize {
            columns.push(Column::FileSize);
        }

        if let Some(content) = self.loc {
            if self.language {
                columns.push(Column::Language);
            }
            match content {
                CodeContent::Lines => columns.push(Column::Loc(CodeContent::Lines)),
                CodeContent::Percent => columns.push(Column::Loc(CodeContent::Percent)),
                CodeContent::Both => {
                    columns.push(Column::Loc(CodeContent::Lines));
                    columns.push(Column::Loc(CodeContent::Percent));
                }
            }
        }

        if self.blocksize {
            #[cfg(unix)]
            match _allocated_size_mode {
                AllocatedSizeMode::Bytes => columns.push(Column::Blocksize),
                AllocatedSizeMode::Blocks => columns.push(Column::Blocks),
            }
        }

        if self.user {
            #[cfg(unix)]
            columns.push(Column::User);
        }

        if self.group {
            #[cfg(unix)]
            columns.push(Column::Group);
        }

        if self.file_flags {
            columns.push(Column::FileFlags);
        }

        if self.security_context {
            columns.push(Column::SecurityContext);
        }

        if self.time_types.modified {
            columns.push(Column::Timestamp(TimeType::Modified));
        }

        if self.time_types.changed {
            columns.push(Column::Timestamp(TimeType::Changed));
        }

        if self.time_types.created {
            columns.push(Column::Timestamp(TimeType::Created));
        }

        if self.time_types.accessed {
            columns.push(Column::Timestamp(TimeType::Accessed));
        }

        if self.git && actually_enable_git {
            columns.push(Column::GitStatus);
        }

        if self.subdir_git_repos && git_repos {
            columns.push(Column::SubdirGitRepo(true));
        }

        if self.subdir_git_repos_no_stat && git_repos {
            columns.push(Column::SubdirGitRepo(false));
        }

        columns
    }
}

/// A table contains these.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum Column {
    Permissions,
    FileSize,
    Language,
    Loc(CodeContent),
    Timestamp(TimeType),
    #[cfg(unix)]
    Blocksize,
    #[cfg(unix)]
    Blocks,
    #[cfg(unix)]
    User,
    #[cfg(unix)]
    Group,
    #[cfg(unix)]
    HardLinks,
    #[cfg(unix)]
    Inode,
    GitStatus,
    SubdirGitRepo(bool),
    #[cfg(unix)]
    Octal,
    SecurityContext,
    FileFlags,
}

/// Each column can pick its own **Alignment**. Usually, numbers are
/// right-aligned, and text is left-aligned.
#[derive(Copy, Clone)]
pub enum Alignment {
    Left,
    Right,
}

impl Column {
    /// Get the alignment this column should use.
    #[cfg(unix)]
    #[must_use]
    pub fn alignment(self) -> Alignment {
        #[allow(clippy::wildcard_in_or_patterns)]
        match self {
            Self::FileSize
            | Self::HardLinks
            | Self::Inode
            | Self::Blocksize
            | Self::Blocks
            | Self::GitStatus
            | Self::Loc(_) => Alignment::Right,
            Self::Timestamp(_) | _ => Alignment::Left,
        }
    }

    #[cfg(windows)]
    pub fn alignment(self) -> Alignment {
        match self {
            Self::FileSize | Self::GitStatus | Self::Loc(_) => Alignment::Right,
            _ => Alignment::Left,
        }
    }

    /// Get the text that should be printed at the top, when the user elects
    /// to have a header row printed.
    #[must_use]
    pub fn header(self) -> &'static str {
        match self {
            #[cfg(unix)]
            Self::Permissions => "Permissions",
            #[cfg(windows)]
            Self::Permissions => "Mode",
            Self::FileSize => "Size",
            Self::Language => "Language",
            Self::Loc(CodeContent::Percent) => "Code %",
            Self::Loc(_) => "Code",
            Self::Timestamp(t) => t.header(),
            #[cfg(unix)]
            Self::Blocksize => "Blocksize",
            #[cfg(unix)]
            Self::Blocks => "Blocks",
            #[cfg(unix)]
            Self::User => "User",
            #[cfg(unix)]
            Self::Group => "Group",
            #[cfg(unix)]
            Self::HardLinks => "Links",
            #[cfg(unix)]
            Self::Inode => "inode",
            Self::GitStatus => "Git",
            Self::SubdirGitRepo(_) => "Git Repo",
            #[cfg(unix)]
            Self::Octal => "Octal",
            Self::SecurityContext => "Security Context",
            Self::FileFlags => "Flags",
        }
    }
}

/// Formatting options for file sizes.
#[allow(clippy::enum_variant_names)]
#[derive(PartialEq, Eq, Debug, Default, Copy, Clone)]
pub enum SizeFormat {
    /// Format the file size using **decimal** prefixes, such as “kilo”,
    /// “mega”, or “giga”.
    #[default]
    DecimalBytes,

    /// Format the file size using **binary** prefixes, such as “kibi”,
    /// “mebi”, or “gibi”.
    BinaryBytes,

    /// Do no formatting and just display the size as a number of bytes.
    JustBytes,
}

/// Formatting options for user and group.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum UserFormat {
    /// The UID / GID
    Numeric,
    /// Show the name
    Name,
}

/// Formatting options for group only.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum GroupFormat {
    /// Numeric or text value
    Regular,
    /// Show ":" if user-group value is the same
    Smart,
}

/// The types of a file’s time fields. These three fields are standard
/// across most (all?) operating systems.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum TimeType {
    /// The file’s modified time (`st_mtime`).
    Modified,

    /// The file’s changed time (`st_ctime`)
    Changed,

    /// The file’s accessed time (`st_atime`).
    Accessed,

    /// The file’s creation time (`btime` or `birthtime`).
    Created,
}

impl TimeType {
    /// Returns the text to use for a column’s heading in the columns output.
    #[must_use]
    pub fn header(self) -> &'static str {
        match self {
            Self::Modified => "Date Modified",
            Self::Changed => "Date Changed",
            Self::Accessed => "Date Accessed",
            Self::Created => "Date Created",
        }
    }

    /// Returns the corresponding time from [File]
    pub fn get_corresponding_time(self, file: &File<'_>) -> Option<Timestamp> {
        match self {
            TimeType::Modified => file.modified_time(),
            TimeType::Changed => file.changed_time(),
            TimeType::Accessed => file.accessed_time(),
            TimeType::Created => file.created_time(),
        }
    }
}

/// How display file flags.
#[derive(PartialEq, Eq, Debug, Default, Copy, Clone)]
pub enum FlagsFormat {
    /// Display flags as hyphen/comma separated descriptions
    #[default]
    Long,
    /// Display flags as single character abbreviations
    Short,
}

/// Fields for which of a file’s time fields should be displayed in the
/// columns output.
///
/// There should always be at least one of these — there’s no way to disable
/// the time columns entirely (yet).
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
#[rustfmt::skip]
#[allow(clippy::struct_excessive_bools)]
pub struct TimeTypes {
    pub modified: bool,
    pub changed:  bool,
    pub accessed: bool,
    pub created:  bool,
}

impl Default for TimeTypes {
    /// By default, display just the ‘modified’ time. This is the most
    /// common option, which is why it has this shorthand.
    fn default() -> Self {
        Self {
            modified: true,
            changed: false,
            accessed: false,
            created: false,
        }
    }
}

/// The **environment** struct contains runtime context that varies across
/// invocations (locale number formatting, timezone/clock, and Unix user/group
/// lookup cache).
///
/// Production code constructs this once via [`Environment::load_all`]; unit
/// tests can inject deterministic values via [`Environment::for_tests`].
pub struct Environment {
    /// Localisation rules for formatting numbers.
    pub numeric: locale::Numeric,

    /// Optional time locale override (`LC_ALL`, `LC_TIME`, or `LANG`).
    time_locale_env: Option<String>,

    /// Timezone, reference year/clock, and time locale, read from the host
    /// the first time [`Environment::time`] is called. Finding the local
    /// zone’s name makes `jiff` walk every directory of the zoneinfo
    /// database, which a listing that shows no time has no use for.
    time: OnceLock<TimeContext>,

    /// Mapping cache of user IDs to usernames.
    #[cfg(unix)]
    pub users: ConcurrentUsersCache,
}

impl Environment {
    #[cfg(unix)]
    #[must_use]
    pub fn users(&self) -> &ConcurrentUsersCache {
        &self.users
    }

    /// Loads the number locale and an empty user cache from the host OS.
    /// The timezone, clock and time locale wait for [`Self::time`].
    #[must_use]
    pub fn load_all() -> Self {
        Self::load_with_time_locale(None)
    }

    /// Loads the number locale and an empty user cache from the host OS,
    /// storing `time_locale_env` for lazy [`Self::time`] initialization.
    #[must_use]
    pub fn load_with_time_locale(time_locale_env: Option<String>) -> Self {
        let numeric = crate::output::numbers::user_numeric();

        #[cfg(unix)]
        let users = ConcurrentUsersCache::new();

        Self {
            numeric,
            time_locale_env,
            time: OnceLock::new(),
            #[cfg(unix)]
            users,
        }
    }

    /// The timezone, reference year and time locale, read from the host on
    /// the first call unless a test supplied them.
    #[must_use]
    pub fn time(&self) -> &TimeContext {
        self.time
            .get_or_init(|| TimeContext::from_system_with_locale(self.time_locale_env.as_deref()))
    }

    /// Constructs an isolated environment with explicit numeric formatting and
    /// time context for deterministic unit tests.
    #[must_use]
    pub fn for_tests(numeric: locale::Numeric, time: TimeContext) -> Self {
        #[cfg(unix)]
        let users = ConcurrentUsersCache::new();

        Self {
            numeric,
            time_locale_env: None,
            time: OnceLock::from(time),
            #[cfg(unix)]
            users,
        }
    }
}

pub struct Table<'a> {
    columns: Vec<Column>,
    theme: &'a Theme,
    env: &'a Environment,
    widths: TableWidths,
    time_format: TimeFormat,
    size_format: SizeFormat,
    size_digits: u8,
    #[cfg(unix)]
    user_format: UserFormat,
    #[cfg(unix)]
    group_format: GroupFormat,
    #[cfg(unix)]
    owner_width: Option<usize>,
    flags_format: FlagsFormat,
    git: Option<&'a GitCache>,
    git_glyphs: bool,
    use_utc: bool,

    /// The grand total of code lines used as the denominator for `--loc`
    /// percentage columns. `None` until computed by the details renderer.
    loc_total: Option<usize>,
    percent_digits: u8,
    spaces: usize,
}

#[derive(Clone)]
pub struct Row {
    cells: Vec<TextCell>,
}

impl<'a> Table<'a> {
    #[must_use]
    pub fn new(
        options: &'a Options,
        git: Option<&'a GitCache>,
        theme: &'a Theme,
        git_repos: bool,
        env: &'a Environment,
    ) -> Table<'a> {
        let columns =
            options
                .columns
                .collect(git.is_some(), git_repos, options.allocated_size_mode);
        let widths = TableWidths::zero(columns.len());

        debug!("Creating table with columns: {columns:?}");

        Table {
            theme,
            widths,
            columns,
            git,
            git_glyphs: options.columns.git_glyphs,
            env,
            time_format: options.time_format.clone(),
            size_format: options.size_format,
            size_digits: options.size_digits,
            percent_digits: options.percent_digits,
            #[cfg(unix)]
            user_format: options.user_format,
            #[cfg(unix)]
            group_format: options.group_format,
            #[cfg(unix)]
            owner_width: options.owner_width,
            flags_format: options.flags_format,
            use_utc: options.use_utc,
            loc_total: None,
            spaces: options.spaces,
        }
    }

    /// Set the grand total of code lines, the denominator for `--loc`
    /// percentage columns.
    pub fn set_loc_total(&mut self, total: Option<usize>) {
        self.loc_total = total;
    }

    #[must_use]
    #[allow(dead_code)]
    pub fn widths(&self) -> &TableWidths {
        &self.widths
    }

    #[must_use]
    pub fn total_width(&self) -> usize {
        self.widths.total(self.spaces)
    }

    #[must_use]
    pub fn header_row(&self) -> Row {
        let cells = self
            .columns
            .iter()
            .map(|c| TextCell::paint_str(self.theme.ui.header.unwrap_or_default(), c.header()))
            .collect();

        Row { cells }
    }

    pub fn row_for_file(
        &self,
        file: &File<'_>,
        hints: ExtendedHints,
        color_scale_info: Option<ColorScaleInformation>,
    ) -> Row {
        let mut cached_loc: Option<Option<LocCounts>> = None;

        let cells = self
            .columns
            .iter()
            .map(|&c| self.display(file, c, hints, color_scale_info, &mut cached_loc))
            .collect();

        Row { cells }
    }

    pub fn add_widths(&mut self, row: &Row) {
        self.widths.add_widths(row);
    }

    #[cfg(unix)]
    fn octal_permissions(&self, file: &File<'_>) -> Option<f::OctalPermissions> {
        file.permissions()
            .map(|p| f::OctalPermissions { permissions: p })
    }

    fn display(
        &self,
        file: &File<'_>,
        column: Column,
        hints: ExtendedHints,
        color_scale_info: Option<ColorScaleInformation>,
        cached_loc: &mut Option<Option<LocCounts>>,
    ) -> TextCell {
        match column {
            Column::Permissions => file.permissions_plus(hints).render(self.theme),
            Column::FileSize => file.size().render(
                self.theme,
                self.size_format,
                self.size_digits,
                &self.env.numeric,
                color_scale_info,
            ),
            Column::Language => {
                loc_adapter::file_language(file).render(self.theme.ui.date.unwrap_or_default())
            }
            Column::Loc(content) => {
                let loc = *cached_loc.get_or_insert_with(|| loc_adapter::file_loc(file));
                loc.render(
                    self.theme
                        .ui
                        .size
                        .unwrap_or_default()
                        .number_byte
                        .unwrap_or_default(),
                    self.theme.ui.punctuation.unwrap_or_default(),
                    content,
                    self.loc_total,
                    &self.env.numeric,
                    self.percent_digits,
                )
            }
            #[cfg(unix)]
            Column::HardLinks => file.links().render(self.theme, &self.env.numeric),
            #[cfg(unix)]
            Column::Inode => file.inode().render(self.theme.ui.inode.unwrap_or_default()),
            #[cfg(unix)]
            Column::Blocksize => file.blocksize().render(
                self.theme,
                AllocatedSizeMode::Bytes,
                self.size_format,
                self.size_digits,
                &self.env.numeric,
            ),
            #[cfg(unix)]
            Column::Blocks => file.blocksize().render(
                self.theme,
                AllocatedSizeMode::Blocks,
                self.size_format,
                self.size_digits,
                &self.env.numeric,
            ),
            #[cfg(unix)]
            Column::User => file.user().render_within(
                self.theme,
                self.env.users(),
                self.user_format,
                self.owner_width,
            ),
            #[cfg(unix)]
            Column::Group => file.group().render_within(
                self.theme,
                self.env.users(),
                self.user_format,
                self.group_format,
                file.user(),
                self.owner_width,
            ),
            Column::SecurityContext => file.security_context().render(self.theme),
            Column::FileFlags => file
                .flags()
                .render(self.theme.ui.flags.unwrap_or_default(), self.flags_format),
            Column::GitStatus => self.git_status(file).render(self.theme, self.git_glyphs),
            Column::SubdirGitRepo(status) => self.subdir_git_repo(file, status).render(self.theme),
            #[cfg(unix)]
            Column::Octal => self
                .octal_permissions(file)
                .render(self.theme.ui.octal.unwrap_or_default()),

            Column::Timestamp(time_type) => time_type.get_corresponding_time(file).render(
                if let Some(csi) = color_scale_info
                    && csi.options.age
                {
                    csi.apply_time_scale(self.theme.ui.date.unwrap_or_default(), file, time_type)
                } else {
                    self.theme.ui.date.unwrap_or_default()
                },
                &self.time_format,
                self.use_utc,
                self.env.time(),
            ),
        }
    }

    fn git_status(&self, file: &File<'_>) -> f::Git {
        debug!("Getting Git status for file {:?}", file.path);

        self.git
            .map(|g| g.get(&file.path, file.is_directory()))
            .unwrap_or_default()
    }

    fn subdir_git_repo(&self, file: &File<'_>, status: bool) -> f::SubdirGitRepo {
        debug!("Getting subdir repo status for path {:?}", file.path);

        if file.is_directory() && !file.is_git_dir() && !file.is_dataless() {
            return f::SubdirGitRepo::from_path(&file.path, status);
        }
        f::SubdirGitRepo::default()
    }

    #[must_use]
    pub fn render(&self, row: Row) -> TextCell {
        let mut cell = TextCell::default();

        let iter = row.cells.into_iter().zip(self.widths.iter()).enumerate();

        for (n, (this_cell, width)) in iter {
            let padding = width - *this_cell.width;

            match self.columns[n].alignment() {
                Alignment::Left => {
                    cell.append(this_cell);
                    cell.add_spaces(padding);
                }
                Alignment::Right => {
                    cell.add_spaces(padding);
                    cell.append(this_cell);
                }
            }

            cell.add_spaces(self.spaces);
        }

        cell
    }
}

pub struct TableWidths(Vec<usize>);

impl Deref for TableWidths {
    type Target = [usize];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl TableWidths {
    #[must_use]
    pub fn zero(count: usize) -> Self {
        Self(vec![0; count])
    }

    pub fn add_widths(&mut self, row: &Row) {
        for (old_width, cell) in self.0.iter_mut().zip(row.cells.iter()) {
            *old_width = max(*old_width, *cell.width);
        }
    }

    #[must_use]
    pub fn total(&self, spaces: usize) -> usize {
        let sum: usize = self.0.iter().sum();
        self.0
            .len()
            .checked_mul(spaces)
            .and_then(|total_spaces| total_spaces.checked_add(sum))
            .unwrap_or(usize::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Definitions, Options as ThemeOptions, UseColours};
    use std::fs;

    #[test]
    fn the_host_time_context_waits_for_its_first_use() {
        let env = Environment::load_all();
        assert!(env.time.get().is_none());

        let first: *const TimeContext = env.time();
        assert!(env.time.get().is_some());
        assert!(std::ptr::eq(first, env.time()));
    }

    #[test]
    fn a_test_time_context_is_used_as_given() {
        let now: jiff::Timestamp = "2026-06-15T12:00:00Z".parse().unwrap();
        let env = Environment::for_tests(locale::Numeric::english(), TimeContext::utc_fixed(now));
        assert_eq!(env.time().zone(), &jiff::tz::TimeZone::UTC);
    }

    fn plain_theme() -> Theme {
        ThemeOptions {
            use_colours: UseColours::Never,
            colour_scale: crate::output::color_scale::ColorScaleOptions::default(),
            definitions: Definitions::default(),
            theme_config: None,
        }
        .to_theme(false)
    }

    fn test_env(numeric: locale::Numeric) -> Environment {
        let fixed_now: Timestamp = "2026-06-15T12:00:00Z".parse().unwrap();
        Environment::for_tests(numeric, TimeContext::utc_fixed(fixed_now))
    }

    fn minimal_columns() -> Columns {
        Columns {
            time_types: TimeTypes {
                modified: false,
                changed: false,
                accessed: false,
                created: false,
            },
            inode: false,
            links: false,
            blocksize: false,
            group: false,
            git: false,
            git_glyphs: false,
            subdir_git_repos: false,
            subdir_git_repos_no_stat: false,
            octal: false,
            security_context: false,
            file_flags: false,
            permissions: false,
            filesize: true,
            user: false,
            language: false,
            loc: None,
        }
    }

    fn table_options(columns: Columns) -> Options {
        Options {
            size_format: SizeFormat::JustBytes,
            size_digits: 0,
            percent_digits: 1,
            time_format: TimeFormat::LongISO,
            user_format: UserFormat::Numeric,
            group_format: GroupFormat::Regular,
            owner_width: None,
            flags_format: FlagsFormat::Short,
            allocated_size_mode: AllocatedSizeMode::Bytes,
            columns,
            use_utc: true,
            spaces: 2,
        }
    }

    #[test]
    fn header_and_row_alignment_use_injected_environment() {
        let dir = tempfile::Builder::new()
            .prefix("lez_table_unit_")
            .tempdir()
            .unwrap();
        let small_path = dir.path().join("small.txt");
        let big_path = dir.path().join("big.txt");
        fs::write(&small_path, vec![b'a'; 5]).unwrap();
        fs::write(&big_path, vec![b'b'; 1234]).unwrap();

        let small = File::from_args(small_path, None, None, false, false, false, None);
        let big = File::from_args(big_path, None, None, false, false, false, None);

        let mut cols = minimal_columns();
        cols.time_types.modified = true;
        let opts = table_options(cols);
        let theme = plain_theme();
        let env = test_env(locale::Numeric::english());
        let mut table = Table::new(&opts, None, &theme, false, &env);

        let header = table.header_row();
        let row_small = table.row_for_file(&small, ExtendedHints::default(), None);
        let row_big = table.row_for_file(&big, ExtendedHints::default(), None);
        table.add_widths(&header);
        table.add_widths(&row_small);
        table.add_widths(&row_big);

        let rendered_header = table.render(header).strings().to_string();
        let rendered_small = table.render(row_small).strings().to_string();
        let rendered_big = table.render(row_big).strings().to_string();

        assert!(rendered_header.starts_with(" Size  Date Modified"));
        assert!(
            rendered_small.starts_with("    5  "),
            "small size should be right-aligned to widest value (1,234): {rendered_small:?}"
        );
        assert!(
            rendered_big.starts_with("1,234  "),
            "big size should use injected English grouping: {rendered_big:?}"
        );
    }

    #[test]
    fn custom_numeric_separator_flows_through_injected_environment() {
        let dir = tempfile::Builder::new()
            .prefix("lez_table_locale_")
            .tempdir()
            .unwrap();
        let path = dir.path().join("data.bin");
        fs::write(&path, vec![0u8; 1500]).unwrap();
        let file = File::from_args(path, None, None, false, false, false, None);

        let opts = table_options(minimal_columns());
        let theme = plain_theme();
        let german = locale::Numeric {
            decimal_sep: ",".into(),
            thousands_sep: ".".into(),
        };
        let env = test_env(german);
        let mut table = Table::new(&opts, None, &theme, false, &env);

        let row = table.row_for_file(&file, ExtendedHints::default(), None);
        table.add_widths(&row);
        assert_eq!(table.render(row).strings().to_string(), "1.500  ");
    }

    #[test]
    fn loc_both_computes_lines_and_percentage_from_injected_denominator() {
        let dir = tempfile::Builder::new()
            .prefix("lez_table_loc_")
            .tempdir()
            .unwrap();
        let rs_path = dir.path().join("sample.rs");
        fs::write(&rs_path, "fn main() {}\n// a comment\nlet x = 1;\n").unwrap();
        let file = File::from_args(rs_path, None, None, false, false, false, None);

        let mut cols = minimal_columns();
        cols.filesize = false;
        cols.language = true;
        cols.loc = Some(CodeContent::Both);
        let opts = table_options(cols);
        let theme = plain_theme();
        let env = test_env(locale::Numeric::english());
        let mut table = Table::new(&opts, None, &theme, false, &env);
        table.set_loc_total(Some(4));

        let header = table.header_row();
        let row = table.row_for_file(&file, ExtendedHints::default(), None);
        table.add_widths(&header);
        table.add_widths(&row);

        let rendered_header = table.render(header).strings().to_string();
        let rendered_row = table.render(row).strings().to_string();
        assert!(rendered_header.contains("Language"));
        assert!(rendered_header.contains("Code"));
        assert!(rendered_header.contains("Code %"));
        assert!(rendered_row.contains("Rust"), "row: {rendered_row:?}");
        assert!(rendered_row.contains("2"), "row: {rendered_row:?}");
        assert!(rendered_row.contains("50.0%"), "row: {rendered_row:?}");
    }

    #[test]
    fn subdir_git_repo_skips_dataless_directory() {
        let dir = tempfile::Builder::new()
            .prefix("lez_table_dataless_git_")
            .tempdir()
            .unwrap();
        let repo = dir.path().join("cloud_repo");
        fs::create_dir_all(repo.join(".git")).unwrap();

        let cloud_file = File::from_args(repo, None, None, false, false, false, None);
        cloud_file.set_dataless_for_test(true);

        let opts = table_options(minimal_columns());
        let theme = plain_theme();
        let env = test_env(locale::Numeric::english());
        let table = Table::new(&opts, None, &theme, false, &env);
        assert_eq!(
            table.subdir_git_repo(&cloud_file, true),
            f::SubdirGitRepo::default()
        );
    }
}
