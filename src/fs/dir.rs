// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use crate::fs::feature::git::GitCache;
use crate::fs::fields::GitStatus;
use crate::fs::hidden_count::HiddenCount;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::fs::DirEntry;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::slice::Iter as SliceIter;
use std::sync::OnceLock;

use log::info;

use crate::fs::{File, FileOptions};

/// A **Dir** provides a cached list of the file paths in a directory that’s
/// being listed.
///
/// This object gets passed to the Files themselves, in order for them to
/// check the existence of surrounding files, then highlight themselves
/// accordingly. (See `File#get_source_files`)
#[derive(Debug)]
pub struct Dir {
    /// A vector of the files that have been read from this directory.
    contents: Vec<Entry>,

    /// The path that was read.
    pub path: PathBuf,

    /// The same paths as `contents`, in a form that can be searched in
    /// constant time. Built on first use, since most listings never ask.
    paths: OnceLock<HashSet<PathBuf>>,
}

/// What a listing needs from one `readdir` entry, copied out of it.
///
/// A `DirEntry` keeps its directory open: on Unix it holds the `ReadDir`
/// handle so it can `fstatat` relative to it. Holding the entries themselves
/// would keep one descriptor open per directory read for as long as the
/// `Dir` lives, and a tree or a recursive size reads many directories before
/// it lets any of them go.
#[derive(Debug)]
struct Entry {
    path: PathBuf,
    name: OsString,
    /// The kind `readdir` reported, when it is worth trusting.
    file_type: Option<fs::FileType>,
}

impl From<DirEntry> for Entry {
    fn from(entry: DirEntry) -> Self {
        Self {
            path: entry.path(),
            name: entry.file_name(),
            file_type: type_worth_trusting(entry.file_type()),
        }
    }
}

fn read_entries(path: &Path) -> io::Result<Vec<Entry>> {
    fs::read_dir(path)?
        .map(|entry| entry.map(Entry::from))
        .collect()
}

#[cfg(unix)]
pub type RecSizeFileId = (u64, u64);
#[cfg(not(unix))]
pub type RecSizeFileId = PathBuf;

/// Options controlling how [`Dir::files`] filters and constructs child [`File`] entries.
#[derive(Default, Clone, Copy)]
pub struct ReadDirOptions<'ig> {
    pub dots: DotFilter,
    pub git: Option<&'ig GitCache>,
    pub git_ignoring: bool,
    pub deref_links: bool,
    pub total_size: bool,
    pub one_file_system: bool,
    pub mime_read_contents: bool,
    pub no_system: bool,
    pub no_hidden_attrib: bool,
    pub no_hidden_links: bool,
}

impl Dir {
    /// Create a new, empty `Dir` object representing the directory at the given path.
    ///
    /// This function does not attempt to read the contents of the directory; it merely
    /// initializes an instance of `Dir` with an empty `DirEntry` list and the specified path.
    /// To populate the `Dir` object with actual directory contents, use the `read` function.
    pub fn new(path: PathBuf) -> Self {
        Self {
            contents: vec![],
            path,
            paths: OnceLock::new(),
        }
    }

    /// Reads the contents of the directory. The directory handle is closed
    /// before this returns, so a `Dir` holds no file descriptor.
    pub fn read(&mut self) -> io::Result<&Self> {
        info!("Reading directory {:?}", self.path);

        self.contents = read_entries(&self.path)?;
        // The contents just changed, so anything derived from them is stale.
        self.paths = OnceLock::new();

        info!("Read directory success {:?}", self.path);
        Ok(self)
    }

    /// Create a new Dir object filled with all the files in the directory
    /// pointed to by the given path. Fails if the directory can’t be read, or
    /// isn’t actually a directory, or if there’s an IO error that occurs at
    /// any point.
    ///
    /// The `read_dir` iterator doesn’t actually yield the `.` and `..`
    /// entries, so if the user wants to see them, we’ll have to add them
    /// ourselves after the files have been read.
    pub fn read_dir(path: PathBuf) -> io::Result<Self> {
        info!("Reading directory {:?}", path);

        let contents = read_entries(&path)?;

        info!("Read directory success {:?}", path);
        Ok(Self {
            contents,
            path,
            paths: OnceLock::new(),
        })
    }

    /// Produce an iterator of all visible files in this directory.
    #[must_use]
    pub fn files<'dir, 'ig, 'hc>(
        &'dir self,
        opts: ReadDirOptions<'ig>,
        hidden_count: Option<&'hc mut HiddenCount>,
    ) -> Files<'dir, 'ig, 'hc> {
        #[cfg(not(windows))]
        let _ = (opts.no_system, opts.no_hidden_attrib, opts.no_hidden_links);
        Files {
            inner: self.contents.iter(),
            dir: self,
            hidden_count,
            dot_filter: opts.dots,
            dotfiles: opts.dots.shows_dotfiles(),
            #[cfg(windows)]
            windows_hidden: opts.dots.shows_windows_hidden(),
            #[cfg(windows)]
            no_system: opts.no_system,
            #[cfg(windows)]
            no_hidden_attrib: opts.no_hidden_attrib,
            #[cfg(windows)]
            no_hidden_links: opts.no_hidden_links,
            dots: opts.dots.dots(),
            git: opts.git,
            git_ignoring: opts.git_ignoring,
            deref_links: opts.deref_links,
            total_size: opts.total_size,
            one_file_system: opts.one_file_system,
            mime_read_contents: opts.mime_read_contents,
        }
    }

    /// Whether this directory contains a file with the given path.
    #[must_use]
    pub fn contains(&self, path: &Path) -> bool {
        self.paths
            .get_or_init(|| self.contents.iter().map(|e| e.path.clone()).collect())
            .contains(path)
    }

    /// Append a path onto the path specified by this directory.
    #[must_use]
    pub fn join(&self, child: &Path) -> PathBuf {
        self.path.join(child)
    }

    /// Recursively calculates total directory size and block count, deduplicating hardlinks
    /// by tracking visited file identifiers across the traversal.
    pub fn calculate_recursive_size(
        &self,
        visited: &mut HashSet<RecSizeFileId>,
        dot_filter: DotFilter,
        mime_read_contents: bool,
        root_dev: Option<u64>,
    ) -> (u64, u64) {
        #[cfg(not(unix))]
        let _ = root_dev;
        let traversal_filter = if dot_filter.shows_dotfiles() {
            DotFilter::Dotfiles
        } else {
            DotFilter::JustFiles
        };

        let mut total_size = 0;
        let mut total_blocks = 0;

        for file in self.files(
            ReadDirOptions {
                dots: traversal_filter,
                mime_read_contents,
                ..Default::default()
            },
            None,
        ) {
            if file.is_directory() {
                if file.is_dataless() {
                    continue;
                }
                #[cfg(unix)]
                let is_unvisited = file.metadata().is_ok_and(|md| {
                    root_dev.is_none_or(|rd| md.dev() == rd) && visited.insert((md.dev(), md.ino()))
                });
                #[cfg(not(unix))]
                let is_unvisited = visited.insert(file.path.clone());

                if is_unvisited && let Ok(sub_dir) = Dir::read_dir(file.path.clone()) {
                    let (dir_size, dir_blocks) = sub_dir.calculate_recursive_size(
                        visited,
                        dot_filter,
                        mime_read_contents,
                        root_dev,
                    );
                    total_size += dir_size;
                    total_blocks += dir_blocks;
                }
            } else if let Ok(md) = file.metadata() {
                #[cfg(unix)]
                let is_unvisited = visited.insert((md.dev(), md.ino()));
                #[cfg(not(unix))]
                let is_unvisited = visited.insert(file.path.clone());

                if is_unvisited {
                    #[cfg(unix)]
                    {
                        total_size += md.size();
                        total_blocks += md.blocks();
                    }
                    #[cfg(not(unix))]
                    {
                        total_size += md.len();
                    }
                }
            }
        }

        (total_size, total_blocks)
    }
}

/// Iterator over reading the contents of a directory as `File` objects.
#[allow(clippy::struct_excessive_bools)]
pub struct Files<'dir, 'ig, 'hc> {
    /// The internal iterator over the paths that have been read already.
    inner: SliceIter<'dir, Entry>,

    /// The directory that begat those paths.
    dir: &'dir Dir,

    /// The active dotfile filter.
    dot_filter: DotFilter,

    /// Whether to include dotfiles in the list.
    dotfiles: bool,

    #[cfg(windows)]
    /// Whether Windows hidden-attribute entries should be visible.
    windows_hidden: bool,

    #[cfg(windows)]
    /// Whether Windows system-attribute entries should be suppressed.
    no_system: bool,

    #[cfg(windows)]
    /// Whether Windows hidden-attribute entries should be suppressed.
    no_hidden_attrib: bool,

    #[cfg(windows)]
    /// Whether Windows hidden profile links / junctions should be suppressed.
    no_hidden_links: bool,

    /// Whether the `.` or `..` directories should be produced first, before
    /// any files have been listed.
    dots: DotsNext,

    /// Where to tally entries skipped by the visibility filters.
    hidden_count: Option<&'hc mut HiddenCount>,

    git: Option<&'ig GitCache>,

    git_ignoring: bool,

    /// Whether symbolic links should be dereferenced when querying information.
    deref_links: bool,

    /// Whether to calculate the directory size recursively
    total_size: bool,

    /// Whether recursive directory sizes stay on the starting filesystem.
    one_file_system: bool,

    /// Whether to determine MIME types for styling decisions.
    mime_read_contents: bool,
}

impl<'dir> Files<'dir, '_, '_> {
    fn parent(&self) -> PathBuf {
        // We can’t use `Path#parent` here because all it does is remove the
        // last path component, which is no good for us if the path is
        // relative. For example, while the parent of `/testcases/files` is
        // `/testcases`, the parent of `.` is an empty path. Adding `..` on
        // the end is the only way to get to the *actual* parent directory.
        self.dir.path.join("..")
    }

    /// Go through the directory until we encounter a file we can list (which
    /// varies depending on the dotfile visibility flag)
    fn next_visible_file(&mut self) -> Option<File<'dir>> {
        loop {
            if let Some(entry) = self.inner.next() {
                if !self.dotfiles && entry.name.as_encoded_bytes().starts_with(b".") {
                    if let Some(count) = &mut self.hidden_count {
                        count.inc_hidden();
                    }
                    continue;
                }

                let path = entry.path.clone();
                let filename = entry.name.to_string_lossy().into_owned();

                if self.git_ignoring {
                    let git_status = self
                        .git
                        .map(|g| g.get_child(&self.dir.path, &path, false))
                        .unwrap_or_default();
                    if git_status.unstaged == GitStatus::Ignored {
                        if let Some(count) = &mut self.hidden_count {
                            count.inc_ignored();
                        }
                        continue;
                    }
                }

                let file = File::with_options(
                    path,
                    self.dir,
                    filename,
                    FileOptions {
                        deref_links: self.deref_links,
                        total_size: self.total_size,
                        one_file_system: self.one_file_system,
                        mime_read_contents: self.mime_read_contents,
                        filetype: entry.file_type,
                        dot_filter: Some(self.dot_filter),
                    },
                );

                // Windows visibility filters
                #[cfg(windows)]
                if let Some(attrs) = file.attributes() {
                    if self.no_system && attrs.system {
                        if let Some(count) = &mut self.hidden_count {
                            count.inc_hidden();
                        }
                        continue;
                    }

                    if self.no_hidden_attrib && attrs.hidden {
                        if let Some(count) = &mut self.hidden_count {
                            count.inc_hidden();
                        }
                        continue;
                    }

                    if self.no_hidden_links && attrs.reparse_point && (attrs.hidden || attrs.system)
                    {
                        if let Some(count) = &mut self.hidden_count {
                            count.inc_hidden();
                        }
                        continue;
                    }

                    if !self.windows_hidden && attrs.hidden {
                        if let Some(count) = &mut self.hidden_count {
                            count.inc_hidden();
                        }
                        continue;
                    }
                }

                return Some(file);
            }

            return None;
        }
    }
}

/// The dot directories that need to be listed before actual files, if any.
/// If these aren’t being printed, then `FilesNext` is used to skip them.
enum DotsNext {
    /// List the `.` directory next.
    Dot,

    /// List the `..` directory next.
    DotDot,

    /// Forget about the dot directories and just list files.
    Files,
}

impl<'dir, 'hc> Iterator for Files<'dir, '_, 'hc> {
    type Item = File<'dir>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.dots {
            DotsNext::Dot => {
                self.dots = DotsNext::DotDot;
                Some(File::new_aa_current_xdev(
                    self.dir,
                    self.total_size,
                    self.mime_read_contents,
                    Some(self.dot_filter),
                    self.one_file_system,
                ))
            }

            DotsNext::DotDot => {
                self.dots = DotsNext::Files;
                Some(File::new_aa_parent(
                    self.parent(),
                    self.dir,
                    self.total_size,
                    self.mime_read_contents,
                    Some(self.dot_filter),
                ))
            }

            DotsNext::Files => self.next_visible_file(),
        }
    }
}

/// Usually files in Unix use a leading dot to be hidden or visible, but two
/// entries in particular are “extra-hidden”: `.` and `..`, which only become
/// visible after an extra `-a` option.
#[derive(PartialEq, Eq, Debug, Default, Copy, Clone)]
pub enum DotFilter {
    /// Shows files, dotfiles, and `.` and `..`.
    DotfilesAndDots,

    /// Show files and dotfiles, but hide `.` and `..`.
    Dotfiles,

    /// Show dotfiles by name only, but keep platform hidden-attribute files hidden.
    DotfilesByName,

    /// Just show files, hiding anything beginning with a dot.
    #[default]
    JustFiles,
}

impl DotFilter {
    /// Whether this filter should show dotfiles in a listing.
    ///
    /// # Examples
    /// ```
    /// use lez::fs::DotFilter;
    ///
    /// assert!(!DotFilter::JustFiles.shows_dotfiles());
    /// assert!(DotFilter::Dotfiles.shows_dotfiles());
    /// assert!(DotFilter::DotfilesByName.shows_dotfiles());
    /// assert!(DotFilter::DotfilesAndDots.shows_dotfiles());
    /// ```
    #[must_use]
    pub fn shows_dotfiles(self) -> bool {
        match self {
            Self::JustFiles => false,
            Self::Dotfiles => true,
            Self::DotfilesByName => true,
            Self::DotfilesAndDots => true,
        }
    }
    #[cfg(windows)]
    /// Whether this filter should reveal Windows hidden-attribute entries.
    pub(crate) fn shows_windows_hidden(self) -> bool {
        cfg!(windows) && matches!(self, Self::Dotfiles | Self::DotfilesAndDots)
    }
    /// Whether this filter should add dot directories to a listing.
    fn dots(self) -> DotsNext {
        match self {
            Self::JustFiles => DotsNext::Files,
            Self::Dotfiles => DotsNext::Files,
            Self::DotfilesByName => DotsNext::Files,
            Self::DotfilesAndDots => DotsNext::Dot,
        }
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use std::fs;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, GetFileAttributesW, SetFileAttributesW,
    };

    fn unique_temp_dir() -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("lez-show-dotfiles-{nanos}"));
        fs::create_dir_all(&path).expect("failed to create temp dir");
        path
    }

    fn set_hidden(path: &Path) {
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        // SAFETY: `wide` is a valid NUL-terminated UTF-16 path buffer for the
        // duration of both Win32 attribute calls.
        unsafe {
            let attrs = GetFileAttributesW(wide.as_ptr());
            assert_ne!(attrs, u32::MAX);
            assert_ne!(
                SetFileAttributesW(wide.as_ptr(), attrs | FILE_ATTRIBUTE_HIDDEN),
                0
            );
        }
    }

    fn set_system_and_hidden(path: &Path) {
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        // SAFETY: `wide` is a valid NUL-terminated UTF-16 path buffer for the
        // duration of both Win32 attribute calls.
        unsafe {
            let attrs = GetFileAttributesW(wide.as_ptr());
            assert_ne!(attrs, u32::MAX);
            assert_ne!(
                SetFileAttributesW(
                    wide.as_ptr(),
                    attrs | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_HIDDEN
                ),
                0
            );
        }
    }

    #[test]
    fn show_dotfiles_does_not_show_windows_hidden_attributes() {
        let path = unique_temp_dir();
        fs::write(path.join(".dotfile"), "").unwrap();
        fs::write(path.join("_underscore"), "").unwrap();
        fs::write(path.join("hidden.txt"), "").unwrap();
        set_hidden(&path.join("hidden.txt"));
        let dir = Dir::read_dir(path.clone()).unwrap();
        let names: Vec<_> = dir
            .files(
                ReadDirOptions {
                    dots: DotFilter::DotfilesByName,
                    ..Default::default()
                },
                None,
            )
            .map(|file| file.name)
            .collect();
        assert!(names.contains(&".dotfile".to_string()));
        assert!(names.contains(&"_underscore".to_string()));
        assert!(!names.contains(&"hidden.txt".to_string()));
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn test_no_system_filters_system_attribute_files() {
        let path = unique_temp_dir();
        fs::write(path.join(".dotfile"), "").unwrap();
        fs::write(path.join("regular.txt"), "").unwrap();
        fs::write(path.join("NTUSER.DAT"), "").unwrap();
        set_system_and_hidden(&path.join("NTUSER.DAT"));
        let dir = Dir::read_dir(path.clone()).unwrap();

        // When all files are shown (-a / Dotfiles), but no_system=true:
        let names: Vec<_> = dir
            .files(
                ReadDirOptions {
                    dots: DotFilter::Dotfiles,
                    no_system: true,
                    ..Default::default()
                },
                None,
            )
            .map(|file| file.name)
            .collect();
        assert!(names.contains(&".dotfile".to_string()));
        assert!(names.contains(&"regular.txt".to_string()));
        assert!(!names.contains(&"NTUSER.DAT".to_string()));
        let _ = fs::remove_dir_all(path);
    }
}

/// The type `readdir` reported, but only when it is one worth keeping.
///
/// Reading the type out of the directory entry saves a stat per file, which is
/// worth having: almost every entry in a listing is a directory, a regular
/// file or a symlink. Some filesystems, though, fill the field in wrongly
/// rather than admitting they do not know — CIFS reports every directory as a
/// FIFO, which is why GNU `ls` re-checks with `statx`.
///
/// So the three ordinary kinds are taken at their word and anything else is
/// dropped, leaving `File` to stat the entry when it needs the answer. The
/// extra stat only falls on FIFOs, sockets and device nodes, which are rare
/// enough that the saving this is protecting stays intact.
pub(crate) fn type_worth_trusting(file_type: io::Result<fs::FileType>) -> Option<fs::FileType> {
    let file_type = file_type.ok()?;
    let ordinary = file_type.is_dir() || file_type.is_file() || file_type.is_symlink();
    ordinary.then_some(file_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File as StdFile;
    use std::io::Write;

    struct TestDir {
        _temp: tempfile::TempDir,
        path: PathBuf,
    }

    impl TestDir {
        fn new(name: &str) -> Self {
            let temp = tempfile::Builder::new()
                .prefix(&format!("lez_test_dir_{name}_"))
                .tempdir()
                .unwrap();
            let path = temp.path().to_path_buf();
            Self { _temp: temp, path }
        }

        fn create_file(&self, name: &str) -> PathBuf {
            let file_path = self.path.join(name);
            let mut file = StdFile::create(&file_path).unwrap();
            file.write_all(b"test").unwrap();
            file_path
        }
    }

    /// Look up one entry by name and hand back what `readdir` said about it,
    /// after the policy has had its say.
    fn reported_type(dir: &Path, name: &str) -> Option<fs::FileType> {
        let entry = fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.file_name() == name)
            .unwrap_or_else(|| panic!("{name} should be in the directory"));
        type_worth_trusting(entry.file_type())
    }

    #[test]
    fn the_ordinary_kinds_are_taken_at_their_word() {
        let test_dir = TestDir::new("trusted_types");
        test_dir.create_file("regular.txt");
        fs::create_dir(test_dir.path.join("subdir")).unwrap();

        assert!(
            reported_type(&test_dir.path, "regular.txt").is_some_and(|t| t.is_file()),
            "a regular file should not need a second look"
        );
        assert!(
            reported_type(&test_dir.path, "subdir").is_some_and(|t| t.is_dir()),
            "a directory should not need a second look"
        );
    }

    /// The point of the whole thing: a type outside the ordinary three is
    /// dropped rather than believed, because CIFS reports directories as
    /// FIFOs. `File` stats the entry instead, which is where the real answer
    /// comes from.
    #[test]
    #[cfg(unix)]
    fn an_exotic_kind_is_dropped_so_the_entry_gets_stated() {
        use std::ffi::CString;

        let test_dir = TestDir::new("exotic_types");
        let fifo = test_dir.path.join("pipe");
        let c_path = CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: the path is a valid C string pointing inside a directory we
        // just created, and 0o644 is a valid mode.
        if unsafe { libc::mkfifo(c_path.as_ptr(), 0o644) } != 0 {
            eprintln!("skipped: this filesystem will not hold a FIFO");
            return;
        }

        assert!(
            reported_type(&test_dir.path, "pipe").is_none(),
            "a FIFO from readdir is a hint, not an answer"
        );

        // And the answer is still correct once something stats it.
        let file = crate::fs::File::from_args(fifo, None, None, false, false, false, None);
        assert!(file.is_pipe(), "the stat should still see a FIFO");
    }

    /// The policy is only worth anything if the listing actually applies it,
    /// and that cannot be shown by what the listing prints — every filesystem
    /// reachable from a test tells the truth in `d_type`. What can be shown is
    /// that the answer was not cached: a `File` the directory hands over for a
    /// FIFO carries no filetype yet, so whatever asks will stat it, while an
    /// ordinary file carries the one `readdir` already gave.
    #[test]
    #[cfg(unix)]
    fn the_listing_does_not_cache_an_exotic_kind() {
        use std::ffi::CString;

        let test_dir = TestDir::new("uncached_types");
        test_dir.create_file("regular.txt");
        let fifo = test_dir.path.join("pipe");
        let c_path = CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: as above — a valid C string under a directory we just made.
        if unsafe { libc::mkfifo(c_path.as_ptr(), 0o644) } != 0 {
            eprintln!("skipped: this filesystem will not hold a FIFO");
            return;
        }

        let dir = Dir::read_dir(test_dir.path.clone()).unwrap();
        let files: Vec<_> = dir
            .files(
                ReadDirOptions {
                    dots: DotFilter::JustFiles,
                    ..Default::default()
                },
                None,
            )
            .collect();

        let pipe = files.iter().find(|f| f.name == "pipe").expect("the FIFO");
        let regular = files
            .iter()
            .find(|f| f.name == "regular.txt")
            .expect("the regular file");

        assert!(
            pipe.filetype.get().is_none(),
            "readdir's answer for a FIFO should not have been kept"
        );
        assert!(
            regular.filetype.get().is_some(),
            "readdir's answer for a regular file should have been kept"
        );
    }

    #[test]
    fn test_dir_contains_finds_existing_file() {
        let test_dir = TestDir::new("contains_existing");
        let file_a = test_dir.create_file("foo.txt");
        let _file_b = test_dir.create_file("bar.rs");

        let dir = Dir::read_dir(test_dir.path.clone()).unwrap();
        assert!(dir.contains(&file_a));
    }

    #[test]
    fn test_dir_contains_returns_false_for_missing_file() {
        let test_dir = TestDir::new("contains_nonexistent");
        let _file_a = test_dir.create_file("foo.txt");

        let dir = Dir::read_dir(test_dir.path.clone()).unwrap();
        let non_existent = test_dir.path.join("nonexistent.txt");
        assert!(!dir.contains(&non_existent));
    }

    #[test]
    fn test_dir_contains_cache_invalidation_on_reread() {
        let test_dir = TestDir::new("cache_invalidation");
        let file_a = test_dir.create_file("foo.txt");

        let mut dir = Dir::read_dir(test_dir.path.clone()).unwrap();
        assert!(dir.contains(&file_a));

        let file_b = test_dir.path.join("bar.txt");
        // Verify before creation: false and cached
        assert!(!dir.contains(&file_b));

        // Now create file_b on disk
        test_dir.create_file("bar.txt");

        // Before re-read, dir.contains(&file_b) is still false because of cache
        assert!(!dir.contains(&file_b));

        // Re-read directory
        dir.read().unwrap();

        // After re-read, cache must be invalidated and contain file_b
        assert!(dir.contains(&file_b));
        assert!(dir.contains(&file_a));
    }

    #[test]
    fn test_dir_new_then_read() {
        let test_dir = TestDir::new("new_then_read");
        let file_a = test_dir.create_file("a.txt");

        let mut dir = Dir::new(test_dir.path.clone());
        assert!(!dir.contains(&file_a));

        dir.read().unwrap();
        assert!(dir.contains(&file_a));
    }

    #[test]
    fn test_empty_dir_contains_returns_false() {
        let test_dir = TestDir::new("empty_dir");
        let dir = Dir::read_dir(test_dir.path.clone()).unwrap();
        assert!(!dir.contains(&test_dir.path.join("anything.txt")));
    }

    #[test]
    fn test_dir_contains_multiple_lookups() {
        let test_dir = TestDir::new("multiple_lookups");
        let file_a = test_dir.create_file("main.tex");
        let file_b = test_dir.create_file("main.log");
        let file_c = test_dir.create_file("main.aux");

        let dir = Dir::read_dir(test_dir.path.clone()).unwrap();
        assert!(dir.contains(&file_a));
        assert!(dir.contains(&file_b));
        assert!(dir.contains(&file_c));
        assert!(!dir.contains(&test_dir.path.join("main.toc")));
        assert!(!dir.contains(&test_dir.path.join("other.tex")));
    }
}
