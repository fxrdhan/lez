// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Shared directory traversal policy used across listing views (`main`/`app`,
//! `details`/tree, `json`, and `color_scale`) so filtering, sorting, depth
//! cutoffs, symlink cycle guards, `CACHEDIR.TAG` pruning, and Git submodule
//! pruning stay consistent (ADR-0001).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::fs::dir_action::RecurseOptions;
use crate::fs::feature::git::GitCache;
use crate::fs::filter::FileFilter;
use crate::fs::hidden_count::HiddenCount;
use crate::fs::{Dir, File, ReadDirOptions};

/// Returns whether `err` represents `EDEADLK` (`os error 11`), which macOS
/// returns when reading an unhydrated `SF_DATALESS` directory while dataless
/// materialization is disabled.
#[must_use]
pub fn is_dataless_deadlock(err: &std::io::Error) -> bool {
    #[cfg(any(target_os = "macos", test))]
    {
        err.kind() == std::io::ErrorKind::Deadlock
    }
    #[cfg(not(any(target_os = "macos", test)))]
    {
        let _ = err;
        false
    }
}

/// Tracks canonical ancestor directories to detect symlink cycles when
/// `--follow-symlinks` is active, and optionally the starting device ID when
/// `--one-file-system` is active.
///
/// When both flags are `false`, every operation is a zero-syscall no-op.
#[derive(Debug, Clone)]
pub struct AncestorSet {
    follow_links: bool,
    #[cfg(unix)]
    one_file_system: bool,
    #[cfg(unix)]
    root_dev: Option<u64>,
    visited: HashSet<PathBuf>,
}

impl AncestorSet {
    #[must_use]
    pub fn new(follow_links: bool) -> Self {
        Self::with_one_file_system(follow_links, false)
    }

    #[must_use]
    pub fn with_one_file_system(follow_links: bool, one_file_system: bool) -> Self {
        #[cfg(not(unix))]
        let _ = one_file_system;
        Self {
            follow_links,
            #[cfg(unix)]
            one_file_system,
            #[cfg(unix)]
            root_dev: None,
            visited: HashSet::new(),
        }
    }

    #[must_use]
    pub fn from_dir(follow_links: bool, path: &Path) -> Self {
        let mut set = Self::new(follow_links);
        set.insert_dir(path);
        set
    }

    #[must_use]
    pub fn from_dirs<'a, I>(follow_links: bool, dirs: I) -> Self
    where
        I: IntoIterator<Item = &'a Path>,
    {
        let mut set = Self::new(follow_links);
        if follow_links {
            for dir in dirs {
                set.insert_dir(dir);
            }
        }
        set
    }

    pub fn insert_dir(&mut self, path: &Path) {
        if self.follow_links
            && let Ok(canon) = std::fs::canonicalize(path)
        {
            self.visited.insert(canon);
        }
    }

    /// Records the device ID of `path` as the boundary for `--one-file-system`.
    pub fn set_root_dev(&mut self, path: &Path) {
        #[cfg(unix)]
        if self.one_file_system {
            use std::os::unix::fs::MetadataExt;
            self.root_dev = std::fs::metadata(path).ok().map(|m| m.dev());
        }
        #[cfg(not(unix))]
        let _ = path;
    }

    #[must_use]
    pub fn with_dir(&self, path: &Path) -> Self {
        if !self.follow_links {
            return self.clone();
        }
        let mut next = self.clone();
        next.insert_dir(path);
        next
    }

    #[must_use]
    pub fn contains_cycle(&self, file: &File<'_>) -> bool {
        self.follow_links
            && file.is_link()
            && std::fs::canonicalize(&file.path).is_ok_and(|canon| self.visited.contains(&canon))
    }

    /// Whether `file` lives on a different filesystem than the traversal root
    /// when `--one-file-system` is active.
    #[must_use]
    pub fn crosses_filesystem(&self, file: &File<'_>) -> bool {
        #[cfg(unix)]
        if self.one_file_system
            && let Some(root_dev) = self.root_dev
        {
            use std::os::unix::fs::MetadataExt;
            let dev = if self.follow_links && file.is_link() {
                std::fs::metadata(file.fs_path()).ok().map(|m| m.dev())
            } else {
                file.metadata().ok().map(MetadataExt::dev)
            };
            return dev.is_some_and(|d| d != root_dev);
        }
        #[cfg(not(unix))]
        let _ = file;
        false
    }
}

/// Canonical directory-reading and recursion-pruning policy shared across
/// listing views.
#[derive(Clone, Copy)]
pub struct TraversalPolicy<'a> {
    pub filter: &'a FileFilter,
    pub git: Option<&'a GitCache>,
    pub git_ignoring: bool,
    pub deref_links: bool,
    pub follow_links: bool,
    pub one_file_system: bool,
    pub total_size: bool,
    pub mime_read_contents: bool,
    pub recursing: bool,
}

impl<'a> TraversalPolicy<'a> {
    #[must_use]
    pub fn read_dir_options(&self) -> ReadDirOptions<'a> {
        ReadDirOptions {
            dots: self.filter.dot_filter,
            git: self.git,
            git_ignoring: self.git_ignoring,
            deref_links: self.deref_links,
            total_size: self.total_size,
            one_file_system: self.one_file_system,
            mime_read_contents: self.mime_read_contents,
            no_system: self.filter.no_system,
            no_hidden_attrib: self.filter.no_hidden_attrib,
            no_hidden_links: self.filter.no_hidden_links,
        }
    }

    /// Reads, filters (visibility, globs, file-type flags, `CACHEDIR.TAG`),
    /// and sorts the visible children of `dir`.
    #[must_use]
    pub fn read_children<'dir>(
        &self,
        dir: &'dir Dir,
        hidden_count: Option<&mut HiddenCount>,
    ) -> Vec<File<'dir>> {
        let mut children: Vec<File<'dir>> =
            dir.files(self.read_dir_options(), hidden_count).collect();
        self.filter_children(&mut children);
        self.filter.sort_files(&mut children);
        children
    }

    /// Reads and filters children without sorting (used by auxiliary passes
    /// such as color-scale range collection where order does not matter).
    #[must_use]
    pub fn read_children_unsorted<'dir>(&self, dir: &'dir Dir) -> Vec<File<'dir>> {
        let mut children: Vec<File<'dir>> = dir.files(self.read_dir_options(), None).collect();
        self.filter_children(&mut children);
        children
    }

    /// Drops the children the filter leaves out. `--include-glob` is applied
    /// here and not in [`FileFilter::filter_child_files`], because whether a
    /// link to a directory stays depends on `follow_links`.
    fn filter_children(&self, children: &mut Vec<File<'_>>) {
        self.filter.filter_child_files(self.recursing, children);
        children.retain(|f| self.filter.matches_include_patterns(f, self.follow_links));
        self.filter.filter_cachedirs(children);
    }

    /// Whether `file` is a directory candidate for descent (ignoring `.` / `..`
    /// synthetic entries from `-aa`, and honoring `--follow-symlinks`).
    #[must_use]
    pub fn is_descendable_dir(&self, file: &File<'_>) -> bool {
        if file.is_all_all {
            return false;
        }
        if self.follow_links {
            file.points_to_directory()
        } else {
            file.is_directory()
        }
    }

    /// Whether `file` is a Git submodule working tree whose contents must be
    /// skipped because `--ignore-submodule-contents` is active.
    #[must_use]
    pub fn is_pruned_submodule(&self, file: &File<'_>) -> bool {
        self.filter.ignore_submodule_contents
            && self
                .git
                .is_some_and(|git| git.is_submodule_path(&file.path))
    }

    /// Whether `file` is (or, under `--follow-symlinks`, resolves to) a macOS
    /// `SF_DATALESS` online-only cloud placeholder that recursive traversal
    /// must not descend into.
    #[must_use]
    pub fn is_pruned_dataless(&self, file: &File<'_>) -> bool {
        file.is_dataless()
            || (self.follow_links
                && file.is_link()
                && file.chain_end().is_some_and(File::is_dataless))
    }

    /// Whether traversal should descend into `file` at `depth`.
    #[must_use]
    pub fn should_descend(
        &self,
        file: &File<'_>,
        depth: usize,
        recurse: Option<RecurseOptions>,
        ancestors: &AncestorSet,
    ) -> bool {
        let Some(recurse) = recurse else {
            return false;
        };
        if recurse.is_too_deep(depth) {
            return false;
        }
        if !self.is_descendable_dir(file) {
            return false;
        }
        if depth > 0 && self.is_pruned_dataless(file) {
            return false;
        }
        if self.is_pruned_submodule(file) {
            return false;
        }
        if ancestors.contains_cycle(file) {
            return false;
        }
        if ancestors.crosses_filesystem(file) {
            return false;
        }
        true
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn crosses_filesystem_honors_root_dev_and_with_dir() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("child");
        std::fs::create_dir(&path).unwrap();
        let file = File::from_args(path.clone(), None, None, false, false, false, None);
        let dev = std::fs::metadata(&path).unwrap().dev();

        let off = AncestorSet::new(false);
        assert!(!off.crosses_filesystem(&file));

        let mut same = AncestorSet::with_one_file_system(false, true);
        same.set_root_dev(dir.path());
        assert!(!same.crosses_filesystem(&file));

        let mut other = AncestorSet::with_one_file_system(false, true);
        other.root_dev = Some(dev.wrapping_add(1));
        assert!(other.crosses_filesystem(&file));

        let nested = other.with_dir(&path);
        assert!(nested.crosses_filesystem(&file));
    }

    #[test]
    fn is_dataless_deadlock_matches_deadlock_kind() {
        assert!(is_dataless_deadlock(&std::io::Error::from(
            std::io::ErrorKind::Deadlock
        )));
        assert!(!is_dataless_deadlock(&std::io::Error::from(
            std::io::ErrorKind::PermissionDenied
        )));
        assert!(!is_dataless_deadlock(&std::io::Error::from(
            std::io::ErrorKind::NotFound
        )));
    }

    #[test]
    fn should_descend_prunes_dataless_only_below_root() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cloud");
        std::fs::create_dir(&path).unwrap();
        let file = File::from_args(path, None, None, false, false, false, None);
        file.set_dataless_for_test(true);

        use crate::fs::DotFilter;
        use crate::fs::filter::{GitIgnore, IgnoreCacheDir, IgnorePatterns, SortCase, SortField};
        use crate::fs::hidden_count::WarnHiddenMode;
        let filter = FileFilter {
            sort_field: SortField::Name(SortCase::AaBbCc),
            flags: vec![],
            dot_filter: DotFilter::JustFiles,
            ignore_patterns: IgnorePatterns::empty(),
            ignore_cachedir: IgnoreCacheDir::Off,
            warn_hidden: WarnHiddenMode::default(),
            ignore_submodule_contents: false,
            include_patterns: IgnorePatterns::empty(),
            ignore_patterns_caseins: IgnorePatterns::empty_insensitive(),
            git_ignore: GitIgnore::Off,
            since: None,
            no_symlinks: false,
            show_symlinks: false,
            no_system: false,
            no_hidden_attrib: false,
            no_hidden_links: false,
            collator: None,
            is_explicit_sort: false,
        };
        let policy = TraversalPolicy {
            filter: &filter,
            git: None,
            git_ignoring: false,
            deref_links: false,
            follow_links: false,
            one_file_system: false,
            total_size: false,
            mime_read_contents: false,
            recursing: true,
        };
        let ancestors = AncestorSet::new(false);
        let recurse = Some(RecurseOptions {
            tree: true,
            max_depth: None,
        });

        assert!(policy.should_descend(&file, 0, recurse, &ancestors));
        assert!(!policy.should_descend(&file, 1, recurse, &ancestors));

        let target = dir.path().join("cloud_target");
        std::fs::create_dir(&target).unwrap();
        let link_path = dir.path().join("cloud_link");
        std::os::unix::fs::symlink(&target, &link_path).unwrap();
        let link = File::from_args(link_path, None, None, false, false, false, None);
        link.set_dataless_for_test(false);
        link.chain_end().unwrap().set_dataless_for_test(true);

        let follow_policy = TraversalPolicy {
            follow_links: true,
            ..policy
        };
        assert!(follow_policy.is_pruned_dataless(&link));
        assert!(follow_policy.should_descend(&link, 0, recurse, &ancestors));
        assert!(!follow_policy.should_descend(&link, 1, recurse, &ancestors));
    }
}
