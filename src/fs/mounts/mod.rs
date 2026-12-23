// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux::mounts;
#[cfg(target_os = "macos")]
use macos::mounts;

/// Details of a mounted filesystem.
#[derive(Clone)]
pub struct MountedFs {
    pub dest: PathBuf,
    pub fstype: String,
    pub source: String,
}

#[derive(Debug)]
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub enum Error {
    #[cfg(target_os = "macos")]
    GetFSStatError(i32),
    #[cfg(target_os = "linux")]
    IOError(std::io::Error),
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl std::error::Error for Error {}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Allow unreachable_patterns for windows build
        match self {
            #[cfg(target_os = "macos")]
            Error::GetFSStatError(err) => write!(f, "getfsstat failed: {err}"),
            #[cfg(target_os = "linux")]
            Error::IOError(err) => write!(f, "failed to read /proc/mounts: {err}"),
        }
    }
}

// A lazily initialised static map of all mounted file systems.
//
// The map contains a mapping from the mounted directory path to the
// corresponding mount information. If there's an error retrieving the mount
// list or if we're not running on Linux or Mac, the map will be empty.
//
// Initialise this at application start so we don't have to look the details
// up for every directory. Ideally this would only be done if the --mounts
// option is specified which will be significantly easier once the move
// to `clap` is complete.
/// The last path component of every mount point, as a set.
///
/// A directory can only be a mount point if its name is the name of one, and
/// checking that costs nothing. Working it out the other way round — turning
/// the directory into an absolute path so it can be looked up — costs a
/// `canonicalize` for every directory in every listing, which is a syscall
/// round trip each on filesystems where that is expensive.
///
/// Canonicalising never renames the last component; it only resolves symlinks
/// among the ancestors, and a symlink is not reported as a directory in the
/// first place. So a name that is not in here cannot be a mount point.
pub(super) fn mount_point_names() -> &'static HashSet<OsString> {
    static NAMES: OnceLock<HashSet<OsString>> = OnceLock::new();

    NAMES.get_or_init(|| {
        all_mounts()
            .keys()
            .filter_map(|path| path.file_name().map(std::ffi::OsStr::to_os_string))
            .collect()
    })
}

pub(super) fn all_mounts() -> &'static HashMap<PathBuf, MountedFs> {
    static ALL_MOUNTS: OnceLock<HashMap<PathBuf, MountedFs>> = OnceLock::new();

    ALL_MOUNTS.get_or_init(|| {
        // Allow unused_mut for windows build
        #[allow(unused_mut)]
        let mut mount_map: HashMap<PathBuf, MountedFs> = HashMap::new();

        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Ok(mounts) = mounts() {
            for mount in mounts {
                mount_map.insert(mount.dest.clone(), mount);
            }
        }

        mount_map
    })
}

/// Whether a filesystem type represents an automount, network, or FUSE mount
/// where probing directory emptiness (`stat` / `read_dir`) may wake automounts
/// or stall on remote I/O.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
#[must_use]
pub(crate) fn is_remote_or_automount_fstype(fstype: &str) -> bool {
    let lower = fstype.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "autofs"
            | "autofs4"
            | "nfs"
            | "nfs4"
            | "cifs"
            | "smb"
            | "smbfs"
            | "sshfs"
            | "davfs"
            | "webdav"
            | "afpfs"
            | "9p"
            | "ceph"
            | "glusterfs"
            | "lustre"
            | "gvfsd-fuse"
            | "macfuse"
            | "osxfuse"
            | "fuseblk"
            | "fuse"
            | "lifs"
    ) || lower.starts_with("fuse.")
        || lower.starts_with("nfs")
        || lower.contains("fuse")
}

/// Policy controlling whether `File::is_empty_dir_with` probes the filesystem
/// to distinguish empty directories from populated ones.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EmptyDirProbe {
    /// Probe local filesystems; skip remote, FUSE, and automount filesystems.
    #[default]
    Auto,
    /// Probe local filesystems and any path at or beneath these lexically
    /// normalized prefixes, even on remote, FUSE, or automount filesystems.
    AutoWithPaths(Vec<PathBuf>),
    /// Always probe directories, including on remote, FUSE, and automount
    /// filesystems.
    Always,
    /// Never probe directories (zero per-directory `stat` / `read_dir`).
    Never,
}

/// Outcome of consulting an [`EmptyDirProbe`] for a single path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyDirProbeDecision {
    Probe,
    Disabled,
    SkippedRemoteOrAutomount,
}

impl EmptyDirProbe {
    /// Decides whether `path` should be probed for emptiness using the active
    /// mount table to detect remote, FUSE, and automount filesystems.
    #[must_use]
    pub fn decide(&self, path: &std::path::Path) -> EmptyDirProbeDecision {
        self.decide_with(path, is_on_remote_or_automount)
    }

    pub(crate) fn decide_with(
        &self,
        path: &std::path::Path,
        is_remote: impl FnOnce(&std::path::Path) -> bool,
    ) -> EmptyDirProbeDecision {
        match self {
            Self::Never => EmptyDirProbeDecision::Disabled,
            Self::Always => EmptyDirProbeDecision::Probe,
            Self::Auto => {
                if is_remote(path) {
                    EmptyDirProbeDecision::SkippedRemoteOrAutomount
                } else {
                    EmptyDirProbeDecision::Probe
                }
            }
            Self::AutoWithPaths(allowed) => {
                let abs = normalize_lexical(path);
                if allowed.iter().any(|prefix| abs.starts_with(prefix)) {
                    EmptyDirProbeDecision::Probe
                } else if is_remote(&abs) {
                    EmptyDirProbeDecision::SkippedRemoteOrAutomount
                } else {
                    EmptyDirProbeDecision::Probe
                }
            }
        }
    }
}

pub(crate) fn normalize_lexical(path: &std::path::Path) -> PathBuf {
    use std::path::Component;

    let base = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };

    let mut out = PathBuf::new();
    for comp in base.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Checks lexically (without calling `stat` or `canonicalize` on `path`)
/// whether `path` resides on a remote, FUSE, or automount filesystem.
#[must_use]
pub(crate) fn is_on_remote_or_automount(path: &std::path::Path) -> bool {
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = path;
        false
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let mounts = all_mounts();
        if !mounts
            .values()
            .any(|m| is_remote_or_automount_fstype(&m.fstype))
        {
            return false;
        }
        let abs = normalize_lexical(path);
        let best = mounts
            .values()
            .filter(|m| abs.starts_with(&m.dest))
            .max_by_key(|m| m.dest.as_os_str().len());
        best.is_some_and(|m| is_remote_or_automount_fstype(&m.fstype))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_and_automount_fstypes_are_detected() {
        for fs in [
            "autofs",
            "autofs4",
            "nfs",
            "nfs4",
            "cifs",
            "smbfs",
            "fuse.sshfs",
            "fuse.s3fs",
            "macfuse",
            "osxfuse",
            "9p",
            "webdav",
            "lifs",
        ] {
            assert!(
                is_remote_or_automount_fstype(fs),
                "expected remote/fuse: {fs}"
            );
        }
        for fs in ["apfs", "ext4", "btrfs", "xfs", "tmpfs", "zfs", "hfs"] {
            assert!(!is_remote_or_automount_fstype(fs), "expected local: {fs}");
        }
    }

    #[test]
    fn empty_dir_probe_decisions() {
        use std::path::Path;

        assert_eq!(
            EmptyDirProbe::Auto.decide_with(Path::new("/tmp/local"), |_| false),
            EmptyDirProbeDecision::Probe
        );
        assert_eq!(
            EmptyDirProbe::Auto.decide_with(Path::new("/mnt/user/media"), |_| true),
            EmptyDirProbeDecision::SkippedRemoteOrAutomount
        );

        let mut called = false;
        assert_eq!(
            EmptyDirProbe::Always.decide_with(Path::new("/mnt/user/media"), |_| {
                called = true;
                true
            }),
            EmptyDirProbeDecision::Probe
        );
        assert!(!called, "Always must not consult mount table");

        for remote in [false, true] {
            let mut called = false;
            assert_eq!(
                EmptyDirProbe::Never.decide_with(Path::new("/tmp/local"), |_| {
                    called = true;
                    remote
                }),
                EmptyDirProbeDecision::Disabled
            );
            assert!(!called, "Never must not consult mount table");
        }

        let probe =
            EmptyDirProbe::AutoWithPaths(vec![normalize_lexical(Path::new("/mnt/user/projects"))]);
        assert_eq!(
            probe.decide_with(Path::new("/mnt/user/projects"), |_| true),
            EmptyDirProbeDecision::Probe
        );
        assert_eq!(
            probe.decide_with(Path::new("/mnt/user/projects/app/empty"), |_| true),
            EmptyDirProbeDecision::Probe
        );
        assert_eq!(
            probe.decide_with(Path::new("/mnt/user/projects2"), |_| true),
            EmptyDirProbeDecision::SkippedRemoteOrAutomount
        );
        assert_eq!(
            probe.decide_with(Path::new("/mnt/user/media"), |_| true),
            EmptyDirProbeDecision::SkippedRemoteOrAutomount
        );
        assert_eq!(
            probe.decide_with(Path::new("/tmp/work"), |_| false),
            EmptyDirProbeDecision::Probe
        );
        assert_eq!(
            probe.decide_with(Path::new("/mnt/user/media/../projects/sub"), |_| true),
            EmptyDirProbeDecision::Probe
        );
    }
}
