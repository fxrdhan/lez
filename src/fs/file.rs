// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
//! Files, and methods and fields to access their metadata.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::FileType;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::str;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{self, AtomicU8};
use std::time::SystemTime;

use jiff::Timestamp;

use log::{debug, error, trace};
use std::sync::LazyLock;

use crate::fs::dir::Dir;
use crate::fs::feature::xattr;
use crate::fs::feature::xattr::{Attribute, FileAttributes};
use crate::fs::fields as f;
use crate::fs::fields::SecurityContextType;
use crate::fs::recursive_size::RecursiveSize;

use super::mounts::{EmptyDirProbe, EmptyDirProbeDecision, MountedFs};
use super::mounts::{all_mounts, mount_point_names};

/// Default Windows `PATHEXT` extensions used when the environment variable is
/// unset.
pub const DEFAULT_WINDOWS_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

/// Parses a Windows semicolon-separated `PATHEXT` value (e.g.
/// `.COM;.EXE;.BAT;.CMD`) into uppercase extension names without leading dots.
/// Falls back to [`DEFAULT_WINDOWS_PATHEXT`] when `raw` is `None` or non-UTF-8.
#[must_use]
pub fn parse_pathext(raw: Option<&OsStr>) -> HashSet<String> {
    let value = raw
        .and_then(OsStr::to_str)
        .unwrap_or(DEFAULT_WINDOWS_PATHEXT);
    value
        .split(';')
        .filter_map(|entry| entry.strip_prefix('.').map(str::to_ascii_uppercase))
        .collect()
}

/// What identifies a directory in [`DIRECTORY_SIZE_CACHE`].
///
/// The key must not hold the directory open, as a `same_file::Handle`
/// would: that costs one descriptor per directory ever sized. Without an
/// open handle, though, the device and inode only name a directory while it
/// exists; once it is removed the kernel can give its inode to a new one,
/// and a process that lists more than once would be handed the old total.
/// So the path it was sized under and its change time are part of the key
/// as well: a directory that inherits the inode somewhere else, or at the
/// same path after the clock has moved on, does not match. Elsewhere the
/// path and the creation and modification times play the same part.
#[derive(PartialEq, Eq, Hash)]
struct DirIdentity {
    path: PathBuf,
    #[cfg(unix)]
    inode: (u64, u64),
    #[cfg(unix)]
    changed: (i64, i64),
    #[cfg(not(unix))]
    stamps: (Option<SystemTime>, Option<SystemTime>),
}

// Maps a (directory identity, shows_dotfiles, one_file_system) => (size_in_bytes, size_in_blocks)
// For windows, size_in_blocks is always 0
type DirectorySizes = HashMap<(DirIdentity, bool, bool), (u64, u64)>;

// Mutex::new is const but HashMap::new is not const requiring us to use lazy
// initialization.
static DIRECTORY_SIZE_CACHE: LazyLock<Mutex<DirectorySizes>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The cache identity of the directory at `path`, following symlinks the
/// way opening it would.
fn directory_identity(path: &Path) -> Option<DirIdentity> {
    let md = std::fs::metadata(path).ok()?;
    Some(DirIdentity {
        path: path.to_path_buf(),
        #[cfg(unix)]
        inode: (md.dev(), md.ino()),
        #[cfg(unix)]
        changed: (md.ctime(), md.ctime_nsec()),
        #[cfg(not(unix))]
        stamps: (md.created().ok(), md.modified().ok()),
    })
}

/// A **File** is a wrapper around one of Rust’s `PathBuf` values, along with
/// associated data about the file.
///
/// Each file is definitely going to have its filename displayed at least
/// once, have its file extension extracted at least once, and have its metadata
/// information queried at least once, so it makes sense to do all this at the
/// start and hold on to all the information.
/// `points_to_dir` has not been worked out yet.
const POINTS_TO_DIR_UNKNOWN: u8 = 0;
/// `points_to_dir` was worked out and the answer was no.
const POINTS_TO_DIR_NO: u8 = 1;
/// `points_to_dir` was worked out and the answer was yes.
const POINTS_TO_DIR_YES: u8 = 2;

/// `is_empty_dir` has not been worked out yet.
const EMPTY_DIR_UNKNOWN: u8 = 0;
/// `is_empty_dir` was worked out and the answer was no.
const EMPTY_DIR_NO: u8 = 1;
/// `is_empty_dir` was worked out and the answer was yes.
const EMPTY_DIR_YES: u8 = 2;

/// `is_dataless` has not been worked out yet.
const DATALESS_UNKNOWN: u8 = 0;
/// `is_dataless` was worked out and the answer was no.
const DATALESS_NO: u8 = 1;
/// `is_dataless` was worked out and the answer was yes.
const DATALESS_YES: u8 = 2;

/// macOS synthetic file flag (`SF_DATALESS`) marking online-only cloud
/// placeholders (iCloud Drive, FileProvider mounts such as Google Drive,
/// OneDrive, Dropbox). Defined in `<sys/stat.h>` under `SF_SYNTHETIC` and
/// not exported by `libc` 0.2.192.
pub const SF_DATALESS: u32 = 0x4000_0000;

/// Returns whether a BSD `st_flags` bitmask carries [`SF_DATALESS`].
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[must_use]
pub(crate) const fn is_dataless_flags(flags: u32) -> bool {
    flags & SF_DATALESS != 0
}

/// Returns whether the filesystem entry at `path` itself (without following
/// symlinks) carries [`SF_DATALESS`] on macOS. Always `false` elsewhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[must_use]
pub fn is_path_dataless(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        std::fs::symlink_metadata(path).is_ok_and(|md| is_dataless_flags(md.st_flags()))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

/// How many links a chain may pass through before it is treated as broken.
///
/// macOS refuses to resolve a path through more than 32 links (Linux allows
/// 40), so lez never follows a chain further than the kernel would.
pub const MAX_SYMLINK_HOPS: usize = 32;

pub struct File<'dir> {
    /// The filename portion of this file’s path, including the extension.
    ///
    /// This is used to compare against certain filenames (such as checking if
    /// it’s “Makefile” or something) and to highlight only the filename in
    /// colour when displaying the path.
    pub name: String,

    /// The file’s name’s extension, if present, extracted from the name.
    ///
    /// This is queried many times over, so it’s worth caching it.
    pub ext: Option<String>,

    /// The path that begat this file.
    ///
    /// Even though the file’s name is extracted, the path needs to be kept
    /// around, as certain operations involve looking up the file’s absolute
    /// location (such as searching for compiled files) or using its original
    /// path (following a symlink).
    pub path: PathBuf,

    /// The cached filetype for this file
    pub filetype: OnceLock<Option<std::fs::FileType>>,

    /// A cached `metadata` (`stat`) call for this file.
    ///
    /// This too is queried multiple times, and is *not* cached by the OS, as
    /// it could easily change between invocations — but exa is so short-lived
    /// it’s better to just cache it.
    pub metadata: OnceLock<io::Result<std::fs::Metadata>>,

    /// A reference to the directory that contains this file, if any.
    ///
    /// Filenames that get passed in on the command-line directly will have no
    /// parent directory reference — although they technically have one on the
    /// filesystem, we’ll never need to look at it, so it’ll be `None`.
    /// However, *directories* that get passed in will produce files that
    /// contain a reference to it, which is used in certain operations (such
    /// as looking up compiled files).
    pub parent_dir: Option<&'dir Dir>,

    /// Whether this is one of the two `--all all` directories, `.` and `..`.
    ///
    /// Unlike all other entries, these are not returned as part of the
    /// directory’s children, and are in fact added specifically by exa; this
    /// means that they should be skipped when recursing.
    pub is_all_all: bool,

    /// Whether to dereference symbolic links when querying for information.
    ///
    /// For instance, when querying the size of a symbolic link, if
    /// dereferencing is enabled, the size of the target will be displayed
    /// instead.
    pub deref_links: bool,

    /// Whether recursive directory size traversal stays on one filesystem.
    pub one_file_system: bool,

    /// Whether to determine MIME types for styling decisions.
    pub mime_read_contents: bool,

    /// The active dotfile filter used for recursive directory size traversal.
    pub dot_filter: Option<super::DotFilter>,

    /// The recursive directory size when `total_size` is used.
    recursive_size: RecursiveSize,

    /// Whether this file — or, for a symlink, the file it points to — is a
    /// directory.
    ///
    /// Answering this for a symlink costs a `readlink` plus a `stat` on the
    /// target, and the directory-grouping sort asks it twice per comparison,
    /// so O(n log n) times over a listing. Caching turns that back into one
    /// lookup per file.
    ///
    /// A tri-state byte rather than a `OnceLock<bool>`, which is sixteen bytes
    /// and would grow every entry in a listing to save the same lookup. Two
    /// threads racing here both compute the same answer, so the store needs no
    /// ordering beyond `Relaxed`.
    points_to_dir: AtomicU8,

    /// Whether this directory is empty.
    ///
    /// Answering this requires querying `read_dir` when nlink <= 2, which
    /// is expensive on network and FUSE filesystems. Icons, details, and
    /// theme styling engines all query directory emptiness.
    /// Caching turns that into at most one lookup per directory.
    ///
    /// An atomic tri-state byte (EMPTY_DIR_UNKNOWN, EMPTY_DIR_NO, EMPTY_DIR_YES).
    is_empty_dir: AtomicU8,

    /// Whether this entry carries macOS `SF_DATALESS` (online-only cloud file
    /// or directory). Tri-state byte fitting in existing struct padding.
    is_dataless: AtomicU8,

    /// Lazily allocated cold caches so flat and unsorted listings keep `File` small.
    extra: OnceLock<Box<FileExtra>>,

    /// Where this file can be found from the working directory, when that is
    /// not `path`.
    ///
    /// Only symlink targets set it: their `path` is the text of the link,
    /// which is relative to the link’s directory, so every filesystem query
    /// on them goes through here instead (see [`File::fs_path`]).
    lookup_path: Option<Box<PathBuf>>,
}

#[derive(Default)]
struct FileExtra {
    extended_attributes: OnceLock<Vec<Attribute>>,
    absolute_path: OnceLock<Option<PathBuf>>,
    chain_end: OnceLock<Option<Box<File<'static>>>>,
    mimetype: OnceLock<Option<&'static str>>,
}

/// Windows has no `.` or `..` entry on disk: a path ending in one is resolved
/// by parsing the path, not by asking the filesystem. So `symlink_metadata(".")`
/// describes whatever the path collapses to — and when the working directory
/// was reached through a directory symlink, that is the link, not the directory
/// it points at. Listing then stops at a single `. -> target` row instead of
/// showing the contents. Following the link is the only way to describe where
/// we actually are.
///
/// Every other platform has a real entry to stat, and a link named `.` cannot
/// exist, so nothing changes there.
fn follow_instead_of_stating_the_link(path: &std::path::Path) -> bool {
    if !cfg!(windows) {
        return false;
    }
    matches!(
        path.components().next_back(),
        Some(std::path::Component::CurDir | std::path::Component::ParentDir)
    )
}

/// Result of checking whether a directory is empty under an [`EmptyDirProbe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyDirStatus {
    Empty,
    NotEmpty,
    Disabled,
    SkippedRemoteOrAutomount,
}

/// Construction options for [`File::with_options`].
#[derive(Debug, Default, Clone, Copy)]
pub struct FileOptions {
    pub deref_links: bool,
    pub total_size: bool,
    pub one_file_system: bool,
    pub mime_read_contents: bool,
    pub filetype: Option<std::fs::FileType>,
    pub dot_filter: Option<super::DotFilter>,
}

impl<'dir> File<'dir> {
    pub fn from_args<PD, FN>(
        path: PathBuf,
        parent_dir: PD,
        filename: FN,
        deref_links: bool,
        total_size: bool,
        mime_read_contents: bool,
        filetype: Option<std::fs::FileType>,
    ) -> File<'dir>
    where
        PD: Into<Option<&'dir Dir>>,
        FN: Into<Option<String>>,
    {
        Self::with_options(
            path,
            parent_dir,
            filename,
            FileOptions {
                deref_links,
                total_size,
                one_file_system: false,
                mime_read_contents,
                filetype,
                dot_filter: None,
            },
        )
    }

    pub fn with_options<PD, FN>(
        path: PathBuf,
        parent_dir: PD,
        filename: FN,
        opts: FileOptions,
    ) -> File<'dir>
    where
        PD: Into<Option<&'dir Dir>>,
        FN: Into<Option<String>>,
    {
        let FileOptions {
            deref_links,
            total_size,
            one_file_system,
            mime_read_contents,
            filetype,
            dot_filter,
        } = opts;
        let parent_dir = parent_dir.into();
        let name = filename.into().unwrap_or_else(|| File::filename(&path));
        let ext = File::ext_from_name(&name);

        let is_all_all = false;
        let recursive_size = if total_size {
            RecursiveSize::Unknown
        } else {
            RecursiveSize::None
        };

        debug!("deref_links {deref_links}");

        let filetype = match filetype {
            Some(f) => OnceLock::from(Some(f)),
            None => OnceLock::new(),
        };

        let mut file = File {
            name,
            ext,
            path,
            parent_dir,
            is_all_all,
            deref_links,
            recursive_size,
            filetype,
            one_file_system,
            mime_read_contents,
            dot_filter,
            metadata: OnceLock::new(),
            points_to_dir: AtomicU8::new(POINTS_TO_DIR_UNKNOWN),
            is_empty_dir: AtomicU8::new(EMPTY_DIR_UNKNOWN),
            is_dataless: AtomicU8::new(DATALESS_UNKNOWN),
            extra: OnceLock::new(),
            lookup_path: None,
        };

        if total_size {
            file.recursive_size = file.recursive_directory_size();
        }

        file
    }

    fn new_aa(
        path: PathBuf,
        parent_dir: &'dir Dir,
        name: &'static str,
        total_size: bool,
        mime_read_contents: bool,
        dot_filter: Option<super::DotFilter>,
        one_file_system: bool,
    ) -> File<'dir> {
        let ext = File::ext_from_name(name);

        let is_all_all = true;
        let parent_dir = Some(parent_dir);
        let recursive_size = if total_size {
            RecursiveSize::Unknown
        } else {
            RecursiveSize::None
        };

        let mut file = File {
            name: name.into(),
            ext,
            path,
            parent_dir,
            is_all_all,
            deref_links: false,
            recursive_size,
            one_file_system,
            mime_read_contents,
            dot_filter,
            metadata: OnceLock::new(),
            points_to_dir: AtomicU8::new(POINTS_TO_DIR_UNKNOWN),
            is_empty_dir: AtomicU8::new(EMPTY_DIR_UNKNOWN),
            is_dataless: AtomicU8::new(DATALESS_UNKNOWN),
            extra: OnceLock::new(),
            lookup_path: None,
            filetype: OnceLock::new(),
        };

        if total_size {
            file.recursive_size = file.recursive_directory_size();
        }

        file
    }

    #[must_use]
    pub fn new_aa_current(
        parent_dir: &'dir Dir,
        total_size: bool,
        mime_read_contents: bool,
        dot_filter: Option<super::DotFilter>,
    ) -> File<'dir> {
        Self::new_aa_current_xdev(
            parent_dir,
            total_size,
            mime_read_contents,
            dot_filter,
            false,
        )
    }

    #[must_use]
    pub(crate) fn new_aa_current_xdev(
        parent_dir: &'dir Dir,
        total_size: bool,
        mime_read_contents: bool,
        dot_filter: Option<super::DotFilter>,
        one_file_system: bool,
    ) -> File<'dir> {
        File::new_aa(
            parent_dir.path.clone(),
            parent_dir,
            ".",
            total_size,
            mime_read_contents,
            dot_filter,
            one_file_system,
        )
    }

    #[must_use]
    pub fn new_aa_parent(
        path: PathBuf,
        parent_dir: &'dir Dir,
        _total_size: bool,
        mime_read_contents: bool,
        dot_filter: Option<super::DotFilter>,
    ) -> File<'dir> {
        File::new_aa(
            path,
            parent_dir,
            "..",
            false,
            mime_read_contents,
            dot_filter,
            false,
        )
    }

    /// A file’s name is derived from its string. This needs to handle directories
    /// such as `/` or `..`, which have no `file_name` component. So instead, just
    /// use the last component as the name.
    ///
    /// # Examples
    /// ```
    /// use std::path::Path;
    /// use lez::fs::File;
    ///
    /// assert_eq!(File::filename(Path::new("src/main.rs")), "main.rs");
    /// assert_eq!(File::filename(Path::new("deep/nested/dir/")), "dir");
    /// ```
    #[must_use]
    pub fn filename(path: &Path) -> String {
        if let Some(back) = path.components().next_back() {
            back.as_os_str().to_string_lossy().to_string()
        } else {
            // use the path as fallback
            error!("Path {path:?} has no last component");
            path.display().to_string()
        }
    }

    /// This file's name as the filesystem has it, for printing.
    ///
    /// `name` holds U+FFFD in place of each byte that is part of no
    /// character. That is right for sorting and for matching, and wrong for
    /// printing, since the bytes cannot be had back from it. The path still
    /// holds them, so a name that lost some is taken from there.
    #[must_use]
    pub fn name_os(&self) -> &OsStr {
        if self.name.contains(char::REPLACEMENT_CHARACTER)
            && let Some(raw) = self.path.components().next_back()
            && let raw = raw.as_os_str()
            && raw.to_str().is_none()
            && raw.to_string_lossy() == self.name
        {
            raw
        } else {
            OsStr::new(&self.name)
        }
    }

    /// Extract an extension from a file path, if one is present, in lowercase.
    ///
    /// The extension is the series of characters after the last dot. This
    /// deliberately counts dotfiles, so the “.git” folder has the extension “git”.
    ///
    /// ASCII lowercasing is used because these extensions are only compared
    /// against a pre-compiled list of extensions which are known to only exist
    /// within ASCII, so it’s alright.
    fn ext_from_name(name: &str) -> Option<String> {
        name.rfind('.').map(|p| name[p + 1..].to_ascii_lowercase())
    }

    fn ext(path: &Path) -> Option<String> {
        let name = path.file_name()?;
        Self::ext_from_name(&name.to_string_lossy())
    }

    /// The path to hand to the filesystem when asking about this file.
    #[must_use]
    pub fn fs_path(&self) -> &Path {
        self.lookup_path.as_deref().unwrap_or(&self.path)
    }

    /// Read the extended attributes of a file path.
    fn gather_extended_attributes(&self) -> Vec<Attribute> {
        if xattr::ENABLED {
            let attributes = if self.deref_links {
                self.fs_path().attributes()
            } else {
                self.fs_path().symlink_attributes()
            };
            match attributes {
                Ok(xattrs) => xattrs,
                Err(e) => {
                    error!(
                        "Error looking up extended attributes for {}: {}",
                        self.fs_path().display(),
                        e
                    );
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        }
    }

    fn filetype(&self) -> Option<&std::fs::FileType> {
        self.filetype
            .get_or_init(|| self.metadata().as_ref().ok().map(|md| md.file_type()))
            .as_ref()
    }

    fn extra(&self) -> &FileExtra {
        self.extra.get_or_init(|| Box::new(FileExtra::default()))
    }

    pub fn mimetype(&self) -> Option<&'static str> {
        *self.extra().mimetype.get_or_init(|| {
            if let Some(filetype) = self.filetype()
                && filetype.is_file()
                && self.mime_read_contents
                && !self.is_dataless()
            {
                debug!("Mimetype reading file {:?}", self.fs_path());
                return tree_magic_mini::from_filepath(self.fs_path()).inspect(|mimetype| {
                    debug!("Mimetype {:?} file {:?}", mimetype, self.fs_path());
                });
            }
            None
        })
    }

    pub fn metadata(&self) -> Result<&std::fs::Metadata, &io::Error> {
        self.metadata
            .get_or_init(|| {
                debug!("Statting file {:?}", self.fs_path());
                if follow_instead_of_stating_the_link(self.fs_path()) {
                    return std::fs::metadata(self.fs_path());
                }
                std::fs::symlink_metadata(self.fs_path())
            })
            .as_ref()
    }

    /// Get the extended attributes of a file path on demand.
    pub fn extended_attributes(&self) -> &Vec<Attribute> {
        self.extra()
            .extended_attributes
            .get_or_init(|| self.gather_extended_attributes())
    }

    /// Whether this file has any extended attributes without fetching their full values.
    pub fn has_xattrs(&self) -> bool {
        use crate::fs::feature::xattr::FileAttributes;
        if !xattr::ENABLED {
            return false;
        }
        if let Some(xattrs) = self.extra.get().and_then(|e| e.extended_attributes.get()) {
            return !xattrs.is_empty();
        }
        if self.deref_links {
            self.fs_path().has_attributes()
        } else {
            self.fs_path().has_symlink_attributes()
        }
    }

    /// Probes both extended attributes (`@`) and ACL presence (`+`).
    pub fn extended_hints(&self, ignore_selinux_only: bool) -> xattr::ExtendedHints {
        if !xattr::ENABLED {
            return xattr::ExtendedHints::default();
        }
        #[cfg(target_os = "linux")]
        if let Some(xattrs) = self.extra.get().and_then(|e| e.extended_attributes.get()) {
            let mut hints = xattr::ExtendedHints::default();
            for attr in xattrs {
                if xattr::is_acl_xattr_name(&attr.name) {
                    hints.acl = true;
                } else if ignore_selinux_only && attr.name == "security.selinux" {
                    continue;
                } else {
                    hints.xattrs = true;
                }
            }
            return hints;
        }
        xattr::probe_hints(self.fs_path(), self.deref_links, ignore_selinux_only)
    }

    /// Reads human-readable ACL entries (currently macOS extended ACLs).
    pub fn acl_entries(&self) -> Vec<String> {
        xattr::acl_entries(self.fs_path(), self.deref_links)
    }

    /// Whether this file is a directory on the filesystem.
    pub fn is_directory(&self) -> bool {
        self.filetype().is_some_and(std::fs::FileType::is_dir)
    }

    /// Whether this entry is an online-only cloud placeholder (`SF_DATALESS`
    /// on macOS). When `--dereference` is active on a symlink, follows the
    /// link chain to inspect the target; otherwise checks the entry's own
    /// `lstat` flags. Always `false` on non-macOS platforms unless overridden
    /// in unit tests.
    #[must_use]
    pub fn is_dataless(&self) -> bool {
        if let Some(target) = self.dereferenced() {
            return target.is_dataless();
        }
        match self.is_dataless.load(atomic::Ordering::Relaxed) {
            DATALESS_NO => return false,
            DATALESS_YES => return true,
            _ => {}
        }
        #[cfg(target_os = "macos")]
        let answer = {
            use std::os::macos::fs::MetadataExt;
            self.metadata()
                .is_ok_and(|md| is_dataless_flags(md.st_flags()))
        };
        #[cfg(not(target_os = "macos"))]
        let answer = false;
        self.is_dataless.store(
            if answer { DATALESS_YES } else { DATALESS_NO },
            atomic::Ordering::Relaxed,
        );
        answer
    }

    /// Whether this entry is dataless using only already-cached `is_dataless`
    /// or `metadata` state, issuing zero syscalls. Used when directory
    /// probing is disabled (`--probe-empty-dirs=never` / `LEZ_NO_EMPTY_DIR_ICON`).
    #[must_use]
    pub(crate) fn is_dataless_if_cached(&self) -> bool {
        if let Some(target) = self.dereferenced() {
            return target.is_dataless_if_cached();
        }
        match self.is_dataless.load(atomic::Ordering::Relaxed) {
            DATALESS_NO => return false,
            DATALESS_YES => return true,
            _ => {}
        }
        #[cfg(target_os = "macos")]
        if let Some(Ok(md)) = self.metadata.get() {
            use std::os::macos::fs::MetadataExt;
            let answer = is_dataless_flags(md.st_flags());
            self.is_dataless.store(
                if answer { DATALESS_YES } else { DATALESS_NO },
                atomic::Ordering::Relaxed,
            );
            return answer;
        }
        false
    }

    #[cfg(test)]
    pub fn set_dataless_for_test(&self, dataless: bool) {
        self.is_dataless.store(
            if dataless { DATALESS_YES } else { DATALESS_NO },
            atomic::Ordering::Relaxed,
        );
    }

    /// Whether this file is a `.git` directory.
    #[must_use]
    pub fn is_git_dir(&self) -> bool {
        self.name == ".git"
    }

    /// Whether this file is a directory, or a symlink pointing to a directory.
    pub fn points_to_directory(&self) -> bool {
        // Both of these are already answered by the cached `filetype`, so
        // they cost nothing and settle the question for everything that is
        // not a symlink -- which is nearly every entry in a listing. Reaching
        // for the cache first would tax them for a saving they never collect.
        if self.is_directory() {
            return true;
        }
        if !self.is_link() {
            return false;
        }

        // Only symlinks get this far, and only they pay a `readlink` plus a
        // `stat` on the target, so only they carry the cache.
        match self.points_to_dir.load(atomic::Ordering::Relaxed) {
            POINTS_TO_DIR_NO => return false,
            POINTS_TO_DIR_YES => return true,
            _ => {}
        }

        let answer = self.chain_end().is_some_and(File::is_directory);

        self.points_to_dir.store(
            if answer {
                POINTS_TO_DIR_YES
            } else {
                POINTS_TO_DIR_NO
            },
            atomic::Ordering::Relaxed,
        );
        answer
    }

    /// Initializes a new `Dir` object using the `PathBuf` of
    /// the current file. It does not perform any validation to check if the
    /// file is actually a directory. To verify that, use `is_directory()`.
    pub fn to_dir(&self) -> Dir {
        trace!("read_dir: initializing dir from path");
        Dir::new(self.path.clone())
    }

    /// If this file is a directory on the filesystem, then clone its
    /// `PathBuf` for use in one of our own `Dir` values, and read a list of
    /// its contents.
    ///
    /// Returns an IO error upon failure, but this shouldn’t be used to check
    /// if a `File` is a directory or not! For that, just use `is_directory()`.
    pub fn read_dir(&self) -> io::Result<Dir> {
        trace!("read_dir: reading dir");
        Dir::read_dir(self.path.clone())
    }

    /// Whether this file is a regular file on the filesystem — that is, not a
    /// directory, a link, or anything else treated specially.
    pub fn is_file(&self) -> bool {
        self.filetype().is_some_and(std::fs::FileType::is_file)
    }

    /// Whether this file is both a regular file *and* executable for the
    /// current user. An executable file has a different purpose from an
    /// executable directory, so they should be highlighted differently.
    #[cfg(unix)]
    pub fn is_executable_file(&self) -> bool {
        let bit = modes::USER_EXECUTE;
        if !self.is_file() {
            return false;
        }
        let Ok(md) = self.metadata() else {
            return false;
        };
        (md.permissions().mode() & bit) == bit
    }

    #[cfg(unix)]
    pub fn is_setuid(&self) -> bool {
        self.metadata()
            .is_ok_and(|md| md.permissions().mode() & modes::SETUID != 0)
    }

    #[cfg(unix)]
    pub fn is_setgid(&self) -> bool {
        self.metadata()
            .is_ok_and(|md| md.permissions().mode() & modes::SETGID != 0)
    }

    #[cfg(unix)]
    pub fn is_sticky(&self) -> bool {
        self.metadata()
            .is_ok_and(|md| md.permissions().mode() & modes::STICKY != 0)
    }

    #[cfg(unix)]
    pub fn is_other_writable(&self) -> bool {
        self.metadata()
            .is_ok_and(|md| md.permissions().mode() & modes::OTHER_WRITE != 0)
    }

    /// Windows edition: a regular file is “executable” when its extension
    /// matches one of the default Windows executable extensions
    /// (`.COM;.EXE;.BAT;.CMD`). Prefer [`Self::is_executable_file_with_pathext`]
    /// when a caller-supplied `PATHEXT` set is available.
    #[cfg(windows)]
    pub fn is_executable_file(&self) -> bool {
        self.is_executable_file_with_pathext(None)
    }

    /// Cross-platform executable check that uses Unix permission bits on Unix
    /// and a caller-supplied `PATHEXT` extension set on Windows (defaulting to
    /// `.COM;.EXE;.BAT;.CMD` when `pathext` is `None`).
    #[must_use]
    pub fn is_executable_file_with_pathext(
        &self,
        pathext: Option<&std::collections::HashSet<String>>,
    ) -> bool {
        #[cfg(unix)]
        {
            let _ = pathext;
            self.is_executable_file()
        }
        #[cfg(windows)]
        {
            if !self.is_file() {
                return false;
            }
            let Some(ext) = self.ext.as_ref() else {
                return false;
            };
            match pathext {
                Some(set) => set.contains(&ext.to_ascii_uppercase()),
                None => ["COM", "EXE", "BAT", "CMD"]
                    .iter()
                    .any(|default_ext| ext.eq_ignore_ascii_case(default_ext)),
            }
        }
    }

    /// Whether this directory is a Btrfs subvolume: subvolumes always carry
    /// inode number 256 (BTRFS_FIRST_FREE_OBJECTID) and live on a btrfs
    /// filesystem. Non-Linux platforms never report one.
    #[cfg(target_os = "linux")]
    pub fn is_btrfs_subvolume(&self) -> bool {
        const BTRFS_FIRST_FREE_OBJECTID: u64 = 256;
        self.is_directory() && self.is_btrfs() && self.inode().0 == BTRFS_FIRST_FREE_OBJECTID
    }

    #[cfg(not(target_os = "linux"))]
    pub fn is_btrfs_subvolume(&self) -> bool {
        false
    }

    /// Walks up the ancestor chain against the mount table, then falls back
    /// to `statfs`, to decide whether this path lives on btrfs.
    #[cfg(target_os = "linux")]
    fn is_btrfs(&self) -> bool {
        use std::os::unix::ffi::OsStrExt;

        const BTRFS_FSTYPE_NAME: &str = "btrfs";

        let start = self
            .absolute_path()
            .map_or_else(|| self.fs_path(), PathBuf::as_path);
        for part in start.ancestors() {
            if let Some(mount) = all_mounts().get(part) {
                return mount.fstype == BTRFS_FSTYPE_NAME;
            }
        }

        let mut out = std::mem::MaybeUninit::<libc::statfs>::uninit();
        let path = match std::ffi::CString::new(self.fs_path().as_os_str().as_bytes()) {
            Ok(path) => path,
            Err(_) => return false,
        };
        // SAFETY: `out` is a valid, correctly-sized location for statfs to
        // initialise; errno is the only error channel.
        let result = unsafe { libc::statfs(path.as_ptr(), out.as_mut_ptr()) };

        // The constant is a signed word. So is `f_type` under glibc, but
        // under musl it is an unsigned one, and the two do not compare.
        #[cfg(target_env = "musl")]
        let btrfs = libc::BTRFS_SUPER_MAGIC.cast_unsigned();
        #[cfg(not(target_env = "musl"))]
        let btrfs = libc::BTRFS_SUPER_MAGIC;

        if result != 0 {
            return false;
        }
        // SAFETY: `libc::statfs` returned 0 above, so the kernel has fully
        // initialized `out`.
        unsafe { out.assume_init() }.f_type == btrfs
    }

    /// Whether this file carries Linux file capabilities, which `LS_COLORS`
    /// colours through its `ca` entry. Only asked when a style was set for it,
    /// because answering costs a syscall.
    #[must_use]
    pub fn has_capabilities(&self) -> bool {
        xattr::has_capabilities(self.fs_path())
    }

    /// Whether this file is a symlink on the filesystem.
    pub fn is_link(&self) -> bool {
        self.filetype().is_some_and(FileType::is_symlink)
    }

    /// Whether this file is a named pipe on the filesystem.
    #[cfg(unix)]
    pub fn is_pipe(&self) -> bool {
        self.filetype().is_some_and(FileTypeExt::is_fifo)
    }

    #[cfg(not(unix))]
    pub fn is_pipe(&self) -> bool {
        false
    }

    /// Whether this file is a char device on the filesystem.
    #[cfg(unix)]
    pub fn is_char_device(&self) -> bool {
        self.filetype().is_some_and(FileTypeExt::is_char_device)
    }

    #[cfg(not(unix))]
    pub fn is_char_device(&self) -> bool {
        false
    }

    /// Whether this file is a block device on the filesystem.
    #[cfg(unix)]
    pub fn is_block_device(&self) -> bool {
        self.filetype().is_some_and(FileTypeExt::is_block_device)
    }

    #[cfg(not(unix))]
    pub fn is_block_device(&self) -> bool {
        false
    }

    /// Whether this file is a socket on the filesystem.
    #[cfg(unix)]
    pub fn is_socket(&self) -> bool {
        self.filetype().is_some_and(FileTypeExt::is_socket)
    }

    #[cfg(not(unix))]
    pub fn is_socket(&self) -> bool {
        false
    }

    /// Determine the full path resolving all symbolic links on demand.
    pub fn absolute_path(&self) -> Option<&PathBuf> {
        self.extra()
            .absolute_path
            .get_or_init(|| {
                if self.is_link() && self.link_target().is_broken() {
                    // std::fs::canonicalize requires every component, the
                    // last one included, to exist.
                    self.path_with_resolved_parent()
                } else {
                    std::fs::canonicalize(&self.path).ok()
                }
            })
            .as_ref()
    }

    /// This file’s absolute path with its parent directory resolved but its
    /// own name left alone, so a symlink keeps its name instead of turning
    /// into its target. A file in the working directory has an empty parent,
    /// which `canonicalize` rejects, so `.` is resolved in its place.
    pub fn path_with_resolved_parent(&self) -> Option<PathBuf> {
        let parent = match self.path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        std::fs::canonicalize(parent)
            .ok()
            .map(|parent| parent.join(&self.name))
    }

    /// Whether this file is a mount point
    pub fn is_mount_point(&self) -> bool {
        if cfg!(not(any(target_os = "linux", target_os = "macos"))) || !self.is_directory() {
            return false;
        }
        let all_mounts = all_mounts();
        if !all_mounts.is_empty() {
            // Checked before turning the path into an absolute one, because
            // that costs a `canonicalize` per directory and this is the first
            // arm every file is matched against. A directory whose name is not
            // the name of any mount point cannot be one. A path with no last
            // component is the root, which the table may well hold, so that
            // one goes through to the lookup below.
            if let Some(name) = self.path.file_name()
                && !mount_point_names().contains(name)
            {
                return false;
            }
            return self
                .absolute_path()
                .is_some_and(|p| all_mounts.contains_key(p));
        }
        #[cfg(unix)]
        if let Ok(x) = std::fs::metadata(self.fs_path())
            && let Ok(y) = std::fs::metadata(self.fs_path().join(".."))
        {
            // .dev() is the traditional fallback used by mountpoint(1). Misses bind mounts.
            // .ino() detects the root directory, which parents itself and is always a mount
            return x.dev() != y.dev() || x.ino() == y.ino();
        }
        false
    }

    /// The filesystem device and type for a mount point
    pub fn mount_point_info(&self) -> Option<&MountedFs> {
        if cfg!(any(target_os = "linux", target_os = "macos")) {
            return self.absolute_path().and_then(|p| all_mounts().get(p));
        }
        None
    }

    /// Re-prefixes the path pointed to by this file, if it’s a symlink, to
    /// make it an absolute path that can be accessed from whichever
    /// directory exa is being run from.
    fn reorient_target_path(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(dir) = self.parent_dir {
            dir.join(path)
        } else if let Some(parent) = self.fs_path().parent() {
            parent.join(path)
        } else {
            self.fs_path().join(path)
        }
    }

    /// Again assuming this file is a symlink, follows that link and returns
    /// the result of following it.
    ///
    /// For a working symlink that the user is allowed to follow,
    /// this will be the `File` object at the other end, which can then have
    /// its name, colour, and other details read.
    ///
    /// For a broken symlink, returns where the file *would* be, if it
    /// existed. If this file cannot be read at all, returns the error that
    /// we got when we tried to read it.
    pub fn link_target(&self) -> FileTarget<'static> {
        // We need to be careful to treat the path actually pointed to by
        // this file — which could be absolute or relative — to the path
        // we actually look up and turn into a `File` — which needs to be
        // absolute to be accessible from any directory.
        debug!("Reading link {:?}", self.fs_path());
        let path = match std::fs::read_link(self.fs_path()) {
            Ok(p) => p,
            Err(e) => return FileTarget::Err(e),
        };

        // A symlink with an empty target is always broken. We must check
        // this before calling reorient_target_path, because joining an
        // empty path with the parent directory would resolve to the parent
        // itself, incorrectly treating the broken symlink as a directory.
        if path.as_os_str().is_empty() {
            return FileTarget::Broken(path);
        }

        let absolute_path = self.reorient_target_path(&path);

        // `symlink_metadata`, so a target that is itself a link is seen as
        // one and `link_target_recurse` can carry on from it.
        match std::fs::symlink_metadata(&absolute_path) {
            Ok(metadata) => {
                let ext = File::ext(&path);
                let name = File::filename(&path);
                let extra = OnceLock::from(Box::new(FileExtra {
                    absolute_path: OnceLock::from(Some(absolute_path.clone())),
                    ..FileExtra::default()
                }));
                let file = File {
                    parent_dir: None,
                    path,
                    ext,
                    filetype: OnceLock::from(Some(metadata.file_type())),
                    metadata: OnceLock::from(Ok(metadata)),
                    name,
                    is_all_all: false,
                    deref_links: self.deref_links,
                    points_to_dir: AtomicU8::new(POINTS_TO_DIR_UNKNOWN),
                    is_empty_dir: AtomicU8::new(EMPTY_DIR_UNKNOWN),
                    is_dataless: AtomicU8::new(DATALESS_UNKNOWN),
                    extra,
                    lookup_path: Some(Box::new(absolute_path)),
                    recursive_size: RecursiveSize::None,
                    one_file_system: self.one_file_system,
                    mime_read_contents: self.mime_read_contents,
                    dot_filter: self.dot_filter,
                };
                FileTarget::Ok(Box::new(file))
            }
            Err(e) => {
                error!("Error following link {:?}: {:#?}", path, e);
                FileTarget::Broken(path)
            }
        }
    }

    /// The file at the end of this symlink’s chain, followed once and kept.
    ///
    /// Returns `None` when this is not a link and when the chain is broken,
    /// loops, or is too long to follow.
    pub fn chain_end(&self) -> Option<&File<'static>> {
        if !self.is_link() {
            return None;
        }
        self.extra()
            .chain_end
            .get_or_init(|| match self.link_target_recurse() {
                FileTarget::Ok(target) => Some(target),
                _ => None,
            })
            .as_deref()
    }

    /// The file at the end of this symlink’s chain when dereferencing is on.
    ///
    /// Returns `None` when dereferencing is off, when this is not a link, and
    /// when the chain is broken, so callers fall back to the link itself.
    pub(crate) fn dereferenced(&self) -> Option<&File<'static>> {
        if self.deref_links {
            self.chain_end()
        } else {
            None
        }
    }

    /// Assuming this file is a symlink, follows that link and any further
    /// links recursively, returning the result from following the trail.
    ///
    /// For a working symlink that the user is allowed to follow,
    /// this will be the `File` object at the other end, which can then have
    /// its name, colour, and other details read.
    ///
    /// For a broken symlink, returns where the file *would* be, if it
    /// existed. If this file cannot be read at all, returns the error that
    /// we got when we tried to read it.
    ///
    /// A chain that comes back to a link it already passed through, or that
    /// is longer than `MAX_SYMLINK_HOPS`, is reported as broken.
    pub fn link_target_recurse(&self) -> FileTarget<'static> {
        let mut visited = HashSet::new();
        visited.insert(self.fs_path().to_path_buf());

        let mut target = self.link_target();
        for _ in 1..MAX_SYMLINK_HOPS {
            match target {
                FileTarget::Ok(f) if f.is_link() => {
                    if !visited.insert(f.fs_path().to_path_buf()) {
                        return FileTarget::Broken(f.path.clone());
                    }
                    target = f.link_target();
                }
                other => return other,
            }
        }
        match target {
            FileTarget::Ok(f) if f.is_link() => FileTarget::Broken(f.path.clone()),
            other => other,
        }
    }

    /// This file’s number of hard links.
    ///
    /// It also reports whether this is both a regular file, and a file with
    /// multiple links. This is important, because a file with multiple links
    /// is uncommon, while you come across directories and other types
    /// with multiple links much more often. Thus, it should get highlighted
    /// more attentively.
    #[cfg(unix)]
    pub fn links(&self) -> f::Links {
        if let Some(target) = self.dereferenced() {
            return target.links();
        }
        let count = self.metadata().map_or(0, MetadataExt::nlink);

        f::Links {
            count,
            multiple: self.is_file() && count > 1,
        }
    }

    /// This file’s inode.
    #[cfg(unix)]
    pub fn inode(&self) -> f::Inode {
        if let Some(target) = self.dereferenced() {
            return target.inode();
        }
        f::Inode(self.metadata().map_or(0, MetadataExt::ino))
    }

    /// This actual size the file takes up on disk, in bytes.
    #[cfg(unix)]
    pub fn blocksize(&self) -> f::Blocksize {
        if self.deref_links && self.is_link() {
            self.dereferenced()
                .map_or(f::Blocksize::None, File::blocksize)
        } else if self.is_directory() {
            let md = self.metadata();
            self.recursive_size.map_or(f::Blocksize::None, |_, blocks| {
                f::Blocksize::Some(f::AllocatedSize {
                    bytes: blocks.saturating_mul(512),
                    blocks,
                    block_size: md.map_or(0, std::os::unix::fs::MetadataExt::blksize),
                })
            })
        } else if self.is_file() {
            // Note that metadata.blocks returns the number of blocks
            // for 512 byte blocks according to the POSIX standard
            // even though the physical block size may be different.
            if let Ok(md) = self.metadata() {
                use std::os::unix::fs::MetadataExt;
                let blocks = md.blocks();
                let block_size = md.blksize();
                f::Blocksize::Some(f::AllocatedSize {
                    bytes: blocks.saturating_mul(512),
                    blocks,
                    block_size,
                })
            } else {
                f::Blocksize::Some(f::AllocatedSize {
                    bytes: 0,
                    blocks: 0,
                    block_size: 0,
                })
            }
        } else {
            // directory or symlinks
            f::Blocksize::None
        }
    }

    /// The ID of the user that own this file. If dereferencing links, the links
    /// may be broken, in which case `None` will be returned.
    #[cfg(unix)]
    pub fn user(&self) -> Option<f::User> {
        if self.is_link() && self.deref_links {
            return self.dereferenced().and_then(File::user);
        }
        Some(f::User(self.metadata().map_or(0, MetadataExt::uid)))
    }

    /// The ID of the group that owns this file.
    #[cfg(unix)]
    pub fn group(&self) -> Option<f::Group> {
        if self.is_link() && self.deref_links {
            return self.dereferenced().and_then(File::group);
        }
        Some(f::Group(self.metadata().map_or(0, MetadataExt::gid)))
    }

    /// This file’s size, if it’s a regular file.
    ///
    /// For directories, the recursive size or no size is given depending on
    /// flags. Although they do have a size on some filesystems, I’ve never
    /// looked at one of those numbers and gained any information from it.
    ///
    /// Block and character devices return their device IDs, because they
    /// usually just have a file size of zero.
    ///
    /// Links will return the size of their target (recursively through other
    /// links) if dereferencing is enabled, otherwise None.
    pub fn size(&self) -> f::Size {
        if self.deref_links && self.is_link() {
            return self.dereferenced().map_or(f::Size::None, File::size);
        }

        if self.is_directory() {
            return self
                .recursive_size
                .map_or(f::Size::None, |bytes, _| f::Size::Some(bytes));
        }

        #[cfg(unix)]
        if self.is_char_device() || self.is_block_device() {
            let device_id = self.metadata().map_or(0, MetadataExt::rdev);

            // MacOS and Linux have different arguments and return types for the
            // functions major and minor.  On Linux the try_into().unwrap() and
            // the "as u32" cast are not needed.  We turn off the warning to
            // allow it to compile cleanly on Linux.
            //
            // On illumos and Solaris, major and minor are extern "C" fns and
            // therefore unsafe; on other platforms the functions are defined as
            // macros and copied as const fns in the libc crate.
            #[allow(trivial_numeric_casts, unused_unsafe)]
            #[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
            {
                let device_id = device_id.try_into().unwrap_or(0);
                // SAFETY: `libc::major` takes a `dev_t` by value and performs
                // pure bit extraction with no pointer dereferences or preconditions.
                let major = unsafe { libc::major(device_id) as u32 };
                // SAFETY: `libc::minor` takes a `dev_t` by value and performs
                // pure bit extraction with no pointer dereferences or preconditions.
                let minor = unsafe { libc::minor(device_id) as u32 };
                return f::Size::DeviceIDs(f::DeviceIDs { major, minor });
            }
        }

        if self.is_file() {
            return f::Size::Some(self.metadata().map_or(0, std::fs::Metadata::len));
        }

        f::Size::None // symlink
    }

    /// Calculate the total directory size recursively.  If not a directory `None`
    /// will be returned.  The directory size is cached for recursive directory
    /// listing.
    fn recursive_directory_size(&self) -> RecursiveSize {
        if !self.is_directory() || self.is_dataless() {
            return if self.is_directory() {
                RecursiveSize::Unknown
            } else {
                RecursiveSize::None
            };
        }

        let dot_filter = self.dot_filter.unwrap_or(super::DotFilter::Dotfiles);
        let shows_dotfiles = dot_filter.shows_dotfiles();
        // Without an identity the size is computed but not cached: sharing
        // one key between every directory that could not be identified would
        // hand one directory's total to the next.
        let cache_key =
            directory_identity(self.fs_path()).map(|id| (id, shows_dotfiles, self.one_file_system));

        if let Some(key) = &cache_key
            && let Some(size) = DIRECTORY_SIZE_CACHE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(key)
        {
            return RecursiveSize::Some(size.0, size.1);
        }

        let mut visited = HashSet::new();
        #[cfg(unix)]
        let root_dev = self
            .metadata()
            .ok()
            .map(|md| {
                visited.insert((md.dev(), md.ino()));
                md.dev()
            })
            .filter(|_| self.one_file_system);
        #[cfg(not(unix))]
        let root_dev: Option<u64> = {
            visited.insert(self.fs_path().to_path_buf());
            None
        };

        let Ok(dir) = Dir::read_dir(self.fs_path().to_path_buf()) else {
            return RecursiveSize::Unknown;
        };

        let (size, blocks) = dir.calculate_recursive_size(
            &mut visited,
            dot_filter,
            self.mime_read_contents,
            root_dev,
        );

        if let Some(key) = cache_key {
            DIRECTORY_SIZE_CACHE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(key, (size, blocks));
        }
        RecursiveSize::Some(size, blocks)
    }

    /// Returns the same value as `self.metadata.len()` or the recursive size
    /// of a directory when `total_size` is used.
    #[inline]
    pub fn length(&self) -> u64 {
        self.recursive_size.unwrap_bytes_or({
            self.dereferenced()
                .unwrap_or(self)
                .metadata()
                .map_or(0, std::fs::Metadata::len)
        })
    }

    /// Is the file is using recursive size calculation
    #[inline]
    pub fn is_recursive_size(&self) -> bool {
        !self.recursive_size.is_none()
    }

    /// Determines if the directory is empty or not.
    ///
    /// For Unix platforms, this function first checks the link count to quickly
    /// determine non-empty directories. On most UNIX filesystems the link count
    /// is two plus the number of subdirectories. If the link count is less than
    /// or equal to 2, it then checks the directory contents to determine if
    /// it's truly empty. The naive approach used here checks the contents
    /// directly, as certain filesystems make it difficult to infer emptiness
    /// based on directory size alone.
    ///
    /// For Windows platforms, this function checks the directory contents directly
    /// to determine if it's empty. Since certain filesystems on Windows make it
    /// challenging to infer emptiness based on directory size, this approach is used.
    ///
    /// Results are cached atomically in `self.is_empty_dir` to eliminate
    /// redundant `read_dir` syscalls when icons, details, or themes query
    /// directory emptiness.
    pub fn is_empty_dir(&self) -> bool {
        self.is_empty_dir_with(&EmptyDirProbe::Auto)
    }

    /// Checks whether this directory is empty under the given [`EmptyDirProbe`] policy.
    #[must_use]
    pub fn is_empty_dir_with(&self, probe: &EmptyDirProbe) -> bool {
        matches!(self.empty_dir_status(probe), EmptyDirStatus::Empty)
    }

    /// Returns the detailed [`EmptyDirStatus`] under the given [`EmptyDirProbe`] policy.
    #[must_use]
    pub fn empty_dir_status(&self, probe: &EmptyDirProbe) -> EmptyDirStatus {
        self.empty_dir_status_with(probe, super::mounts::is_on_remote_or_automount)
    }

    pub(crate) fn empty_dir_status_with(
        &self,
        probe: &EmptyDirProbe,
        is_remote: impl FnOnce(&std::path::Path) -> bool,
    ) -> EmptyDirStatus {
        if matches!(probe, EmptyDirProbe::Never) {
            return EmptyDirStatus::Disabled;
        }

        match self.is_empty_dir.load(atomic::Ordering::Acquire) {
            EMPTY_DIR_NO => return EmptyDirStatus::NotEmpty,
            EMPTY_DIR_YES => return EmptyDirStatus::Empty,
            _ => {}
        }

        if !self.is_directory() {
            self.is_empty_dir
                .store(EMPTY_DIR_NO, atomic::Ordering::Release);
            return EmptyDirStatus::NotEmpty;
        }

        match probe.decide_with(self.fs_path(), is_remote) {
            EmptyDirProbeDecision::Disabled => return EmptyDirStatus::Disabled,
            EmptyDirProbeDecision::SkippedRemoteOrAutomount => {
                return EmptyDirStatus::SkippedRemoteOrAutomount;
            }
            EmptyDirProbeDecision::Probe => {}
        }

        if self.is_dataless() {
            self.is_empty_dir
                .store(EMPTY_DIR_NO, atomic::Ordering::Release);
            return EmptyDirStatus::NotEmpty;
        }

        #[cfg(unix)]
        let is_empty = if self.metadata().map_or(0, MetadataExt::nlink) > 2 {
            // Directories will have a link count of two if they do not have any subdirectories.
            // The '.' entry is a link to itself and the '..' is a link to the parent directory.
            // A subdirectory will have a link to its parent directory increasing the link count
            // above two.  This will avoid the expensive read_dir call below when a directory
            // has subdirectories.
            false
        } else {
            self.is_empty_directory()
        };

        #[cfg(not(unix))]
        let is_empty = self.is_empty_directory();

        let state = if is_empty {
            EMPTY_DIR_YES
        } else {
            EMPTY_DIR_NO
        };
        self.is_empty_dir.store(state, atomic::Ordering::Release);
        if is_empty {
            EmptyDirStatus::Empty
        } else {
            EmptyDirStatus::NotEmpty
        }
    }

    /// Checks the contents of the directory to determine if it's empty.
    ///
    /// This function avoids counting '.' and '..' when determining if the directory is
    /// empty. If any other entries are found, it returns `false`.
    ///
    /// The naive approach, as one would think that this info may have been cached.
    /// but as mentioned in the size function comment above, different filesystems
    /// make it difficult to get any info about a dir by it's size, so this may be it.
    fn is_empty_directory(&self) -> bool {
        trace!("is_empty_directory: reading dir");
        // One entry settles it, so read lazily and stop there. Going through
        // `Dir` looked equivalent — it also only takes the first entry — but
        // `Dir::read_dir` collects the whole directory before handing anything
        // back, so answering "is this empty" for a directory of a hundred
        // thousand files read all hundred thousand. That is the cost behind
        // the reports of icons being slow on network and fuse mounts.
        //
        // `read_dir` never yields `.` or `..`, which is the filter `Dir` was
        // being asked for here.
        match std::fs::read_dir(self.fs_path()) {
            Ok(mut entries) => entries.next().is_none(),
            Err(_) => false,
        }
    }

    /// Converts a `SystemTime` to a `Timestamp` without panicking, or to
    /// `None` when it falls outside the years -9999 to 9999.
    ///
    /// Fixes #655 and #667 in `Self::modified_time`, `Self::accessed_time` and
    /// `Self::created_time`. A time before the UNIX epoch converts too
    /// (#1668), so those files show their date rather than `-`.
    pub fn systemtime_to_timestamp(st: SystemTime) -> Option<Timestamp> {
        Timestamp::try_from(st).ok()
    }

    /// This file’s last modified timestamp, if available on this platform.
    pub fn modified_time(&self) -> Option<Timestamp> {
        if self.is_link() && self.deref_links {
            return self.dereferenced().and_then(File::modified_time);
        }
        self.metadata()
            .ok()
            .and_then(|md| md.modified().ok())
            .and_then(Self::systemtime_to_timestamp)
    }

    /// This file’s last changed timestamp, if available on this platform.
    #[cfg(unix)]
    pub fn changed_time(&self) -> Option<Timestamp> {
        if self.is_link() && self.deref_links {
            return self.dereferenced().and_then(File::changed_time);
        }
        let md = self.metadata();
        let nanos = i32::try_from(md.map_or(0, MetadataExt::ctime_nsec)).ok()?;
        Timestamp::new(md.map_or(0, MetadataExt::ctime), nanos).ok()
    }

    #[cfg(windows)]
    pub fn changed_time(&self) -> Option<Timestamp> {
        self.modified_time()
    }

    /// This file’s last accessed timestamp, if available on this platform.
    pub fn accessed_time(&self) -> Option<Timestamp> {
        if self.is_link() && self.deref_links {
            return self.dereferenced().and_then(File::accessed_time);
        }
        self.metadata()
            .ok()
            .and_then(|md| md.accessed().ok())
            .and_then(Self::systemtime_to_timestamp)
    }

    /// This file’s created timestamp, if available on this platform.
    pub fn created_time(&self) -> Option<Timestamp> {
        if self.is_link() && self.deref_links {
            return self.dereferenced().and_then(File::created_time);
        }
        let btime = self.metadata().ok()?.created().ok()?;
        Self::systemtime_to_timestamp(btime)
    }

    /// This file’s ‘type’.
    ///
    /// This is used a the leftmost character of the permissions column.
    /// The file type can usually be guessed from the colour of the file, but
    /// ls puts this character there.
    #[cfg(unix)]
    pub fn type_char(&self) -> f::Type {
        if let Some(target) = self.dereferenced() {
            return target.type_char();
        }
        if self.is_file() {
            f::Type::File
        } else if self.is_directory() {
            f::Type::Directory
        } else if self.is_pipe() {
            f::Type::Pipe
        } else if self.is_link() {
            f::Type::Link
        } else if self.is_char_device() {
            f::Type::CharDevice
        } else if self.is_block_device() {
            f::Type::BlockDevice
        } else if self.is_socket() {
            f::Type::Socket
        } else {
            f::Type::Special
        }
    }

    #[cfg(windows)]
    pub fn type_char(&self) -> f::Type {
        if let Some(target) = self.dereferenced() {
            return target.type_char();
        }
        if self.is_file() {
            f::Type::File
        } else if self.is_directory() {
            f::Type::Directory
        } else {
            f::Type::Special
        }
    }

    /// This file’s permissions, with flags for each bit.
    #[cfg(unix)]
    pub fn permissions(&self) -> Option<f::Permissions> {
        // A broken chain falls through to the link’s own permissions, as
        // they would be shown without dereferencing.
        if let Some(target) = self.dereferenced() {
            return target.permissions();
        }
        let bits = self.metadata().map_or(0, MetadataExt::mode);
        let has_bit = |bit| bits & bit == bit;

        Some(f::Permissions {
            user_read: has_bit(modes::USER_READ),
            user_write: has_bit(modes::USER_WRITE),
            user_execute: has_bit(modes::USER_EXECUTE),

            group_read: has_bit(modes::GROUP_READ),
            group_write: has_bit(modes::GROUP_WRITE),
            group_execute: has_bit(modes::GROUP_EXECUTE),

            other_read: has_bit(modes::OTHER_READ),
            other_write: has_bit(modes::OTHER_WRITE),
            other_execute: has_bit(modes::OTHER_EXECUTE),

            sticky: has_bit(modes::STICKY),
            setgid: has_bit(modes::SETGID),
            setuid: has_bit(modes::SETUID),
        })
    }

    #[cfg(windows)]
    pub fn attributes(&self) -> Option<f::Attributes> {
        let bits = self.metadata().ok()?.file_attributes();
        let has_bit = |bit| bits & bit == bit;

        // https://docs.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants
        Some(f::Attributes {
            directory: has_bit(0x10),
            archive: has_bit(0x20),
            readonly: has_bit(0x1),
            hidden: has_bit(0x2),
            system: has_bit(0x4),
            reparse_point: has_bit(0x400),
        })
    }

    /// This file’s security context field.
    #[cfg(target_os = "linux")]
    pub fn security_context(&self) -> f::SecurityContext<'_> {
        use std::borrow::Cow;

        let context = match self
            .extended_attributes()
            .iter()
            .find(|a| a.name == "security.selinux")
        {
            Some(attr) => match &attr.value {
                None => SecurityContextType::None,
                Some(value) => match str::from_utf8(value) {
                    Ok(v) => {
                        let raw = v.trim_end_matches(char::from(0));
                        if let Some(trans) =
                            crate::fs::feature::xattr::translate_selinux_context(raw)
                        {
                            SecurityContextType::SELinux(Cow::Owned(trans))
                        } else {
                            SecurityContextType::SELinux(Cow::Borrowed(raw))
                        }
                    }
                    Err(_) => SecurityContextType::None,
                },
            },
            None => SecurityContextType::None,
        };

        f::SecurityContext { context }
    }

    /// SELinux is Linux's alone, so elsewhere a file has no context, and
    /// nothing is read to find that out.
    #[cfg(not(target_os = "linux"))]
    pub fn security_context(&self) -> f::SecurityContext<'_> {
        f::SecurityContext {
            context: SecurityContextType::None,
        }
    }

    /// User file flags.
    #[cfg(any(
        target_os = "macos",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly"
    ))]
    pub fn flags(&self) -> f::Flags {
        #[cfg(target_os = "dragonfly")]
        use std::os::dragonfly::fs::MetadataExt;
        #[cfg(target_os = "freebsd")]
        use std::os::freebsd::fs::MetadataExt;
        #[cfg(target_os = "macos")]
        use std::os::macos::fs::MetadataExt;
        #[cfg(target_os = "netbsd")]
        use std::os::netbsd::fs::MetadataExt;
        #[cfg(target_os = "openbsd")]
        use std::os::openbsd::fs::MetadataExt;
        f::Flags(
            self.metadata()
                .map(MetadataExt::st_flags)
                .unwrap_or_default(),
        )
    }

    #[cfg(target_os = "linux")]
    pub fn flags(&self) -> f::Flags {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        // Skip non-dereferenced symlinks and non-regular/non-directory entries (FIFOs, sockets, devices)
        // to prevent unwanted blocking, side effects, or ELOOP.
        if (!self.deref_links && self.is_link()) || (!self.is_file() && !self.is_directory()) {
            return f::Flags(0);
        }

        let Ok(c_path) = CString::new(self.fs_path().as_os_str().as_bytes()) else {
            return f::Flags(0);
        };

        // SAFETY: `c_path` is a valid NUL-terminated `CString` and the flags
        // (`O_RDONLY | O_NONBLOCK | O_CLOEXEC | O_NOFOLLOW`) do not require a
        // variadic mode argument.
        let fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC | libc::O_NOFOLLOW,
            )
        };

        if fd < 0 {
            return f::Flags(0);
        }

        // FS_IOC_GETFLAGS = _IOR('f', 1, long)
        #[cfg(target_env = "musl")]
        type IoctlReq = libc::c_int;
        #[cfg(not(target_env = "musl"))]
        type IoctlReq = libc::c_ulong;

        const FS_IOC_GETFLAGS: IoctlReq = {
            const SIZE: usize = std::mem::size_of::<libc::c_long>();
            ((2u32 << 30) | ((b'f' as u32) << 8) | 1u32 | ((SIZE as u32) << 16)) as IoctlReq
        };

        let mut raw_flags: libc::c_long = 0;
        // SAFETY: `fd` is an open descriptor checked `>= 0` above, and
        // `FS_IOC_GETFLAGS` writes a `c_long` into the aligned `&mut raw_flags`.
        let ret = unsafe { libc::ioctl(fd, FS_IOC_GETFLAGS, &mut raw_flags) };
        // SAFETY: `fd` is owned exclusively by this function and is never used
        // again after closing.
        unsafe {
            libc::close(fd);
        }

        if ret == 0 {
            f::Flags(raw_flags as f::flag_t)
        } else {
            f::Flags(0)
        }
    }

    #[cfg(windows)]
    pub fn flags(&self) -> f::Flags {
        f::Flags(self.metadata().map_or(0, |md| md.file_attributes()))
    }

    #[cfg(not(any(
        target_os = "macos",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly",
        target_os = "linux",
        target_os = "windows"
    )))]
    pub fn flags(&self) -> f::Flags {
        f::Flags(0)
    }

    #[cfg(unix)]
    pub fn permissions_plus(&self, hints: xattr::ExtendedHints) -> Option<f::PermissionsPlus> {
        self.permissions().map(|p| f::PermissionsPlus {
            file_type: self.type_char(),
            permissions: p,
            xattrs: hints.xattrs,
            acl: hints.acl,
            mount: self.is_mount_point(),
        })
    }

    #[allow(clippy::unnecessary_wraps)] // Needs to match Unix function
    #[cfg(windows)]
    pub fn permissions_plus(&self, hints: xattr::ExtendedHints) -> Option<f::PermissionsPlus> {
        Some(f::PermissionsPlus {
            file_type: self.type_char(),
            #[cfg(windows)]
            attributes: self.attributes()?,
            xattrs: hints.xattrs,
            acl: hints.acl,
            mount: false,
        })
    }
}

impl<'a> AsRef<File<'a>> for File<'a> {
    fn as_ref(&self) -> &File<'a> {
        self
    }
}

/// The result of following a symlink.
pub enum FileTarget<'dir> {
    /// The symlink pointed at a file that exists.
    Ok(Box<File<'dir>>),

    /// The symlink pointed at a file that does not exist. Holds the path
    /// where the file would be, if it existed.
    Broken(PathBuf),

    /// There was an IO error when following the link. This can happen if the
    /// file isn’t a link to begin with, but also if, say, we don’t have
    /// permission to follow it.
    Err(io::Error),
    // Err is its own variant, instead of having the whole thing be inside an
    // `io::Result`, because being unable to follow a symlink is not a serious
    // error — we just display the error message and move on.
}

impl FileTarget<'_> {
    /// Whether this link doesn’t lead to a file, for whatever reason. This
    /// gets used to determine how to highlight the link in grid views.
    #[must_use]
    pub fn is_broken(&self) -> bool {
        matches!(self, Self::Broken(_) | Self::Err(_))
    }
}

/// More readable aliases for the permission bits exposed by libc.
#[allow(trivial_numeric_casts)]
#[cfg(unix)]
mod modes {

    // The `libc::mode_t` type’s actual type varies, but the value returned
    // from `metadata.permissions().mode()` is always `u32`.
    pub type Mode = u32;

    pub const USER_READ: Mode = libc::S_IRUSR as Mode;
    pub const USER_WRITE: Mode = libc::S_IWUSR as Mode;
    pub const USER_EXECUTE: Mode = libc::S_IXUSR as Mode;

    pub const GROUP_READ: Mode = libc::S_IRGRP as Mode;
    pub const GROUP_WRITE: Mode = libc::S_IWGRP as Mode;
    pub const GROUP_EXECUTE: Mode = libc::S_IXGRP as Mode;

    pub const OTHER_READ: Mode = libc::S_IROTH as Mode;
    pub const OTHER_WRITE: Mode = libc::S_IWOTH as Mode;
    pub const OTHER_EXECUTE: Mode = libc::S_IXOTH as Mode;

    pub const STICKY: Mode = libc::S_ISVTX as Mode;
    pub const SETGID: Mode = libc::S_ISGID as Mode;
    pub const SETUID: Mode = libc::S_ISUID as Mode;
}

#[cfg(test)]
mod ext_test {
    use super::File;
    use std::path::Path;

    #[test]
    fn extension() {
        assert_eq!(Some("dat".to_string()), File::ext(Path::new("fester.dat")));
    }

    #[test]
    fn dotfile() {
        assert_eq!(Some("vimrc".to_string()), File::ext(Path::new(".vimrc")));
    }

    #[test]
    fn no_extension() {
        assert_eq!(None, File::ext(Path::new("jarlsberg")));
    }
}

#[cfg(test)]
mod filename_test {
    use super::File;
    use std::path::Path;

    #[test]
    fn file() {
        assert_eq!("fester.dat", File::filename(Path::new("fester.dat")));
    }

    #[test]
    fn no_path() {
        assert_eq!("foo.wha", File::filename(Path::new("/var/cache/foo.wha")));
    }

    #[test]
    fn here() {
        assert_eq!(".", File::filename(Path::new(".")));
    }

    #[test]
    fn there() {
        assert_eq!("..", File::filename(Path::new("..")));
    }

    #[test]
    fn everywhere() {
        assert_eq!("..", File::filename(Path::new("./..")));
    }

    #[test]
    #[cfg(unix)]
    fn topmost() {
        assert_eq!("/", File::filename(Path::new("/")));
    }
}

#[cfg(test)]
mod is_git_dir_test {
    use super::File;
    use std::path::PathBuf;

    #[test]
    fn test_is_git_dir() {
        let dotgit = File::from_args(PathBuf::from(".git"), None, None, false, false, false, None);
        assert!(dotgit.is_git_dir());

        let dotgithub = File::from_args(
            PathBuf::from(".github"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert!(!dotgithub.is_git_dir());

        let regular_file = File::from_args(
            PathBuf::from("main.rs"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert!(!regular_file.is_git_dir());

        let nested_dotgit = File::from_args(
            PathBuf::from("repo/.git"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert!(nested_dotgit.is_git_dir());
    }
}

#[cfg(test)]
#[cfg(unix)]
mod length_test {
    use super::File;
    use std::fs::File as StdFile;
    use std::io::Write;

    #[test]
    #[cfg(unix)]
    fn dereference_symlink_length() {
        let temp_dir = tempfile::Builder::new()
            .prefix("lez_test_deref_len_")
            .tempdir()
            .unwrap();

        let target_path = temp_dir.path().join("target.txt");
        let link_path = temp_dir.path().join("link.txt");

        let mut target_file = StdFile::create(&target_path).unwrap();
        target_file.write_all(b"hello world!").unwrap();
        drop(target_file);

        std::os::unix::fs::symlink(&target_path, &link_path).unwrap();

        let link_no_deref =
            File::from_args(link_path.clone(), None, None, false, false, false, None);
        let link_deref = File::from_args(link_path, None, None, true, false, false, None);

        assert_eq!(
            link_no_deref.length(),
            target_path.to_str().unwrap().len() as u64
        );
        assert_eq!(link_deref.length(), 12);
    }
}

#[cfg(test)]
mod systemtime_to_timestamp_test {
    use super::File;
    use jiff::ZonedDateTime;
    use jiff::tz::TimeZone;
    use std::time::{Duration, SystemTime};

    fn utc(st: SystemTime) -> ZonedDateTime {
        File::systemtime_to_timestamp(st)
            .expect("a time jiff holds")
            .to_zoned_datetime(TimeZone::UTC)
    }

    #[test]
    fn post_epoch() {
        // 2001-09-09T01:46:40 UTC == 1_000_000_000 seconds after the epoch.
        let st = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        let time = utc(st);
        assert_eq!(time.timestamp().as_second(), 1_000_000_000);
        assert_eq!(time.subsec_nanosecond(), 0);
        assert_eq!(time.year(), 2001);
    }

    #[test]
    fn epoch() {
        let time = utc(SystemTime::UNIX_EPOCH);
        assert_eq!(time.timestamp().as_second(), 0);
        assert_eq!(time.year(), 1970);
    }

    #[test]
    fn pre_epoch() {
        // #1668: a time before the UNIX epoch must still yield a real date
        // rather than `None` (which renders as `-`).
        let st = SystemTime::UNIX_EPOCH - Duration::from_secs(2_147_483_648);
        let time = utc(st);
        assert_eq!(time.timestamp().as_second(), -2_147_483_648);
        assert_eq!(time.subsec_nanosecond(), 0);
        assert_eq!(time.year(), 1901);
    }

    #[test]
    fn pre_epoch_subsecond() {
        // A pre-epoch time with a sub-second component reads on the clock as
        // the second before it plus a fraction: -10.25s is 23:59:49.75.
        let st = SystemTime::UNIX_EPOCH - Duration::new(10, 250_000_000);
        let time = utc(st);
        assert_eq!(time.timestamp().as_nanosecond(), -10_250_000_000);
        assert_eq!(
            (time.year(), time.hour(), time.minute(), time.second()),
            (1969, 23, 59, 49)
        );
        assert_eq!(time.subsec_nanosecond(), 750_000_000);
    }

    #[test]
    fn beyond_the_years_jiff_holds() {
        let st = SystemTime::UNIX_EPOCH + Duration::from_secs(400_000_000_000);
        assert_eq!(File::systemtime_to_timestamp(st), None);
    }
}

#[cfg(test)]
#[cfg(unix)]
mod broken_symlink_test {
    use super::*;
    use std::os::unix::fs as unix_fs;
    use std::path::PathBuf;

    fn make_file(path: PathBuf) -> File<'static> {
        File::from_args(path, None, None, false, false, false, None)
    }

    /// A symlink with an empty target should be treated as broken, not as
    /// pointing to a directory. Regression test for
    /// https://github.com/eza-community/eza/issues/1715
    ///
    /// Linux refuses to create such a link (`ENOENT`), so the case only
    /// exists, and is only tested, on macOS.
    #[test]
    #[cfg(target_os = "macos")]
    fn empty_target_symlink_is_not_directory() {
        let temp_dir = tempfile::Builder::new()
            .prefix("lez_test_empty_symlink_")
            .tempdir()
            .unwrap();

        let link_path = temp_dir.path().join("empty-link");
        unix_fs::symlink("", &link_path).expect("macOS allows a symlink with an empty target");

        let file = make_file(link_path);

        assert!(file.is_link(), "should be recognized as a symlink");
        assert!(
            !file.is_directory(),
            "should not be recognized as a directory"
        );
        assert!(
            !file.points_to_directory(),
            "broken symlink with empty target should not point to a directory"
        );

        let target = file.link_target();
        assert!(
            target.is_broken(),
            "symlink with empty target should be considered broken"
        );
    }

    /// A symlink whose target has been deleted should not be treated as a
    /// directory either.
    #[test]
    fn deleted_target_symlink_is_not_directory() {
        let temp_dir = tempfile::Builder::new()
            .prefix("lez_test_deleted_symlink_")
            .tempdir()
            .unwrap();

        let target_dir = temp_dir.path().join("target_dir");
        std::fs::create_dir(&target_dir).unwrap();

        let link_path = temp_dir.path().join("dir-link");
        unix_fs::symlink("target_dir", &link_path).unwrap();

        // Verify it initially points to a directory
        let file = make_file(link_path.clone());
        assert!(
            file.points_to_directory(),
            "should point to directory before deletion"
        );

        // Delete the target directory
        std::fs::remove_dir(&target_dir).unwrap();

        // Re-create File to clear cached state
        let file = make_file(link_path);
        assert!(file.is_link(), "should still be recognized as a symlink");
        assert!(
            !file.points_to_directory(),
            "broken symlink (deleted target) should not point to a directory"
        );

        let target = file.link_target();
        assert!(
            target.is_broken(),
            "symlink with deleted target should be considered broken"
        );
    }

    /// The answer is cached after the first call, and only for symlinks --
    /// the sort asks it O(n log n) times, so it must give the same answer
    /// every time rather than only the first.
    #[test]
    fn repeated_calls_agree_for_every_kind_of_entry() {
        let temp_dir = tempfile::Builder::new()
            .prefix("lez_test_ptd_cache_")
            .tempdir()
            .unwrap();

        let real_dir = temp_dir.path().join("real_dir");
        std::fs::create_dir(&real_dir).unwrap();
        let real_file = temp_dir.path().join("real_file");
        std::fs::write(&real_file, b"x").unwrap();

        let dir_link = temp_dir.path().join("dir_link");
        unix_fs::symlink(&real_dir, &dir_link).unwrap();
        let file_link = temp_dir.path().join("file_link");
        unix_fs::symlink(&real_file, &file_link).unwrap();

        for (path, expected) in [
            (real_dir, true),
            (real_file, false),
            (dir_link, true),
            (file_link, false),
        ] {
            let file = make_file(path.clone());
            for call in 0..4 {
                assert_eq!(
                    file.points_to_directory(),
                    expected,
                    "call {call} on {path:?} disagreed with the first"
                );
            }
        }
    }
}

#[cfg(all(test, unix))]
mod recursive_size_test {
    use super::File;
    use std::fs;

    fn temp_dir(label: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("lez_recsize_{label}_"))
            .tempdir()
            .unwrap()
    }

    #[test]
    fn total_size_is_stable_across_cache_hits() {
        let dir_guard = temp_dir("stable");
        let dir = dir_guard.path().to_path_buf();
        fs::write(dir.join("one.bin"), vec![0u8; 4096]).unwrap();
        fs::write(dir.join("two.bin"), vec![0u8; 1024]).unwrap();

        let file = File::from_args(dir.clone(), None, None, false, true, false, None);
        assert_eq!(file.length(), 5120);

        // Second construction must hit DIRECTORY_SIZE_CACHE and agree.
        let file2 = File::from_args(dir.clone(), None, None, false, true, false, None);
        assert_eq!(file2.length(), 5120);
    }

    /// ext4 and tmpfs hand a freed inode to the next directory created, so
    /// a cache keyed by inode alone gives the second directory the first
    /// one's total. Where inodes are not reused this checks less, but what
    /// it asserts is still true.
    #[test]
    fn a_new_directory_does_not_inherit_a_removed_ones_total() {
        let parent = temp_dir("reuse");
        for round in 0..20_usize {
            let removed = parent.path().join(format!("removed_{round}"));
            fs::create_dir(&removed).unwrap();
            fs::write(removed.join("data"), vec![0u8; 100]).unwrap();
            let file = File::from_args(removed.clone(), None, None, false, true, false, None);
            assert_eq!(file.length(), 100);
            fs::remove_dir_all(&removed).unwrap();

            let created = parent.path().join(format!("created_{round}"));
            fs::create_dir(&created).unwrap();
            fs::write(created.join("data"), vec![0u8; 7]).unwrap();
            let file = File::from_args(created.clone(), None, None, false, true, false, None);
            assert_eq!(file.length(), 7, "round {round}");
        }
    }

    #[test]
    fn plain_files_do_not_get_recursive_size() {
        let dir_guard = temp_dir("plain");
        let dir = dir_guard.path().to_path_buf();
        fs::write(dir.join("file.txt"), b"data").unwrap();

        let file = File::from_args(dir.join("file.txt"), None, None, false, true, false, None);
        assert_eq!(file.length(), 4);
    }

    #[test]
    fn parent_aa_does_not_calculate_parent_hierarchy_size() {
        use crate::fs::dir::Dir;
        use crate::fs::fields as f;

        let parent_guard = temp_dir("parent_aa_parent");
        let parent = parent_guard.path().to_path_buf();
        let child = parent.join("child");
        fs::create_dir_all(&child).unwrap();
        // 1MB file in parent
        fs::write(parent.join("huge_parent.bin"), vec![0u8; 1024 * 1024]).unwrap();
        // 1KB file in child
        fs::write(child.join("small_child.bin"), vec![0u8; 1024]).unwrap();

        let child_dir = Dir::read_dir(child.clone()).unwrap();
        let aa_parent_file = File::new_aa_parent(parent.clone(), &child_dir, true, false, None);

        assert!(!aa_parent_file.is_recursive_size());
        assert!(matches!(aa_parent_file.size(), f::Size::None));

        let aa_current_file = File::new_aa_current(&child_dir, true, false, None);
        assert!(aa_current_file.is_recursive_size());
        assert!(aa_current_file.length() >= 1024);
        assert!(aa_current_file.length() < 1024 * 1024);
    }

    #[test]
    fn dotfile_filter_synchronizes_with_recursive_size() {
        use crate::fs::DotFilter;

        let root_guard = temp_dir("dotfile_sync");
        let root = root_guard.path().to_path_buf();
        fs::write(root.join("visible.bin"), vec![0u8; 4096]).unwrap();
        fs::write(root.join(".hidden.bin"), vec![0u8; 8192]).unwrap();

        let hidden_subdir = root.join(".hidden_dir");
        fs::create_dir_all(&hidden_subdir).unwrap();
        fs::write(hidden_subdir.join("nested.bin"), vec![0u8; 16384]).unwrap();

        // Without dotfiles (DotFilter::JustFiles)
        let file_no_dots = File::with_options(
            root.clone(),
            None,
            None,
            super::FileOptions {
                total_size: true,
                dot_filter: Some(DotFilter::JustFiles),
                ..Default::default()
            },
        );
        assert_eq!(file_no_dots.length(), 4096);

        // With dotfiles (DotFilter::Dotfiles)
        let file_with_dots = File::with_options(
            root.clone(),
            None,
            None,
            super::FileOptions {
                total_size: true,
                dot_filter: Some(DotFilter::Dotfiles),
                ..Default::default()
            },
        );
        assert_eq!(file_with_dots.length(), 4096 + 8192 + 16384);
    }

    #[test]
    fn hardlinks_in_same_tree_are_deduplicated() {
        use crate::fs::DotFilter;

        let root_guard = temp_dir("hardlinks_dedup");
        let root = root_guard.path().to_path_buf();
        let file1 = root.join("file1.bin");
        fs::write(&file1, vec![0u8; 10000]).unwrap();

        let file1_hl = root.join("file1_hardlink.bin");
        fs::hard_link(&file1, &file1_hl).unwrap();

        let sub = root.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let file1_hl2 = sub.join("file1_hardlink2.bin");
        fs::hard_link(&file1, &file1_hl2).unwrap();

        let file2 = root.join("file2.bin");
        fs::write(&file2, vec![0u8; 5000]).unwrap();

        let file = File::with_options(
            root.clone(),
            None,
            None,
            super::FileOptions {
                total_size: true,
                dot_filter: Some(DotFilter::JustFiles),
                ..Default::default()
            },
        );
        assert_eq!(file.length(), 15000);
    }
}

#[cfg(all(test, unix))]
mod mime_type_test {
    use super::File;
    use std::fs;

    fn temp_dir(label: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("lez_mime_test_{label}_"))
            .tempdir()
            .unwrap()
    }

    #[test]
    fn test_file_mimetype_detection_when_enabled() {
        let dir_guard = temp_dir("enabled");
        let dir = dir_guard.path();
        let png_no_ext = dir.join("png_no_ext");
        fs::write(
            &png_no_ext,
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15c4",
        )
        .unwrap();

        let file_with_mime =
            File::from_args(png_no_ext.clone(), None, None, false, false, true, None);
        assert_eq!(file_with_mime.mimetype(), Some("image/png"));

        let file_without_mime = File::from_args(png_no_ext, None, None, false, false, false, None);
        assert_eq!(file_without_mime.mimetype(), None);
    }

    #[test]
    fn parse_pathext_parses_custom_and_default_extensions() {
        let defaults = super::parse_pathext(None);
        assert!(defaults.contains("EXE"));
        assert!(defaults.contains("BAT"));
        assert!(defaults.contains("COM"));
        assert!(defaults.contains("CMD"));
        assert!(!defaults.contains("TXT"));

        let custom = super::parse_pathext(Some(std::ffi::OsStr::new(".ps1;.Exe;no_dot;")));
        assert_eq!(custom.len(), 2);
        assert!(custom.contains("PS1"));
        assert!(custom.contains("EXE"));

        let empty = super::parse_pathext(Some(std::ffi::OsStr::new("")));
        assert!(empty.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn windows_executable_detection_uses_pathext() {
        let temp = tempfile::Builder::new()
            .prefix("lez_pathext_")
            .tempdir()
            .unwrap();
        let dir = temp.path();

        let exe = File::from_args(dir.join("app.EXE"), None, None, false, false, false, None);
        assert!(exe.is_executable_file(), "PATHEXT lists .EXE");

        let txt = File::from_args(dir.join("notes.txt"), None, None, false, false, false, None);
        assert!(!txt.is_executable_file());
    }
}

#[cfg(test)]
mod is_empty_dir_test {
    use super::File;
    use std::fs;
    use std::path::PathBuf;

    struct TempDir {
        _temp: tempfile::TempDir,
        path: PathBuf,
    }

    impl TempDir {
        fn new(tag: &str) -> Self {
            let temp = tempfile::Builder::new()
                .prefix(&format!("lez_empty_{tag}_"))
                .tempdir()
                .unwrap();
            let path = temp.path().to_path_buf();
            Self { _temp: temp, path }
        }

        fn file(self, name: &str) -> Self {
            fs::write(self.path.join(name), b"").unwrap();
            self
        }

        fn subdir(self, name: &str) -> Self {
            fs::create_dir(self.path.join(name)).unwrap();
            self
        }

        fn is_empty(&self) -> bool {
            File::from_args(self.path.clone(), None, None, false, false, false, None).is_empty_dir()
        }
    }

    #[test]
    fn an_empty_directory_is_empty() {
        assert!(TempDir::new("empty").is_empty());
    }

    #[test]
    fn one_file_is_enough_to_make_it_not_empty() {
        assert!(!TempDir::new("one_file").file("a").is_empty());
    }

    /// The check reads the directory itself rather than a filtered listing, so
    /// this is the case that would break if the filtering were wrong: a
    /// hidden file still counts.
    #[test]
    fn a_hidden_file_still_counts() {
        assert!(!TempDir::new("hidden").file(".hidden").is_empty());
    }

    #[test]
    fn a_subdirectory_counts_too() {
        assert!(!TempDir::new("subdir").subdir("inner").is_empty());
    }

    #[test]
    fn a_file_is_not_an_empty_directory() {
        let dir = TempDir::new("not_a_dir").file("a");
        let file = File::from_args(dir.path.join("a"), None, None, false, false, false, None);
        assert!(!file.is_empty_dir());
    }

    #[test]
    fn is_empty_dir_caches_result_atomically() {
        use super::{EMPTY_DIR_NO, EMPTY_DIR_UNKNOWN, EMPTY_DIR_YES};
        use std::sync::atomic::Ordering;

        let empty_dir = TempDir::new("caching_empty");
        let file = File::from_args(
            empty_dir.path.clone(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert_eq!(file.is_empty_dir.load(Ordering::Acquire), EMPTY_DIR_UNKNOWN);
        assert!(file.is_empty_dir());
        assert_eq!(file.is_empty_dir.load(Ordering::Acquire), EMPTY_DIR_YES);
        // Second call must return cached true
        assert!(file.is_empty_dir());

        let non_empty_dir = TempDir::new("caching_non_empty").file("test.txt");
        let file_non_empty = File::from_args(
            non_empty_dir.path.clone(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert_eq!(
            file_non_empty.is_empty_dir.load(Ordering::Acquire),
            EMPTY_DIR_UNKNOWN
        );
        assert!(!file_non_empty.is_empty_dir());
        assert_eq!(
            file_non_empty.is_empty_dir.load(Ordering::Acquire),
            EMPTY_DIR_NO
        );
        // Second call must return cached false
        assert!(!file_non_empty.is_empty_dir());
    }

    #[test]
    fn empty_dir_status_respects_probe_policy_on_remote_mounts() {
        use super::{EMPTY_DIR_UNKNOWN, EMPTY_DIR_YES, EmptyDirStatus};
        use crate::fs::mounts::{EmptyDirProbe, normalize_lexical};
        use std::sync::atomic::Ordering;

        let empty_dir = TempDir::new("probe_policy_empty");
        let file = File::from_args(
            empty_dir.path.clone(),
            None,
            None,
            false,
            false,
            false,
            None,
        );

        assert_eq!(
            file.empty_dir_status_with(&EmptyDirProbe::Never, |_| true),
            EmptyDirStatus::Disabled
        );
        assert_eq!(file.is_empty_dir.load(Ordering::Acquire), EMPTY_DIR_UNKNOWN);

        assert_eq!(
            file.empty_dir_status_with(&EmptyDirProbe::Auto, |_| true),
            EmptyDirStatus::SkippedRemoteOrAutomount
        );
        assert_eq!(file.is_empty_dir.load(Ordering::Acquire), EMPTY_DIR_UNKNOWN);

        let allowed = EmptyDirProbe::AutoWithPaths(vec![normalize_lexical(&empty_dir.path)]);
        assert_eq!(
            file.empty_dir_status_with(&allowed, |_| true),
            EmptyDirStatus::Empty
        );
        assert_eq!(file.is_empty_dir.load(Ordering::Acquire), EMPTY_DIR_YES);

        let fresh = File::from_args(
            empty_dir.path.clone(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert_eq!(
            fresh.empty_dir_status_with(&EmptyDirProbe::Always, |_| true),
            EmptyDirStatus::Empty
        );
        assert_eq!(fresh.is_empty_dir.load(Ordering::Acquire), EMPTY_DIR_YES);
        assert_eq!(
            fresh.empty_dir_status_with(&EmptyDirProbe::Never, |_| true),
            EmptyDirStatus::Disabled
        );
    }

    #[test]
    fn directory_size_cache_survives_mutex_poisoning() {
        use super::DIRECTORY_SIZE_CACHE;
        use std::panic::{AssertUnwindSafe, catch_unwind};

        // Intentionally poison DIRECTORY_SIZE_CACHE
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = DIRECTORY_SIZE_CACHE.lock().unwrap();
            panic!("forcing poison for test");
        }));

        assert!(DIRECTORY_SIZE_CACHE.is_poisoned());

        // Accessing cache with unwrap_or_else(PoisonError::into_inner) must succeed
        let cache = DIRECTORY_SIZE_CACHE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = cache.len();
    }
}

#[cfg(test)]
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod is_mount_point_test {
    use super::File;
    use std::path::PathBuf;

    fn mount_point(path: &str) -> bool {
        File::from_args(PathBuf::from(path), None, None, false, false, false, None).is_mount_point()
    }

    /// The root is in every mount table, and it is the one path with no last
    /// component — the case the name filter has to let through.
    #[test]
    fn the_root_is_a_mount_point() {
        assert!(mount_point("/"));
    }

    #[test]
    fn an_ordinary_directory_is_not() {
        let temp = tempfile::Builder::new()
            .prefix("lez_mount_")
            .tempdir()
            .unwrap();
        assert!(!mount_point(temp.path().to_str().unwrap()));
    }

    #[test]
    fn a_file_is_never_a_mount_point() {
        assert!(!mount_point("Cargo.toml"));
    }
}

#[cfg(test)]
mod dataless_tests {
    use super::*;

    #[test]
    fn dataless_flag_bitmask_checks() {
        assert!(!is_dataless_flags(0));
        assert!(is_dataless_flags(SF_DATALESS));
        assert!(is_dataless_flags(0x4000_0020)); // SF_DATALESS | UF_COMPRESSED
        assert!(is_dataless_flags(0x4000_0060)); // SF_DATALESS | UF_TRACKED | UF_COMPRESSED
        assert!(!is_dataless_flags(0x0000_8020)); // UF_HIDDEN | UF_COMPRESSED
    }

    #[test]
    fn dataless_empty_dir_skips_read_dir_and_honors_never() {
        let temp = tempfile::Builder::new()
            .prefix("lez_dataless_empty_")
            .tempdir()
            .unwrap();
        let file = File::from_args(
            temp.path().to_path_buf(),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        file.set_dataless_for_test(true);

        assert_eq!(
            file.empty_dir_status_with(&EmptyDirProbe::Never, |_| false),
            EmptyDirStatus::Disabled
        );
        assert_eq!(
            file.empty_dir_status_with(&EmptyDirProbe::Always, |_| false),
            EmptyDirStatus::NotEmpty
        );
        assert!(!file.is_empty_dir_with(&EmptyDirProbe::Always));
    }

    #[test]
    fn dataless_file_skips_mimetype_and_recursive_size() {
        let temp = tempfile::Builder::new()
            .prefix("lez_dataless_probes_")
            .tempdir()
            .unwrap();
        let png = temp.path().join("photo.png");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR").unwrap();

        let png_file = File::from_args(png, None, None, false, false, true, None);
        png_file.set_dataless_for_test(true);
        assert_eq!(png_file.mimetype(), None);

        let dir_path = temp.path().join("sub");
        std::fs::create_dir(&dir_path).unwrap();
        std::fs::write(dir_path.join("inner.txt"), b"hello").unwrap();
        let dir_file = File::from_args(dir_path, None, None, false, false, false, None);
        dir_file.set_dataless_for_test(true);
        assert!(matches!(
            dir_file.recursive_directory_size(),
            RecursiveSize::Unknown
        ));
    }

    #[test]
    fn dataless_dereferenced_symlink_follows_only_when_enabled() {
        #[cfg(unix)]
        {
            let temp = tempfile::Builder::new()
                .prefix("lez_dataless_link_")
                .tempdir()
                .unwrap();
            let target = temp.path().join("target.txt");
            std::fs::write(&target, b"abc").unwrap();
            let link = temp.path().join("link.txt");
            std::os::unix::fs::symlink(&target, &link).unwrap();

            let non_deref = File::from_args(link.clone(), None, None, false, false, false, None);
            non_deref.set_dataless_for_test(false);
            assert!(!non_deref.is_dataless());

            let deref = File::from_args(link, None, None, true, false, false, None);
            deref.set_dataless_for_test(true);
            deref.dereferenced().unwrap().set_dataless_for_test(false);
            assert!(!deref.is_dataless());
            deref.dereferenced().unwrap().set_dataless_for_test(true);
            assert!(deref.is_dataless());
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_dataless_local_paths_and_deadlock_kind() {
        let temp = tempfile::Builder::new()
            .prefix("lez_dataless_macos_")
            .tempdir()
            .unwrap();
        let path = temp.path().join("local.txt");
        std::fs::write(&path, b"local").unwrap();

        let file = File::from_args(path.clone(), None, None, false, false, false, None);
        assert!(!file.is_dataless());
        assert!(!is_path_dataless(&path));
        assert!(!is_path_dataless(temp.path()));

        assert_eq!(
            io::Error::from_raw_os_error(libc::EDEADLK).kind(),
            io::ErrorKind::Deadlock
        );
    }

    #[test]
    fn is_dataless_if_cached_never_stats_and_delegates_when_dereferenced() {
        let temp = tempfile::Builder::new()
            .prefix("lez_dataless_cached_")
            .tempdir()
            .unwrap();
        let dir_path = temp.path().join("plain_dir");
        std::fs::create_dir(&dir_path).unwrap();
        let dir_ft = std::fs::symlink_metadata(&dir_path).unwrap().file_type();

        let uncached = File::from_args(
            dir_path.clone(),
            None,
            None,
            false,
            false,
            false,
            Some(dir_ft),
        );
        assert!(!uncached.is_dataless_if_cached());
        assert!(uncached.metadata.get().is_none());

        uncached.set_dataless_for_test(true);
        assert!(uncached.is_dataless_if_cached());
        uncached.set_dataless_for_test(false);
        assert!(!uncached.is_dataless_if_cached());

        #[cfg(unix)]
        {
            let target = temp.path().join("target.txt");
            std::fs::write(&target, b"x").unwrap();
            let link_path = temp.path().join("link.txt");
            std::os::unix::fs::symlink(&target, &link_path).unwrap();
            let deref = File::from_args(link_path, None, None, true, false, false, None);
            assert!(!deref.is_dataless_if_cached());
            deref.dereferenced().unwrap().set_dataless_for_test(true);
            assert!(deref.is_dataless_if_cached());
        }
    }
}
