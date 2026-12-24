// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
//! The **Details** output view displays each file as a row in a table.
//!
//! It’s used in the following situations:
//!
//! - Most commonly, when using the `--long` command-line argument to display the
//!   details of each file, which requires using a table view to hold all the data;
//! - When using the `--tree` argument, which uses the same table view to display
//!   each file on its own line, with the table providing the tree characters;
//! - When using both the `--long` and `--grid` arguments, which constructs a
//!   series of tables to fit all the data on the screen.
//!
//! You will probably recognise it from the `ls --long` command. It looks like
//! this:
//!
//! ```text
//!     .rw-r--r--  9.6k ben 29 Jun 16:16 Cargo.lock
//!     .rw-r--r--   547 ben 23 Jun 10:54 Cargo.toml
//!     .rw-r--r--  1.1k ben 23 Nov  2014 LICENCE
//!     .rw-r--r--  2.5k ben 21 May 14:38 README.md
//!     .rw-r--r--  382k ben  8 Jun 21:00 screenshot.png
//!     drwxr-xr-x     - ben 29 Jun 14:50 src
//!     drwxr-xr-x     - ben 28 Jun 19:53 target
//! ```
//!
//! The table is constructed by creating a `Table` value, which produces a `Row`
//! value for each file. These rows can contain a vector of `Cell`s, or they can
//! contain depth information for the tree view, or both. These are described
//! below.
//!
//!
//! ## Constructing Detail Views
//!
//! When using the `--long` command-line argument, the details of each file are
//! displayed next to its name.
//!
//! The table holds a vector of all the column types. For each file and column, a
//! `Cell` value containing the ANSI-coloured text and Unicode width of each cell
//! is generated, with the row and column determined by indexing into both arrays.
//!
//! The column types vector does not actually include the filename. This is
//! because the filename is always the rightmost field, and as such, it does not
//! need to have its width queried or be padded with spaces.
//!
//! To illustrate the above:
//!
//! ```text
//!     ┌─────────────────────────────────────────────────────────────────────────┐
//!     │ columns: [ Permissions,  Size,   User,  Date(Modified) ]                │
//!     ├─────────────────────────────────────────────────────────────────────────┤
//!     │   rows:  cells:                                            filename:    │
//!     │   row 1: [ ".rw-r--r--", "9.6k", "ben", "29 Jun 16:16" ]   Cargo.lock   │
//!     │   row 2: [ ".rw-r--r--",  "547", "ben", "23 Jun 10:54" ]   Cargo.toml   │
//!     │   row 3: [ "drwxr-xr-x",    "-", "ben", "29 Jun 14:50" ]   src          │
//!     │   row 4: [ "drwxr-xr-x",    "-", "ben", "28 Jun 19:53" ]   target       │
//!     └─────────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! Each column in the table needs to be resized to fit its widest argument. This
//! means that we must wait until every row has been added to the table before it
//! can be displayed, in order to make sure that every column is wide enough.

use std::io::{self, Write};
use std::path::PathBuf;
use std::vec::IntoIter as VecIntoIter;

use nu_ansi_term::Style;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};

use log::{debug, trace};

use crate::fs::dir_action::RecurseOptions;
use crate::fs::feature::git::GitCache;
use crate::fs::feature::xattr::{Attribute, ExtendedHints};
use crate::fs::fields::SecurityContextType;
use crate::fs::filter::FileFilter;
use crate::fs::filter::FileFilterFlags::OnlyFiles;
use crate::fs::traversal::{AncestorSet, TraversalPolicy};
use crate::fs::{Dir, File};
use crate::loc::CodeContent;
use crate::output::cell::TextCell;
#[cfg(feature = "inspect-archives")]
use crate::output::cell::TextCellContents;
use crate::output::color_scale::{ColorScaleInformation, ColorScaleOptions};
#[cfg(feature = "inspect-archives")]
use crate::output::escape::{Quoting, escape_inner_chars};
use crate::output::file_name::Options as FileStyle;
use crate::output::table::{Environment, Options as TableOptions, Row as TableRow, Table};
use crate::output::tree::{TreeDepth, TreeParams, TreeTrunk};
use crate::theme::Theme;

/// With the **Details** view, the output gets formatted into columns, with
/// each `Column` object showing some piece of information about the file,
/// such as its size, or its permissions.
///
/// To do this, the results have to be written to a table, instead of
/// displaying each file immediately. Then, the width of each column can be
/// calculated based on the individual results, and the fields are padded
/// during output.
///
/// Almost all the heavy lifting is done in a Table object, which handles the
/// columns for each row.
#[allow(clippy::struct_excessive_bools)]
/// This clearly isn't a state machine
#[derive(PartialEq, Eq, Debug)]
pub struct Options {
    /// Options specific to drawing a table.
    ///
    /// Directories themselves can pick which columns are *added* to this
    /// list, such as the Git column.
    pub table: Option<TableOptions>,

    /// Whether to show a header line or not.
    pub header: bool,

    /// Whether to show each file’s extended attributes.
    pub xattr: bool,

    /// Whether to show each file’s tags attributes.
    pub tags: bool,

    /// Whether to show each file's security attribute.
    pub secattr: bool,
    /// Whether to show the `@` marker for files with extended attributes.
    pub indicate_xattr: bool,

    /// Whether to list the entries of supported archives below them.
    pub inspect_archives: bool,

    /// Whether to show a directory's mounted filesystem details
    pub mounts: bool,

    pub color_scale: ColorScaleOptions,

    /// Whether to drill down into symbolic links that point to directories
    pub follow_links: bool,
}

pub struct Render<'a> {
    pub dir: Option<&'a Dir>,
    pub files: Vec<File<'a>>,
    pub theme: &'a Theme,
    pub file_style: &'a FileStyle,
    pub opts: &'a Options,

    /// Whether to recurse through directories with a tree view, and if so,
    /// which options to use. This field is only relevant here if the `tree`
    /// field of the `RecurseOptions` is `true`.
    pub recurse: Option<RecurseOptions>,

    /// How to sort and filter the files after getting their details.
    pub filter: &'a FileFilter,

    /// Whether we are skipping Git-ignored files.
    pub git_ignoring: bool,

    pub git: Option<&'a GitCache>,

    pub git_repos: bool,

    pub summary: bool,

    pub total_entries: bool,

    pub one_file_system: bool,

    pub env: &'a Environment,
}

#[rustfmt::skip]
struct Egg<'a> {
    table_row:   Option<TableRow>,
    file_name:   Option<TextCell>,
    xattrs:      &'a [Attribute],
    acl_entries: Vec<String>,
    errors:      Vec<(io::Error, Option<PathBuf>)>,
    dir:         Option<Dir>,
    file:        &'a File<'a>,
}

impl<'a> AsRef<File<'a>> for Egg<'a> {
    fn as_ref(&self) -> &File<'a> {
        self.file
    }
}

/// Mutable state threaded through recursive tree-row construction.
struct TreeWalk<'a, 'b> {
    table: &'b mut Option<Table<'a>>,
    rows: &'b mut Vec<Row>,
    color_scale_info: Option<ColorScaleInformation>,
    summary: &'b mut Option<crate::output::summary::Summary>,
    hidden_count: Option<&'b mut crate::output::hidden_count::HiddenCount>,
    exit_status: &'b mut i32,
}

impl<'a> Render<'a> {
    pub fn render<W: Write, E: Write>(mut self, w: &mut W, err: &mut E) -> io::Result<i32> {
        let mut exit_status = crate::exits::SUCCESS;
        let mut hidden_count =
            crate::output::hidden_count::HiddenCount::new(self.filter.warn_hidden);
        let mut rows = Vec::new();
        let is_tree = self.recurse.is_some_and(|r| r.tree);
        let mut summary = if (self.summary || self.total_entries) && is_tree {
            Some(crate::output::summary::Summary::new())
        } else {
            None
        };

        let color_scale_info = ColorScaleInformation::from_color_scale(
            self.opts.color_scale,
            &self.files,
            self.filter,
            self.git,
            self.git_ignoring,
            self.recurse,
        );

        if let Some(ref table) = self.opts.table {
            match (self.git, self.dir) {
                (Some(g), Some(d)) => {
                    if !g.has_anything_for(&d.path) {
                        self.git = None;
                    }
                }
                (Some(g), None) => {
                    if !self.files.iter().any(|f| g.has_anything_for(&f.path)) {
                        self.git = None;
                    }
                }
                (None, _) => { /* Keep Git how it is */ }
            }

            let loc_content = table.columns.loc;
            let mut table = Table::new(table, self.git, self.theme, self.git_repos, self.env);

            // Percentage columns need the whole tree’s code total as their
            // denominator, so walk the tree (or git repo) once up front.
            if matches!(loc_content, Some(CodeContent::Percent | CodeContent::Both)) {
                let filter_adapter =
                    crate::output::loc_adapter::FileFilterAdapter::new(self.filter, self.git);
                let report = crate::loc::count_roots_filtered(
                    &self.loc_roots(),
                    self.filter.dot_filter.shows_dotfiles(),
                    Some(&filter_adapter),
                    !self.git_ignoring,
                    self.opts.follow_links,
                );
                table.set_loc_total(Some(report.total().code));
            }

            if self.opts.header {
                let header = table.header_row();
                table.add_widths(&header);
                rows.push(self.render_header(header));
            }

            let mut ancestors =
                AncestorSet::with_one_file_system(self.opts.follow_links, self.one_file_system);
            if let Some(dir) = self.dir {
                ancestors.insert_dir(&dir.path);
                ancestors.set_root_dev(&dir.path);
            }
            let mut table = Some(table);
            let mut walk = TreeWalk {
                table: &mut table,
                rows: &mut rows,
                color_scale_info,
                summary: &mut summary,
                hidden_count: hidden_count.as_mut(),
                exit_status: &mut exit_status,
            };
            self.add_files_to_table(&mut walk, &self.files, TreeDepth::root(), &ancestors);

            for row in self.iterate_with_table(table.unwrap(), rows) {
                writeln!(w, "{}", row.strings())?;
            }
        } else {
            let mut ancestors =
                AncestorSet::with_one_file_system(self.opts.follow_links, self.one_file_system);
            if let Some(dir) = self.dir {
                ancestors.insert_dir(&dir.path);
                ancestors.set_root_dev(&dir.path);
            }
            let mut no_table = None;
            let mut walk = TreeWalk {
                table: &mut no_table,
                rows: &mut rows,
                color_scale_info,
                summary: &mut summary,
                hidden_count: hidden_count.as_mut(),
                exit_status: &mut exit_status,
            };
            self.add_files_to_table(&mut walk, &self.files, TreeDepth::root(), &ancestors);

            for row in self.iterate(rows) {
                writeln!(w, "{}", row.strings())?;
            }
        }

        if is_tree && self.total_entries {
            let total = summary.as_ref().map_or(0, |s| s.total);
            writeln!(w, "total: {total}")?;
        }

        if let Some(summary) = summary
            && self.summary
        {
            let show_icons = self.file_style.are_icons_enabled();
            summary.render(self.theme, show_icons, w)?;
        }

        if let Some(hc) = &hidden_count
            && let Some(warn_line) = hc.render(self.theme.ui.hidden_warning.unwrap_or_default())
        {
            // The tree goes out first, so the tally follows it.
            w.flush()?;
            let _ = writeln!(err, "{warn_line}");
        }

        Ok(exit_status)
    }

    /// The root path(s) to recurse when computing the `--loc` percentage
    /// denominator: the directory being listed, or the explicit files given
    /// (excluding un-dereferenced symlinks, which contribute no LOC row).
    fn loc_roots(&self) -> Vec<PathBuf> {
        if let Some(dir) = self.dir {
            vec![dir.path.clone()]
        } else {
            self.files
                .iter()
                .filter(|f| !f.is_link() || f.deref_links)
                .map(|f| f.path.clone())
                .collect()
        }
    }

    fn traversal_policy(
        &self,
        deref_links: bool,
        total_size: bool,
        mime_read_contents: bool,
    ) -> TraversalPolicy<'a> {
        TraversalPolicy {
            filter: self.filter,
            git: self.git,
            git_ignoring: self.git_ignoring,
            deref_links,
            follow_links: self.opts.follow_links,
            one_file_system: self.one_file_system,
            total_size,
            mime_read_contents,
            recursing: self.recurse.is_some(),
        }
    }

    /// Adds files to the table, possibly recursively. This is easily
    /// parallelisable, and uses a pool of threads.
    fn add_files_to_table<'dir>(
        &self,
        walk: &mut TreeWalk<'a, '_>,
        src: &[File<'dir>],
        depth: TreeDepth,
        ancestors: &AncestorSet,
    ) {
        use crate::fs::feature::xattr;

        let descent_policy = self.traversal_policy(false, false, false);
        let file_eggs: Vec<_> = src
            .par_iter()
            .map(|file| {
                let mut errors = Vec::new();

                // There are three “levels” of extended attribute support:
                //
                // 1. If we’re compiling without that feature, then
                //    exa pretends all files have no attributes.
                // 2. If the feature is enabled and the --extended flag
                //    has been specified, then display an @ in the
                //    permissions column for files with attributes, the
                //    names of all attributes and their values, and any
                //    errors encountered when getting them.
                // 3. If the --extended flag *hasn’t* been specified, then
                //    display the @, but don’t display anything else.
                //
                // For a while, exa took a stricter approach to (3):
                // if an error occurred while checking a file’s xattrs to
                // see if it should display the @, exa would display that
                // error even though the attributes weren’t actually being
                // shown! This was confusing, as users were being shown
                // errors for something they didn’t explicitly ask for,
                // and just cluttered up the output. So now errors aren’t
                // printed unless the user passes --extended to signify
                // that they want to see them.

                let xattrs: &[Attribute] = if xattr::ENABLED && self.opts.xattr {
                    file.extended_attributes()
                } else {
                    &[]
                };
                let acl_entries = if xattr::ENABLED && self.opts.xattr {
                    file.acl_entries()
                } else {
                    Vec::new()
                };

                let table_row = walk.table.as_ref().map(|t| {
                    t.row_for_file(
                        file,
                        show_extended_hints(self.opts.indicate_xattr, self.opts.secattr, file),
                        walk.color_scale_info,
                    )
                });
                let file_name = if !(file.is_directory() && self.filter.flags.contains(&OnlyFiles))
                {
                    Some(
                        self.file_style
                            .for_file(file, self.theme)
                            .use_symlink_targets()
                            .with_mount_details(self.opts.mounts)
                            .with_tags(self.opts.tags)
                            .paint()
                            .promote(),
                    )
                } else {
                    None
                };

                let mut dir = None;
                if let Some(r) = self.recurse
                    && r.tree
                    && descent_policy.should_descend(file, depth.0, Some(r), ancestors)
                {
                    trace!("matching on read_dir");
                    match file.read_dir() {
                        Ok(d) => {
                            dir = Some(d);
                        }
                        Err(e) if depth.0 > 0 && crate::fs::traversal::is_dataless_deadlock(&e) => {
                        }
                        Err(e) => {
                            errors.push((e, None));
                        }
                    }
                }

                Egg {
                    table_row,
                    file_name,
                    xattrs,
                    acl_entries,
                    errors,
                    dir,
                    file,
                }
            })
            .collect();

        walk.rows.reserve(file_eggs.len());
        for (tree_params, egg) in depth.iterate_over(file_eggs.into_iter()) {
            let errors = egg.errors;

            for (error, _) in &errors {
                if error.kind() == io::ErrorKind::PermissionDenied {
                    *walk.exit_status = crate::exits::PERMISSION_DENIED;
                } else if *walk.exit_status == crate::exits::SUCCESS {
                    *walk.exit_status = crate::exits::RUNTIME_ERROR;
                }
            }

            // With --only-files, directories still get recursed into but are
            // not listed themselves; skipping before add_widths keeps the
            // table columns aligned.
            if let Some(file_name) = egg.file_name {
                if let Some(s) = walk.summary.as_mut() {
                    s.record_file(egg.file);
                }

                if let (Some(t), Some(row)) = (walk.table.as_mut(), egg.table_row.as_ref()) {
                    t.add_widths(row);
                }

                debug!("file_name {file_name:?}");

                let row = Row {
                    tree: tree_params,
                    cells: egg.table_row,
                    name: file_name,
                    hidden: false,
                };

                walk.rows.push(row);

                #[cfg(feature = "inspect-archives")]
                if self.opts.inspect_archives
                    && egg.file.is_file()
                    && !egg.file.is_dataless()
                    && crate::fs::archives::is_archive_name(&egg.file.name)
                    && !egg.file.is_all_all
                {
                    // Silent-fail policy: unreadable archives are simply left
                    // as they are.
                    if let Ok(listing) = crate::fs::archives::read_entries(&egg.file.path) {
                        let count = listing.entries.len() + usize::from(listing.truncated);
                        for (index, entry) in listing.entries.iter().enumerate() {
                            // The final row closes the branch. Passing `false`
                            // unconditionally left every row on an edge, so the
                            // listing never terminated: "├──" all the way down.
                            walk.rows.push(self.render_archive_entry(
                                egg.file,
                                entry,
                                TreeParams::new(depth.deeper(), index + 1 == count),
                            ));
                        }
                        if listing.truncated {
                            walk.rows.push(
                                self.render_archive_truncation(TreeParams::new(
                                    depth.deeper(),
                                    true,
                                )),
                            );
                        }
                    }
                }
            } else {
                // The hidden directory still takes its place in the tree, so
                // what is listed under and after it gets the same edges as
                // without `--only-files`.
                walk.rows.push(Row {
                    tree: tree_params,
                    cells: None,
                    name: TextCell::default(),
                    hidden: true,
                });
            }

            if let Some(ref dir) = egg.dir {
                let policy = self.traversal_policy(
                    egg.file.deref_links,
                    egg.file.is_recursive_size(),
                    egg.file.mime_read_contents,
                );
                let files = policy.read_children(dir, walk.hidden_count.as_deref_mut());

                if !files.is_empty() {
                    for xattr in egg.xattrs {
                        walk.rows
                            .push(self.render_xattr(xattr, TreeParams::new(depth.deeper(), false)));
                    }
                    for entry in &egg.acl_entries {
                        walk.rows
                            .push(self.render_acl(entry, TreeParams::new(depth.deeper(), false)));
                    }

                    for (error, path) in errors {
                        walk.rows.push(self.render_error(
                            &error,
                            TreeParams::new(depth.deeper(), false),
                            path,
                        ));
                    }

                    let mut next_ancestors = ancestors.with_dir(&egg.file.path);
                    if depth.0 == 0 && self.dir.is_none() {
                        next_ancestors.set_root_dev(&egg.file.path);
                    }
                    self.add_files_to_table(walk, &files, depth.deeper(), &next_ancestors);
                    continue;
                }
            }

            let count = egg.xattrs.len();
            for (index, xattr) in egg.xattrs.iter().enumerate() {
                let params = TreeParams::new(
                    depth.deeper(),
                    egg.acl_entries.is_empty() && errors.is_empty() && index == count - 1,
                );
                let r = self.render_xattr(xattr, params);
                walk.rows.push(r);
            }

            let acl_count = egg.acl_entries.len();
            for (index, entry) in egg.acl_entries.iter().enumerate() {
                let params =
                    TreeParams::new(depth.deeper(), errors.is_empty() && index == acl_count - 1);
                walk.rows.push(self.render_acl(entry, params));
            }

            let count = errors.len();
            for (index, (error, path)) in errors.into_iter().enumerate() {
                let params = TreeParams::new(depth.deeper(), index == count - 1);
                let r = self.render_error(&error, params, path);
                walk.rows.push(r);
            }
        }
    }

    #[must_use]
    pub fn render_header(&self, header: TableRow) -> Row {
        Row {
            tree: TreeParams::new(TreeDepth::root(), false),
            cells: Some(header),
            name: TextCell::paint_str(self.theme.ui.header.unwrap_or_default(), "Name"),
            hidden: false,
        }
    }

    fn render_error(&self, error: &io::Error, tree: TreeParams, path: Option<PathBuf>) -> Row {
        use crate::output::file_name::Colours;

        let error_message = if let Some(path) = path {
            format!("<{}: {}>", path.display(), error)
        } else {
            format!("<{error}>")
        };

        // TODO: broken_symlink() doesn’t quite seem like the right name for
        // the style that’s being used here. Maybe split it in two?
        let name = TextCell::paint(self.theme.broken_symlink(), error_message);
        Row {
            cells: None,
            name,
            tree,
            hidden: false,
        }
    }

    /// A name-only row listing one entry of an inspected archive.
    #[cfg(feature = "inspect-archives")]
    fn render_archive_entry(
        &self,
        archive: &File<'_>,
        entry: &crate::fs::archives::ArchiveEntry,
        tree: TreeParams,
    ) -> Row {
        let punctuation = self.theme.ui.punctuation.unwrap_or_default();
        let size = crate::fs::archives::format_size(entry.size);

        // An entry is an annotation on the archive rather than a file on disk,
        // so its path and size stay in the punctuation style. Only the leaf
        // name is painted, and only when a theme rule matches its name —
        // otherwise it stays punctuation, and the row still reads as an
        // annotation rather than a listing.
        let (dirs, leaf) = match entry.path.rsplit_once('/') {
            Some((dirs, leaf)) => (format!("{}/{}/", archive.name, dirs), leaf),
            None => (format!("{}/", archive.name), entry.path.as_str()),
        };
        let leaf_style = self
            .theme
            .exts
            .get_style_for_name(leaf, self.theme)
            .unwrap_or(punctuation);

        // The path is whatever the archive's writer put there, so a control
        // character in it is shown as an escape, as one in a name on disk
        // is, rather than sent to the terminal to act on.
        let control = self.theme.ui.control_char();
        let mut bits = Vec::new();
        escape_inner_chars(&dirs, &mut bits, punctuation, control, Quoting::None);
        escape_inner_chars(leaf, &mut bits, leaf_style, control, Quoting::None);
        bits.push(punctuation.paint(format!(" ({size})")));
        let contents = TextCellContents::from(bits);
        let name = TextCell {
            width: contents.width(),
            contents,
        };

        Row {
            cells: None,
            name,
            tree,
            hidden: false,
        }
    }

    /// The row that closes an archive's entries when there were more than
    /// the listing reads: a note, not an entry, so it has no path or size.
    #[cfg(feature = "inspect-archives")]
    fn render_archive_truncation(&self, tree: TreeParams) -> Row {
        Row {
            cells: None,
            name: TextCell::paint(
                self.theme.ui.punctuation.unwrap_or_default(),
                format!("… (more than {} entries)", crate::fs::archives::MAX_ENTRIES),
            ),
            tree,
            hidden: false,
        }
    }

    fn render_xattr(&self, xattr: &Attribute, tree: TreeParams) -> Row {
        let name = TextCell::paint(
            self.theme.ui.perms.unwrap_or_default().attribute(),
            format!("{xattr}"),
        );
        Row {
            cells: None,
            name,
            tree,
            hidden: false,
        }
    }

    fn render_acl(&self, entry: &str, tree: TreeParams) -> Row {
        let name = TextCell::paint(
            self.theme.ui.perms.unwrap_or_default().attribute(),
            format!("acl: <{entry}>"),
        );
        Row {
            cells: None,
            name,
            tree,
            hidden: false,
        }
    }

    #[must_use]
    pub fn iterate_with_table(&'a self, table: Table<'a>, rows: Vec<Row>) -> TableIter<'a> {
        TableIter {
            tree_trunk: TreeTrunk::default(),
            total_width: table.total_width(),
            table,
            inner: rows.into_iter(),
            tree_style: self.theme.ui.punctuation.unwrap_or_default(),
        }
    }

    #[must_use]
    pub fn iterate(&'a self, rows: Vec<Row>) -> Iter {
        Iter {
            tree_trunk: TreeTrunk::default(),
            inner: rows.into_iter(),
            tree_style: self.theme.ui.punctuation.unwrap_or_default(),
        }
    }
}

pub struct Row {
    /// Vector of cells to display.
    ///
    /// Most of the rows will be used to display files’ metadata, so this will
    /// almost always be `Some`, containing a vector of cells. It will only be
    /// `None` for a row displaying an attribute or error, neither of which
    /// have cells.
    pub cells: Option<TableRow>,

    /// This file’s name, in coloured output. The name is treated separately
    /// from the other cells, as it never requires padding.
    pub name: TextCell,

    /// Information used to determine which symbols to display in a tree.
    pub tree: TreeParams,

    /// A directory hidden by `--only-files`. It moves the tree along like
    /// any other row, so the rows under and after it get the edges they have
    /// without the flag, but nothing is printed for it.
    pub hidden: bool,
}

#[rustfmt::skip]
pub struct TableIter<'a> {
    inner: VecIntoIter<Row>,
    table: Table<'a>,

    total_width: usize,
    tree_style:  Style,
    tree_trunk:  TreeTrunk,
}

impl Iterator for TableIter<'_> {
    type Item = TextCell;

    fn next(&mut self) -> Option<Self::Item> {
        let row = loop {
            let row = self.inner.next()?;
            if !row.hidden {
                break row;
            }
            self.tree_trunk.new_row(row.tree);
        };

        let mut cell = if let Some(cells) = row.cells {
            self.table.render(cells)
        } else {
            let mut cell = TextCell::default();
            cell.add_spaces(self.total_width);
            cell
        };

        for tree_part in self.tree_trunk.new_row(row.tree) {
            cell.push(self.tree_style.paint(tree_part.ascii_art()), 4);
        }

        cell.append(row.name);
        Some(cell)
    }
}

pub struct Iter {
    tree_trunk: TreeTrunk,
    tree_style: Style,
    inner: VecIntoIter<Row>,
}

impl Iterator for Iter {
    type Item = TextCell;

    fn next(&mut self) -> Option<Self::Item> {
        let row = loop {
            let row = self.inner.next()?;
            if !row.hidden {
                break row;
            }
            self.tree_trunk.new_row(row.tree);
        };

        let mut cell = TextCell::default();

        for tree_part in self.tree_trunk.new_row(row.tree) {
            cell.push(self.tree_style.paint(tree_part.ascii_art()), 4);
        }

        cell.append(row.name);
        Some(cell)
    }
}

/// Whether to show the extended attribute (`@`) and ACL (`+`) markers.
pub fn show_extended_hints(indicate_xattr: bool, secattr: bool, file: &File<'_>) -> ExtendedHints {
    if !indicate_xattr {
        return ExtendedHints::default();
    }
    let ignore_selinux_only = secattr
        && matches!(
            file.security_context().context,
            SecurityContextType::SELinux(_)
        );
    file.extended_hints(ignore_selinux_only)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::DotFilter;
    use crate::fs::filter::{
        FileFilterFlags, GitIgnore, IgnoreCacheDir, IgnorePatterns, SortCase, SortField,
    };
    use crate::fs::hidden_count::WarnHiddenMode;
    use crate::output::file_name::{Options as FileNameOptions, QuoteStyle};
    use crate::output::time::TimeContext;
    use crate::theme::{Definitions, Options as ThemeOptions, UseColours};
    use std::fs;

    fn plain_theme() -> Theme {
        ThemeOptions {
            use_colours: UseColours::Never,
            colour_scale: ColorScaleOptions::default(),
            definitions: Definitions::default(),
            theme_config: None,
        }
        .to_theme(false)
    }

    fn base_filter() -> FileFilter {
        FileFilter {
            sort_field: SortField::Name(SortCase::AaBbCc),
            flags: Vec::new(),
            dot_filter: DotFilter::JustFiles,
            ignore_patterns: IgnorePatterns::empty(),
            include_patterns: IgnorePatterns::empty(),
            ignore_patterns_caseins: IgnorePatterns::empty(),
            git_ignore: GitIgnore::Off,
            ignore_cachedir: IgnoreCacheDir::Off,
            warn_hidden: WarnHiddenMode::Never,
            ignore_submodule_contents: false,
            since: None,
            no_symlinks: false,
            show_symlinks: false,
            no_system: false,
            no_hidden_attrib: false,
            no_hidden_links: false,
            collator: None,
            is_explicit_sort: false,
        }
    }

    fn tree_options() -> Options {
        Options {
            table: None,
            header: false,
            xattr: false,
            tags: false,
            secattr: false,
            indicate_xattr: false,
            inspect_archives: false,
            mounts: false,
            color_scale: ColorScaleOptions::default(),
            follow_links: false,
        }
    }

    fn test_env() -> Environment {
        Environment::for_tests(
            locale::Numeric::english(),
            TimeContext::utc_fixed("2026-06-15T12:00:00Z".parse().unwrap()),
        )
    }

    #[test]
    fn tree_render_emits_hierarchy_summary_and_total_entries() {
        let temp = tempfile::Builder::new()
            .prefix("lez_details_tree_")
            .tempdir()
            .unwrap();
        fs::write(temp.path().join("alpha.txt"), b"hello").unwrap();
        fs::create_dir(temp.path().join("sub")).unwrap();
        fs::write(temp.path().join("sub/beta.txt"), b"world").unwrap();

        let root_file = File::from_args(
            temp.path().to_path_buf(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let theme = plain_theme();
        let file_style = FileNameOptions {
            quote_style: QuoteStyle::Never,
            ..FileNameOptions::default()
        };
        let opts = tree_options();
        let filter = base_filter();
        let env = test_env();

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let status = Render {
            dir: None,
            files: vec![root_file],
            theme: &theme,
            file_style: &file_style,
            opts: &opts,
            recurse: Some(RecurseOptions {
                tree: true,
                max_depth: None,
            }),
            filter: &filter,
            git_ignoring: false,
            git: None,
            git_repos: false,
            summary: true,
            total_entries: true,
            one_file_system: false,
            env: &env,
        }
        .render(&mut stdout, &mut stderr)
        .unwrap();

        assert_eq!(status, crate::exits::SUCCESS);
        assert!(stderr.is_empty(), "unexpected stderr: {:?}", stderr);
        let out = String::from_utf8(stdout).unwrap();
        assert!(out.contains("├── alpha.txt"), "out:\n{out}");
        assert!(out.contains("└── sub"), "out:\n{out}");
        assert!(out.contains("    └── beta.txt"), "out:\n{out}");
        assert!(out.contains("total: 4"), "out:\n{out}");
        assert!(out.contains("2 directories, 2 files"), "out:\n{out}");
    }

    #[test]
    fn tree_only_files_hides_directory_rows_while_preserving_children() {
        let temp = tempfile::Builder::new()
            .prefix("lez_details_only_files_")
            .tempdir()
            .unwrap();
        fs::create_dir(temp.path().join("nested")).unwrap();
        fs::write(temp.path().join("nested/leaf.txt"), b"x").unwrap();
        fs::write(temp.path().join("top.txt"), b"y").unwrap();

        let root_file = File::from_args(
            temp.path().to_path_buf(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let theme = plain_theme();
        let file_style = FileNameOptions {
            quote_style: QuoteStyle::Never,
            ..FileNameOptions::default()
        };
        let opts = tree_options();
        let mut filter = base_filter();
        filter.flags.push(FileFilterFlags::OnlyFiles);
        let env = test_env();

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        Render {
            dir: None,
            files: vec![root_file],
            theme: &theme,
            file_style: &file_style,
            opts: &opts,
            recurse: Some(RecurseOptions {
                tree: true,
                max_depth: None,
            }),
            filter: &filter,
            git_ignoring: false,
            git: None,
            git_repos: false,
            summary: false,
            total_entries: false,
            one_file_system: false,
            env: &env,
        }
        .render(&mut stdout, &mut stderr)
        .unwrap();

        let out = String::from_utf8(stdout).unwrap();
        assert!(out.contains("leaf.txt"), "out:\n{out}");
        assert!(out.contains("top.txt"), "out:\n{out}");
        assert!(
            !out.lines().any(|line| line.trim_end().ends_with("nested")),
            "directory row should be hidden under OnlyFiles:\n{out}"
        );
    }

    #[test]
    fn tree_warn_hidden_routes_warning_to_injected_err_sink() {
        let temp = tempfile::Builder::new()
            .prefix("lez_details_hidden_")
            .tempdir()
            .unwrap();
        fs::write(temp.path().join("visible.txt"), b"v").unwrap();
        fs::write(temp.path().join(".secret"), b"s").unwrap();

        let root_file = File::from_args(
            temp.path().to_path_buf(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let theme = plain_theme();
        let file_style = FileNameOptions {
            quote_style: QuoteStyle::Never,
            ..FileNameOptions::default()
        };
        let opts = tree_options();
        let mut filter = base_filter();
        filter.warn_hidden = WarnHiddenMode::Always;
        let env = test_env();

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        Render {
            dir: None,
            files: vec![root_file],
            theme: &theme,
            file_style: &file_style,
            opts: &opts,
            recurse: Some(RecurseOptions {
                tree: true,
                max_depth: None,
            }),
            filter: &filter,
            git_ignoring: false,
            git: None,
            git_repos: false,
            summary: false,
            total_entries: false,
            one_file_system: false,
            env: &env,
        }
        .render(&mut stdout, &mut stderr)
        .unwrap();

        let out = String::from_utf8(stdout).unwrap();
        let err = String::from_utf8(stderr).unwrap();
        assert!(out.contains("visible.txt"), "out:\n{out}");
        assert!(!out.contains(".secret"), "out:\n{out}");
        assert!(
            err.contains("1 hidden"),
            "expected hidden warning in injected err buffer, got: {err:?}"
        );
    }

    #[test]
    fn tree_skips_dataless_child_directory_without_error() {
        let temp = tempfile::Builder::new()
            .prefix("lez_details_dataless_")
            .tempdir()
            .unwrap();
        let cloud_dir = temp.path().join("cloud_sub");
        fs::create_dir(&cloud_dir).unwrap();
        fs::write(cloud_dir.join("hidden_inside.txt"), b"x").unwrap();

        let child_file = File::from_args(cloud_dir, None, None, false, false, false, None);
        child_file.set_dataless_for_test(true);

        let opts = tree_options();
        let filter = base_filter();
        let theme = plain_theme();
        let file_style = FileNameOptions {
            quote_style: QuoteStyle::Never,
            ..FileNameOptions::default()
        };
        let env = test_env();
        let render = Render {
            dir: None,
            files: vec![child_file],
            theme: &theme,
            file_style: &file_style,
            opts: &opts,
            recurse: Some(RecurseOptions {
                tree: true,
                max_depth: None,
            }),
            filter: &filter,
            git_ignoring: false,
            git: None,
            git_repos: false,
            summary: false,
            total_entries: false,
            one_file_system: false,
            env: &env,
        };

        let mut table = None;
        let mut rows = Vec::new();
        let mut summary = None;
        let mut exit_status = crate::exits::SUCCESS;
        let mut walk = TreeWalk {
            table: &mut table,
            rows: &mut rows,
            color_scale_info: None,
            summary: &mut summary,
            hidden_count: None,
            exit_status: &mut exit_status,
        };
        render.add_files_to_table(
            &mut walk,
            &render.files,
            TreeDepth::root().deeper(),
            &AncestorSet::new(false),
        );

        assert_eq!(exit_status, crate::exits::SUCCESS);
        let names: Vec<String> = rows
            .iter()
            .map(|r| r.name.contents.strings().to_string())
            .collect();
        assert!(names.iter().any(|n| n.contains("cloud_sub")), "{names:?}");
        assert!(
            !names.iter().any(|n| n.contains("hidden_inside.txt")),
            "dataless child must not be descended into: {names:?}"
        );
    }

    #[cfg(feature = "inspect-archives")]
    #[test]
    fn inspect_archives_skips_dataless_archive_file() {
        let temp = tempfile::Builder::new()
            .prefix("lez_details_archive_dataless_")
            .tempdir()
            .unwrap();
        let tar_path = temp.path().join("bundle.tar");

        // Minimal valid POSIX ustar header for "inside.txt" + two zero trailer blocks.
        let mut tar = vec![0u8; 512 * 3];
        let name = b"inside.txt";
        tar[..name.len()].copy_from_slice(name);
        tar[100..108].copy_from_slice(b"0000644\0");
        tar[108..116].copy_from_slice(b"0000000\0");
        tar[116..124].copy_from_slice(b"0000000\0");
        tar[124..136].copy_from_slice(b"00000000000\0");
        tar[136..148].copy_from_slice(b"00000000000\0");
        tar[148..156].copy_from_slice(b"        ");
        tar[156] = b'0';
        tar[257..263].copy_from_slice(b"ustar\0");
        tar[263..265].copy_from_slice(b"00");
        let chksum: u32 = tar[..512].iter().map(|&b| u32::from(b)).sum();
        let chksum_str = format!("{chksum:06o}\0 ");
        tar[148..156].copy_from_slice(chksum_str.as_bytes());
        fs::write(&tar_path, tar).unwrap();

        let mut opts = tree_options();
        opts.inspect_archives = true;
        let filter = base_filter();
        let theme = plain_theme();
        let file_style = FileNameOptions {
            quote_style: QuoteStyle::Never,
            ..FileNameOptions::default()
        };
        let env = test_env();

        let render_names = |dataless: bool| {
            let file = File::from_args(tar_path.clone(), None, None, false, false, false, None);
            file.set_dataless_for_test(dataless);
            let render = Render {
                dir: None,
                files: vec![file],
                theme: &theme,
                file_style: &file_style,
                opts: &opts,
                recurse: None,
                filter: &filter,
                git_ignoring: false,
                git: None,
                git_repos: false,
                summary: false,
                total_entries: false,
                one_file_system: false,
                env: &env,
            };
            let mut table = None;
            let mut rows = Vec::new();
            let mut summary = None;
            let mut exit_status = crate::exits::SUCCESS;
            let mut walk = TreeWalk {
                table: &mut table,
                rows: &mut rows,
                color_scale_info: None,
                summary: &mut summary,
                hidden_count: None,
                exit_status: &mut exit_status,
            };
            render.add_files_to_table(
                &mut walk,
                &render.files,
                TreeDepth::root(),
                &AncestorSet::new(false),
            );
            rows.into_iter()
                .map(|r| r.name.contents.strings().to_string())
                .collect::<Vec<_>>()
        };

        let local_names = render_names(false);
        assert!(
            local_names.iter().any(|n| n.contains("inside.txt")),
            "local archive should expand: {local_names:?}"
        );
        let cloud_names = render_names(true);
        assert!(
            !cloud_names.iter().any(|n| n.contains("inside.txt")),
            "dataless archive must not be read: {cloud_names:?}"
        );
    }
}
