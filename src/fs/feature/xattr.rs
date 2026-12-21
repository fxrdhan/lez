// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
//! Extended attribute support for `NetBSD`, `Darwin`, and `Linux` systems.

#![allow(trivial_casts)] // for ARM

use std::fmt::{Display, Formatter};
use std::io;
use std::path::Path;
use std::str;

use crate::fs::fields::{Tag, TagColor};

pub const ENABLED: bool = cfg!(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "netbsd",
    target_os = "freebsd"
));

/// Compact summary of extended metadata markers displayed after Unix
/// permission bits (`@` for extended attributes, `+` for ACLs).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtendedHints {
    pub xattrs: bool,
    pub acl: bool,
}

#[derive(Debug)]
pub struct Attribute {
    pub name: String,
    pub value: Option<Vec<u8>>,
}

pub trait FileAttributes {
    fn attributes(&self) -> io::Result<Vec<Attribute>>;
    fn symlink_attributes(&self) -> io::Result<Vec<Attribute>>;
    fn has_attributes(&self) -> bool;
    fn has_symlink_attributes(&self) -> bool;
}

#[cfg(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "netbsd",
    target_os = "freebsd"
))]
impl FileAttributes for Path {
    fn attributes(&self) -> io::Result<Vec<Attribute>> {
        extended_attrs::attributes(self, true)
    }

    fn symlink_attributes(&self) -> io::Result<Vec<Attribute>> {
        extended_attrs::attributes(self, false)
    }

    fn has_attributes(&self) -> bool {
        extended_attrs::has_attributes(self, true)
    }

    fn has_symlink_attributes(&self) -> bool {
        extended_attrs::has_attributes(self, false)
    }
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "netbsd",
    target_os = "freebsd"
)))]
impl FileAttributes for Path {
    fn attributes(&self) -> io::Result<Vec<Attribute>> {
        Ok(Vec::new())
    }

    fn symlink_attributes(&self) -> io::Result<Vec<Attribute>> {
        Ok(Vec::new())
    }

    fn has_attributes(&self) -> bool {
        false
    }

    fn has_symlink_attributes(&self) -> bool {
        false
    }
}

#[cfg(target_os = "linux")]
pub use extended_attrs::translate_selinux_context;

pub fn probe_hints(path: &Path, follow_symlinks: bool, ignore_selinux_only: bool) -> ExtendedHints {
    #[cfg(any(
        target_os = "macos",
        target_os = "linux",
        target_os = "netbsd",
        target_os = "freebsd"
    ))]
    {
        extended_attrs::probe_hints(path, follow_symlinks, ignore_selinux_only)
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "linux",
        target_os = "netbsd",
        target_os = "freebsd"
    )))]
    {
        let _ = (path, follow_symlinks, ignore_selinux_only);
        ExtendedHints::default()
    }
}

pub fn acl_entries(path: &Path, follow_symlinks: bool) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        extended_attrs::macos_acl_entries(path, follow_symlinks)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (path, follow_symlinks);
        Vec::new()
    }
}

/// Checks whether a cached Linux extended attribute name represents an ACL.
#[must_use]
pub fn is_acl_xattr_name(name: &str) -> bool {
    matches!(
        name,
        "system.posix_acl_access" | "system.posix_acl_default" | "system.nfs4_acl"
    )
}

#[cfg(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "netbsd",
    target_os = "freebsd"
))]
mod extended_attrs {
    use super::{Attribute, ExtendedHints};
    use libc::{ERANGE, c_char, c_void, size_t, ssize_t};
    use std::ffi::{CStr, CString, OsStr, OsString};
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null_mut;

    #[cfg(target_os = "macos")]
    mod os {
        use libc::{
            XATTR_NOFOLLOW, XATTR_SHOWCOMPRESSION, c_char, c_int, c_void, getxattr, listxattr,
            size_t, ssize_t,
        };

        // Options to use for MacOS versions of getxattr and listxattr
        fn get_options(follow_symlinks: bool) -> c_int {
            if follow_symlinks {
                XATTR_SHOWCOMPRESSION
            } else {
                XATTR_NOFOLLOW | XATTR_SHOWCOMPRESSION
            }
        }

        // Wrapper around listxattr that handles symbolic links
        pub(super) fn list_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            namebuf: *mut c_char,
            size: size_t,
        ) -> ssize_t {
            // SAFETY: Calling C function
            unsafe { listxattr(path, namebuf, size, get_options(follow_symlinks)) }
        }

        // Wrapper around getxattr that handles symbolic links
        pub(super) fn get_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t {
            // SAFETY: Calling C function
            unsafe { getxattr(path, name, value, size, 0, get_options(follow_symlinks)) }
        }
    }

    #[cfg(target_os = "linux")]
    mod os {
        use libc::{c_char, c_void, size_t, ssize_t};

        use libc::{getxattr, lgetxattr, listxattr, llistxattr};

        // Wrapper around listxattr and llistattr for handling symbolic links
        pub(super) fn list_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            namebuf: *mut c_char,
            size: size_t,
        ) -> ssize_t {
            if follow_symlinks {
                // SAFETY: Calling C function
                unsafe { listxattr(path, namebuf, size) }
            } else {
                // SAFETY: Calling C function
                unsafe { llistxattr(path, namebuf, size) }
            }
        }

        // Wrapper around getxattr and lgetxattr for handling symbolic links
        pub(super) fn get_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t {
            if follow_symlinks {
                // SAFETY: Calling C function
                unsafe { getxattr(path, name, value, size) }
            } else {
                // SAFETY: Calling C function
                unsafe { lgetxattr(path, name, value, size) }
            }
        }
    }

    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    mod os {
        use libc::{
            EXTATTR_NAMESPACE_SYSTEM, EXTATTR_NAMESPACE_USER, c_char, c_int, c_void,
            extattr_get_file, extattr_get_link, extattr_list_file, extattr_list_link, size_t,
            ssize_t,
        };

        // Wrapper around listxattr that handles symbolic links
        fn list_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            namespace: c_int,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t {
            if follow_symlinks {
                // SAFETY: Calling C function
                unsafe { extattr_list_file(path, namespace, value, size) }
            } else {
                // SAFETY: Calling C function
                unsafe { extattr_list_link(path, namespace, value, size) }
            }
        }

        fn get_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            namespace: c_int,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t {
            if follow_symlinks {
                // SAFETY: Calling C function
                unsafe { extattr_get_file(path, namespace, name, value, size) }
            } else {
                // SAFETY: Calling C function
                unsafe { extattr_get_link(path, namespace, name, value, size) }
            }
        }

        pub(super) fn list_system_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            namebuf: *mut c_char,
            size: size_t,
        ) -> ssize_t {
            list_xattr(
                follow_symlinks,
                path,
                EXTATTR_NAMESPACE_SYSTEM,
                namebuf.cast(),
                size,
            )
        }

        pub(super) fn list_user_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            namebuf: *mut c_char,
            size: size_t,
        ) -> ssize_t {
            list_xattr(
                follow_symlinks,
                path,
                EXTATTR_NAMESPACE_USER,
                namebuf.cast(),
                size,
            )
        }

        pub(super) fn get_system_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t {
            get_xattr(
                follow_symlinks,
                path,
                EXTATTR_NAMESPACE_SYSTEM,
                name,
                value.cast(),
                size,
            )
        }

        pub(super) fn get_user_xattr(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t {
            get_xattr(
                follow_symlinks,
                path,
                EXTATTR_NAMESPACE_USER,
                name,
                value.cast(),
                size,
            )
        }
    }

    // Split attribute name list.  Each attribute name is null terminated in the
    // list.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn split_attribute_list(buffer: &[u8]) -> Vec<OsString> {
        buffer[..buffer.len() - 1] // Skip trailing null
            .split(|&c| c == 0)
            .filter(|&s| !s.is_empty())
            .map(OsStr::from_bytes)
            .map(std::borrow::ToOwned::to_owned)
            .collect()
    }

    // Split attribute name list.  Each attribute is a one byte name length
    // followed by the name.
    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    fn split_attribute_list(buffer: &[u8]) -> Vec<OsString> {
        let mut result = Vec::new();
        let mut index = 0;
        let length = buffer.len();

        while index < length {
            let item_length = buffer[index] as usize;
            let start = index + 1;
            let end = start + item_length;
            if end <= length {
                result.push(OsStr::from_bytes(&buffer[start..end]).to_owned());
            }
            index = end;
        }

        result
    }

    // Calling getxattr and listxattr is a two part process.  The first call
    // a null ptr for buffer and a zero buffer size is passed and the function
    // returns the needed buffer size.  The second call the buffer ptr and the
    // buffer size is passed and the buffer is filled.  Care must be taken if
    // the buffer size changes between the first and second call.
    fn get_loop<F: Fn(*mut u8, usize) -> ssize_t>(f: F) -> io::Result<Option<Vec<u8>>> {
        const MAX_RETRIES: usize = 5;
        let mut buffer: Vec<u8> = Vec::new();
        let mut retries = 0;

        loop {
            let buffer_size = match f(null_mut(), 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 => return Ok(None),
                size => size as size_t,
            };

            buffer.resize(buffer_size, 0);

            match f(buffer.as_mut_ptr(), buffer_size) {
                -1 => {
                    let last_os_error = io::Error::last_os_error();
                    if last_os_error.raw_os_error() == Some(ERANGE) && retries < MAX_RETRIES {
                        // Passed buffer was too small so retry again up to MAX_RETRIES.
                        retries += 1;
                        continue;
                    }
                    return Err(last_os_error);
                }
                0 => return Ok(None),
                len => {
                    // Just in case the size shrunk
                    buffer.truncate(len as usize);
                    return Ok(Some(buffer));
                }
            }
        }
    }

    // Get a list of all attribute names on `path`
    fn list_attributes(
        path: &CStr,
        follow_symlinks: bool,
        lister: fn(
            follow_symlinks: bool,
            path: *const c_char,
            namebuf: *mut c_char,
            size: size_t,
        ) -> ssize_t,
    ) -> io::Result<Vec<OsString>> {
        Ok(
            get_loop(|buf, size| lister(follow_symlinks, path.as_ptr(), buf.cast(), size))?
                .map_or_else(Vec::new, |buffer| split_attribute_list(&buffer)),
        )
    }

    // Get the attribute value `name` on `path`
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn get_attribute(
        path: &CStr,
        name: &CStr,
        follow_symlinks: bool,
        getter: fn(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t,
    ) -> io::Result<Option<Vec<u8>>> {
        use libc::ENODATA;

        get_loop(|buf, size| {
            getter(
                follow_symlinks,
                path.as_ptr(),
                name.as_ptr(),
                buf.cast(),
                size,
            )
        })
        .or_else(|err| {
            if err.raw_os_error() == Some(ENODATA) {
                // This handles the case when the named attribute is not on the
                // path.  This is for mainly handling the special case for the
                // security.selinux attribute mentioned below.  This can
                // also happen when an attribute is deleted between listing
                // the attributes and getting its value.
                Ok(None)
            } else {
                Err(err)
            }
        })
    }

    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    fn get_attribute(
        path: &CStr,
        name: &CStr,
        follow_symlinks: bool,
        getter: fn(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t,
    ) -> io::Result<Option<Vec<u8>>> {
        get_loop(|buf, size| {
            getter(
                follow_symlinks,
                path.as_ptr(),
                name.as_ptr(),
                buf.cast(),
                size,
            )
        })
    }

    // Specially handle security.linux for filesystem that do not list attributes.
    #[cfg(target_os = "linux")]
    fn get_selinux_attribute(path: &CStr, follow_symlinks: bool) -> io::Result<Vec<Attribute>> {
        const SELINUX_XATTR_NAME: &str = "security.selinux";
        let name = CString::new(SELINUX_XATTR_NAME).unwrap();

        get_attribute(path, &name, follow_symlinks, os::get_xattr).map(|value| {
            if value.is_some() {
                vec![Attribute {
                    name: String::from(SELINUX_XATTR_NAME),
                    value,
                }]
            } else {
                Vec::new()
            }
        })
    }

    /// Translates raw SELinux context into human-readable MCS context using libselinux
    /// (equivalent to `selinux_raw_to_trans_context`), if mcstrans is active.
    #[cfg(target_os = "linux")]
    pub fn translate_selinux_context(raw: &str) -> Option<String> {
        use std::sync::OnceLock;

        type RawToTransFn =
            unsafe extern "C" fn(*const libc::c_char, *mut *mut libc::c_char) -> libc::c_int;
        type FreeConFn = unsafe extern "C" fn(*mut libc::c_char);

        struct SelinuxLib {
            raw_to_trans: RawToTransFn,
            freecon: Option<FreeConFn>,
        }

        static LIBSELINUX: OnceLock<Option<SelinuxLib>> = OnceLock::new();

        let lib = LIBSELINUX.get_or_init(|| {
            // SAFETY: `dlopen`/`dlsym`/`dlclose` receive valid NUL-terminated
            // `CString` pointers; on success the handle is intentionally kept
            // open for the process lifetime inside `LIBSELINUX` so the
            // transmuted `libselinux.so.1` C ABI function pointers stay valid.
            unsafe {
                let lib_name = CString::new("libselinux.so.1").ok()?;
                let handle = libc::dlopen(lib_name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
                if handle.is_null() {
                    return None;
                }

                let fn_name = CString::new("selinux_raw_to_trans_context").ok()?;
                let sym = libc::dlsym(handle, fn_name.as_ptr());
                if sym.is_null() {
                    libc::dlclose(handle);
                    return None;
                }

                let raw_to_trans: RawToTransFn =
                    std::mem::transmute::<*mut libc::c_void, RawToTransFn>(sym);

                let freecon_name = CString::new("freecon").ok()?;
                let freecon_sym = libc::dlsym(handle, freecon_name.as_ptr());
                let freecon: Option<FreeConFn> = if !freecon_sym.is_null() {
                    Some(std::mem::transmute::<*mut libc::c_void, FreeConFn>(
                        freecon_sym,
                    ))
                } else {
                    None
                };

                Some(SelinuxLib {
                    raw_to_trans,
                    freecon,
                })
            }
        });

        let selinux = lib.as_ref()?;
        let c_raw = CString::new(raw).ok()?;
        let mut trans_ptr: *mut libc::c_char = std::ptr::null_mut();

        // SAFETY: `c_raw` is a valid NUL-terminated `CString`, `trans_ptr` is a
        // valid writable out-pointer, and `raw_to_trans` matches `libselinux`'s
        // `selinux_raw_to_trans_context` signature.
        let ret = unsafe { (selinux.raw_to_trans)(c_raw.as_ptr(), &mut trans_ptr) };
        if ret != 0 || trans_ptr.is_null() {
            return None;
        }

        // SAFETY: `raw_to_trans` succeeded and initialized non-null `trans_ptr`
        // to a NUL-terminated C string valid until freed below.
        let trans_str = unsafe { CStr::from_ptr(trans_ptr) }
            .to_str()
            .ok()
            .map(|s| s.to_owned());

        // SAFETY: `trans_ptr` was allocated by `selinux_raw_to_trans_context`,
        // is no longer borrowed, and is released once via `freecon` (or
        // `libc::free` fallback).
        unsafe {
            if let Some(freecon_fn) = selinux.freecon {
                freecon_fn(trans_ptr);
            } else {
                libc::free(trans_ptr.cast());
            }
        }

        trans_str
    }

    // Fast probe to check if any extended attributes exist without fetching their values
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn has_attributes(path: &Path, follow_symlinks: bool) -> bool {
        let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        let res = os::list_xattr(follow_symlinks, c_path.as_ptr(), std::ptr::null_mut(), 0);
        res > 0
    }

    #[cfg(target_os = "macos")]
    mod macos_acl {
        use std::ffi::{CStr, CString};
        use std::os::unix::ffi::OsStrExt;
        use std::path::Path;
        use std::ptr;

        const ACL_TYPE_EXTENDED: libc::c_int = 0x0000_0100;
        const ACL_FIRST_ENTRY: libc::c_int = 0;

        unsafe extern "C" {
            fn acl_get_link_np(
                path: *const libc::c_char,
                acl_type: libc::c_int,
            ) -> *mut libc::c_void;
            fn acl_get_file(path: *const libc::c_char, acl_type: libc::c_int) -> *mut libc::c_void;
            fn acl_get_entry(
                acl: *mut libc::c_void,
                entry_id: libc::c_int,
                entry_p: *mut *mut libc::c_void,
            ) -> libc::c_int;
            fn acl_to_text(acl: *mut libc::c_void, len_p: *mut libc::ssize_t) -> *mut libc::c_char;
            fn acl_free(obj_p: *mut libc::c_void) -> libc::c_int;
        }

        fn fetch_acl(path: &Path, follow_symlinks: bool) -> *mut libc::c_void {
            let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
                return ptr::null_mut();
            };
            // SAFETY: `c_path` is a valid NUL-terminated `CString` and `ACL_TYPE_EXTENDED`
            // is the documented macOS extended ACL type constant.
            unsafe {
                if follow_symlinks {
                    acl_get_file(c_path.as_ptr(), ACL_TYPE_EXTENDED)
                } else {
                    acl_get_link_np(c_path.as_ptr(), ACL_TYPE_EXTENDED)
                }
            }
        }

        pub(super) fn has_acl(path: &Path, follow_symlinks: bool) -> bool {
            let acl = fetch_acl(path, follow_symlinks);
            if acl.is_null() {
                return false;
            }
            let mut entry = ptr::null_mut();
            // SAFETY: `acl` is a non-null handle returned by `acl_get_*` and `entry`
            // is a valid writable out-pointer; `acl` is always freed below.
            let found = unsafe { acl_get_entry(acl, ACL_FIRST_ENTRY, &mut entry) == 0 };
            // SAFETY: `acl` was returned by `acl_get_*` and is released once here.
            unsafe {
                acl_free(acl);
            }
            found
        }

        pub(super) fn acl_entries(path: &Path, follow_symlinks: bool) -> Vec<String> {
            let acl = fetch_acl(path, follow_symlinks);
            if acl.is_null() {
                return Vec::new();
            }
            let mut len: libc::ssize_t = 0;
            // SAFETY: `acl` is a non-null handle returned by `acl_get_*` and `len` is
            // a valid writable out-pointer; both `text_ptr` and `acl` are freed below.
            let text_ptr = unsafe { acl_to_text(acl, &mut len) };
            let entries = if !text_ptr.is_null() {
                // SAFETY: `acl_to_text` returned a non-null NUL-terminated string valid
                // until `acl_free(text_ptr)` below.
                let text = unsafe { CStr::from_ptr(text_ptr) }.to_string_lossy();
                let parsed = text
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty() && !line.starts_with("!#acl"))
                    .map(|line| {
                        let parts: Vec<&str> = line.split(':').collect();
                        if parts.len() >= 6 {
                            format!(
                                "{}:{} {} {}",
                                parts[0],
                                parts[2],
                                parts[4],
                                parts[5..].join(":")
                            )
                        } else {
                            line.to_owned()
                        }
                    })
                    .collect();
                // SAFETY: `text_ptr` was allocated by `acl_to_text` and is no longer borrowed.
                unsafe {
                    acl_free(text_ptr.cast());
                }
                parsed
            } else {
                Vec::new()
            };
            // SAFETY: `acl` was returned by `acl_get_*` and is released once here.
            unsafe {
                acl_free(acl);
            }
            entries
        }
    }

    #[cfg(target_os = "macos")]
    pub fn probe_hints(
        path: &Path,
        follow_symlinks: bool,
        _ignore_selinux_only: bool,
    ) -> ExtendedHints {
        ExtendedHints {
            xattrs: has_attributes(path, follow_symlinks),
            acl: macos_acl::has_acl(path, follow_symlinks),
        }
    }

    #[cfg(target_os = "macos")]
    pub fn macos_acl_entries(path: &Path, follow_symlinks: bool) -> Vec<String> {
        macos_acl::acl_entries(path, follow_symlinks)
    }

    #[cfg(target_os = "linux")]
    fn hints_from_raw_names(buffer: &[u8], ignore_selinux_only: bool) -> ExtendedHints {
        let mut hints = ExtendedHints::default();
        for raw in buffer.split(|&b| b == 0).filter(|s| !s.is_empty()) {
            let Ok(name) = str::from_utf8(raw) else {
                hints.xattrs = true;
                continue;
            };
            if super::is_acl_xattr_name(name) {
                hints.acl = true;
            } else if ignore_selinux_only && name == "security.selinux" {
                continue;
            } else {
                hints.xattrs = true;
            }
            if hints.xattrs && hints.acl {
                break;
            }
        }
        hints
    }

    #[cfg(target_os = "linux")]
    pub fn probe_hints(
        path: &Path,
        follow_symlinks: bool,
        ignore_selinux_only: bool,
    ) -> ExtendedHints {
        let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
            return ExtendedHints::default();
        };
        let mut buf = [0u8; 256];
        let res = os::list_xattr(
            follow_symlinks,
            c_path.as_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len(),
        );
        if res == 0 {
            return ExtendedHints::default();
        }
        if res > 0 {
            let len = (res as usize).min(buf.len());
            return hints_from_raw_names(&buf[..len], ignore_selinux_only);
        }
        if io::Error::last_os_error().raw_os_error() != Some(ERANGE) {
            return ExtendedHints::default();
        }
        let Ok(names) = list_attributes(&c_path, follow_symlinks, os::list_xattr) else {
            return ExtendedHints::default();
        };
        let mut hints = ExtendedHints::default();
        for name in names {
            let s = name.to_string_lossy();
            if super::is_acl_xattr_name(&s) {
                hints.acl = true;
            } else if ignore_selinux_only && s == "security.selinux" {
                continue;
            } else {
                hints.xattrs = true;
            }
            if hints.xattrs && hints.acl {
                break;
            }
        }
        hints
    }

    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    pub fn probe_hints(
        path: &Path,
        follow_symlinks: bool,
        _ignore_selinux_only: bool,
    ) -> ExtendedHints {
        ExtendedHints {
            xattrs: has_attributes(path, follow_symlinks),
            acl: false,
        }
    }

    // Get a vector of all attribute names and values on `path`
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn attributes(path: &Path, follow_symlinks: bool) -> io::Result<Vec<Attribute>> {
        let path = CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)?;
        let attr_names = list_attributes(&path, follow_symlinks, os::list_xattr)?;

        #[cfg(target_os = "linux")]
        if attr_names.is_empty() {
            // Some filesystems, like sysfs, return nothing on listxattr, even though the security
            // attribute is set.
            return get_selinux_attribute(&path, follow_symlinks);
        }

        let mut attrs = Vec::with_capacity(attr_names.len());
        for attr_name in attr_names {
            if let Some(name) = attr_name.to_str() {
                let attr_name = CString::new(name).map_err(io::Error::other)?;
                let value = get_attribute(&path, &attr_name, follow_symlinks, os::get_xattr)?;
                attrs.push(Attribute {
                    name: name.to_string(),
                    value,
                });
            }
        }

        Ok(attrs)
    }

    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    fn get_namespace_attributes(
        path: &CStr,
        follow_symlinks: bool,
        attr_names: Vec<OsString>,
        namespace: &str,
        getter: fn(
            follow_symlinks: bool,
            path: *const c_char,
            name: *const c_char,
            value: *mut c_void,
            size: size_t,
        ) -> ssize_t,
        attrs: &mut Vec<Attribute>,
    ) -> io::Result<()> {
        for attr_name in attr_names {
            if let Some(name) = attr_name.to_str() {
                let attr_name = CString::new(name).map_err(io::Error::other)?;
                let value = get_attribute(path, &attr_name, follow_symlinks, getter)?;
                attrs.push(Attribute {
                    name: format!("{namespace}::{name}"),
                    value,
                });
            }
        }
        Ok(())
    }

    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    pub fn attributes(path: &Path, follow_symlinks: bool) -> io::Result<Vec<Attribute>> {
        use libc::EPERM;

        let path = CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)?;
        let attr_names_system = list_attributes(&path, follow_symlinks, os::list_system_xattr)
            .or_else(|err| {
                // Reading of attributes in the system namespace is only supported for root
                if err.raw_os_error() == Some(EPERM) {
                    Ok(Vec::new())
                } else {
                    Err(err)
                }
            })?;
        let attr_names_user = list_attributes(&path, follow_symlinks, os::list_user_xattr)?;

        let mut attrs = Vec::with_capacity(attr_names_system.len() + attr_names_user.len());

        get_namespace_attributes(
            &path,
            follow_symlinks,
            attr_names_system,
            "system",
            os::get_system_xattr,
            &mut attrs,
        )?;
        get_namespace_attributes(
            &path,
            follow_symlinks,
            attr_names_user,
            "user",
            os::get_user_xattr,
            &mut attrs,
        )?;

        Ok(attrs)
    }

    #[cfg(any(target_os = "netbsd", target_os = "freebsd"))]
    pub fn has_attributes(path: &Path, follow_symlinks: bool) -> bool {
        let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        let sys_res =
            os::list_system_xattr(follow_symlinks, c_path.as_ptr(), std::ptr::null_mut(), 0);
        if sys_res > 0 {
            return true;
        }
        let user_res =
            os::list_user_xattr(follow_symlinks, c_path.as_ptr(), std::ptr::null_mut(), 0);
        user_res > 0
    }
}

const ATTRIBUTE_VALUE_MAX_HEX_LENGTH: usize = 16;

// Display for an attribute.  Attribute values that have a custom display are
// enclosed in curley brackets.
impl Display for Attribute {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("{}: ", self.name))?;
        if let Some(value) = custom_attr_display(self) {
            f.write_fmt(format_args!("<{value}>"))
        } else {
            match &self.value {
                None => f.write_str("<empty>"),
                Some(value) => {
                    if let Some(val) = custom_value_display(fix_trailing_zero(value)) {
                        f.write_fmt(format_args!("<{val}>"))
                    } else if let Ok(v) = str::from_utf8(value) {
                        f.write_fmt(format_args!("{:?}", v.trim_end_matches(char::from(0))))
                    } else if value.len() <= ATTRIBUTE_VALUE_MAX_HEX_LENGTH {
                        f.write_fmt(format_args!("{value:02x?}"))
                    } else {
                        f.write_fmt(format_args!("<length {}>", value.len()))
                    }
                }
            }
        }
    }
}

struct AttributeDisplay {
    pub attribute: &'static str,
    pub display: fn(&Attribute) -> Option<String>,
}

// Check for a custom display by attribute name and call the display function
fn custom_attr_display(attribute: &Attribute) -> Option<String> {
    let name = attribute.name.as_str();
    // Strip off MacOS Metadata Persistence Flags
    // See https://eclecticlight.co/2020/11/02/controlling-metadata-tricks-with-persistence/
    #[cfg(target_os = "macos")]
    let name = name.rsplit_once('#').map_or(name, |n| n.0);

    ATTRIBUTE_DISPLAYS
        .iter()
        .find(|c| c.attribute == name)
        .and_then(|c| (c.display)(attribute))
}

#[cfg(target_os = "macos")]
const ATTRIBUTE_DISPLAYS: &[AttributeDisplay] = &[
    AttributeDisplay {
        attribute: "com.apple.lastuseddate",
        display: display_lastuseddate,
    },
    AttributeDisplay {
        attribute: "com.apple.macl",
        display: display_macl,
    },
    AttributeDisplay {
        attribute: "com.apple.ResourceFork",
        display: display_resourcefork,
    },
];

#[cfg(target_os = "linux")]
const ATTRIBUTE_DISPLAYS: &[AttributeDisplay] = &[
    AttributeDisplay {
        attribute: "security.capability",
        display: display_capability,
    },
    AttributeDisplay {
        attribute: "system.posix_acl_access",
        display: display_posix_acl,
    },
    AttributeDisplay {
        attribute: "system.posix_acl_default",
        display: display_posix_acl,
    },
];

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
const ATTRIBUTE_DISPLAYS: &[AttributeDisplay] = &[];

// "security.capability" attribute represents capabilities in a binary format.
// See "capabilities(7)"
#[cfg(target_os = "linux")]
fn display_capability(attribute: &Attribute) -> Option<String> {
    attribute
        .value
        .as_ref()
        .and_then(|v| capctl::FileCaps::unpack_attrs(v).ok())
        .map(|caps| format!("{caps}"))
}

#[cfg(target_os = "linux")]
fn display_posix_acl(attribute: &Attribute) -> Option<String> {
    attribute.value.as_deref().and_then(decode_posix_acl)
}

/// Decodes a Linux POSIX ACL xattr binary payload (`posix_acl_xattr_header` v2
/// followed by `posix_acl_xattr_entry` records) into `getfacl`-style text.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn decode_posix_acl(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 4 || !(bytes.len() - 4).is_multiple_of(8) {
        return None;
    }
    let version = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
    if version != 2 {
        return None;
    }
    let mut entries = Vec::with_capacity((bytes.len() - 4) / 8);
    for chunk in bytes[4..].as_chunks::<8>().0 {
        let tag = u16::from_le_bytes(chunk[0..2].try_into().ok()?);
        let perm = u16::from_le_bytes(chunk[2..4].try_into().ok()?);
        let id = u32::from_le_bytes(chunk[4..8].try_into().ok()?);
        if perm & !0x07 != 0 {
            return None;
        }
        let r = if perm & 0x04 != 0 { 'r' } else { '-' };
        let w = if perm & 0x02 != 0 { 'w' } else { '-' };
        let x = if perm & 0x01 != 0 { 'x' } else { '-' };
        let subject = match tag {
            0x01 => "user::".to_owned(),
            0x02 => format!("user:{id}:"),
            0x04 => "group::".to_owned(),
            0x08 => format!("group:{id}:"),
            0x10 => "mask::".to_owned(),
            0x20 => "other::".to_owned(),
            _ => return None,
        };
        entries.push(format!("{subject}{r}{w}{x}"));
    }
    Some(entries.join(", "))
}

// com.apple.lastuseddate is two 64-bit values representing the seconds and nano seconds
// from January 1, 1970
#[cfg(target_os = "macos")]
fn display_lastuseddate(attribute: &Attribute) -> Option<String> {
    let value = attribute.value.as_ref().filter(|value| value.len() == 16)?;
    let sec = i64::from_le_bytes(value[0..8].try_into().ok()?);
    let n_sec = i64::from_le_bytes(value[8..].try_into().ok()?);
    let n_sec = i32::try_from(n_sec)
        .ok()
        .filter(|n_sec| (0..1_000_000_000).contains(n_sec))?;
    let zone = jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC);
    let time = jiff::Timestamp::new(sec, n_sec)
        .ok()?
        .to_zoned_datetime(zone);
    // RFC 3339 in nanoseconds, with `Z` for UTC.
    let year = time.year();
    let year_str = if year < 0 {
        format!("-{:04}", year.unsigned_abs())
    } else {
        format!("{year:04}")
    };
    let offset_secs = time.offset().seconds();
    let offset = if offset_secs == 0 {
        String::from("Z")
    } else {
        let sign = if offset_secs < 0 { '-' } else { '+' };
        let abs = offset_secs.unsigned_abs();
        format!("{sign}{:02}:{:02}", abs / 3600, (abs % 3600) / 60)
    };
    Some(format!(
        "{year_str}-{:02}-{:02}T{:02}:{:02}:{:02}.{:09}{offset}",
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second(),
        time.subsec_nanosecond(),
    ))
}

// Decode Classic Mac OS Resource Fork headers
#[cfg(target_os = "macos")]
fn display_resourcefork(attribute: &Attribute) -> Option<String> {
    let value = attribute.value.as_deref()?;
    if value.len() < 16 {
        return None;
    }
    let map_offset = u32::from_be_bytes(value[4..8].try_into().ok()?) as usize;
    let map_len = u32::from_be_bytes(value[12..16].try_into().ok()?) as usize;
    if value.len() < map_offset.checked_add(map_len)? || map_len < 28 {
        return None;
    }
    let map = &value[map_offset..map_offset + map_len];
    let type_list_offset = u16::from_be_bytes(map[24..26].try_into().ok()?) as usize;
    if map.len() < type_list_offset.checked_add(2)? {
        return None;
    }
    let type_list = &map[type_list_offset..];
    let num_types_minus_1 = u16::from_be_bytes(type_list[0..2].try_into().ok()?);
    let num_types = num_types_minus_1 as usize + 1;
    if type_list.len() < 2 + num_types * 8 {
        return None;
    }
    let mut resources = Vec::new();
    for i in 0..num_types {
        let entry = &type_list[2 + i * 8..2 + (i + 1) * 8];
        let type_code = &entry[0..4];
        let count = u16::from_be_bytes(entry[4..6].try_into().ok()?) + 1;
        let type_str = match std::str::from_utf8(type_code) {
            Ok(s) => s.trim().to_string(),
            Err(_) => format!("{type_code:02x?}"),
        };
        resources.push(format!("{type_str}: {count}"));
    }
    Some(format!("[{}]", resources.join(", ")))
}

// com.apple.macl is a two byte flag followed by a uuid for the application
#[cfg(target_os = "macos")]
fn format_macl(value: &[u8]) -> String {
    const HEX: [u8; 16] = *b"0123456789abcdef";
    const GROUPS: [(usize, usize, u8); 6] = [
        (0, 4, b';'),
        (5, 13, b'-'),
        (14, 18, b'-'),
        (19, 23, b'-'),
        (24, 28, b'-'),
        (29, 41, 0),
    ];

    let mut dst = [0; 41];
    let mut i = 0;

    for (start, end, sep) in GROUPS {
        for j in (start..end).step_by(2) {
            let x = value[i];
            i += 1;
            dst[j] = HEX[(x >> 4) as usize];
            dst[j + 1] = HEX[(x & 0x0f) as usize];
        }
        if sep != 0 {
            dst[end] = sep;
        }
    }

    // SAFETY: Vector generated above with only ASCII characters.
    unsafe { String::from_utf8_unchecked(dst.to_vec()) }
}

// See https://book.hacktricks.xyz/macos-hardening/macos-security-and-privilege-escalation/macos-security-protections/macos-tcc
#[cfg(target_os = "macos")]
fn display_macl(attribute: &Attribute) -> Option<String> {
    attribute
        .value
        .as_ref()
        .filter(|v| v.len() % 18 == 0)
        .map(|v| {
            let macls = v
                .as_slice()
                .chunks(18)
                .filter(|c| c[0] != 0 || c[1] != 0)
                .map(format_macl)
                .collect::<Vec<String>>()
                .join(", ");
            format!("[{macls}]")
        })
}

// plist::XmlWriter takes the writer instead of borrowing it.  This is a
// wrapper around a borrowed vector that just forwards the Write trait
// calls to the borrowed vector.
struct BorrowedWriter<'a> {
    pub buffer: &'a mut Vec<u8>,
}

impl io::Write for BorrowedWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.buffer.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.buffer.flush()
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.buffer.write_all(buf)
    }
}

fn custom_value_display(value: &[u8]) -> Option<String> {
    if value.starts_with(b"bplist") {
        plist_value_display(value)
    } else {
        None
    }
}

/// Writes each newline inside the plist's strings and keys as `\n`, the way
/// names are escaped, so the only newlines left in its XML are the ones the
/// writer puts between elements, and those can go.
fn escape_plist_newlines(value: &mut plist::Value) {
    match value {
        plist::Value::String(text) => *text = text.replace('\n', "\\n"),
        plist::Value::Array(items) => items.iter_mut().for_each(escape_plist_newlines),
        plist::Value::Dictionary(dict) => {
            let entries: Vec<(String, plist::Value)> = std::mem::take(dict)
                .into_iter()
                .map(|(key, mut item)| {
                    escape_plist_newlines(&mut item);
                    (key.replace('\n', "\\n"), item)
                })
                .collect();
            dict.extend(entries);
        }
        _ => {}
    }
}

// Convert a binary plist to a XML plist on one line.
fn plist_value_display(value: &[u8]) -> Option<String> {
    let reader = io::Cursor::new(value);
    plist::Value::from_reader(reader).ok().and_then(|mut v| {
        escape_plist_newlines(&mut v);
        let mut buffer = Vec::new();
        v.to_writer_xml_with_options(
            BorrowedWriter {
                buffer: &mut buffer,
            },
            &plist::XmlWriteOptions::default()
                .indent(b' ', 0)
                .root_element(false),
        )
        .ok()
        .and_then(|()| str::from_utf8(&buffer).ok())
        .map(|s| format!("<plist version=\"1.0\">{}</plist>", s.replace('\n', "")))
    })
}

/// Never happens on macOS, but happens on Linux with files and folders copied from macOS.
#[cfg(target_os = "macos")]
fn fix_trailing_zero(value: &[u8]) -> &[u8] {
    value
}

#[cfg(not(target_os = "macos"))]
fn fix_trailing_zero(value: &[u8]) -> &[u8] {
    value.strip_suffix(&[0]).unwrap_or(value)
}

pub fn display_tags(attribute: &Attribute) -> Option<Vec<Tag>> {
    if check_tags_name(&attribute.name) {
        attribute
            .value
            .as_ref()
            .filter(|value| value.starts_with(b"bplist"))
            .map(|value| plist_tags_display(value))
    } else {
        None
    }
}

const TAGS_ATTRIBUTE_NAME: &str = "com.apple.metadata:_kMDItemUserTags";

/// On macOS, the extended attribute name for tags is consistent with Finder.
#[cfg(target_os = "macos")]
fn check_tags_name(name: &str) -> bool {
    name == TAGS_ATTRIBUTE_NAME
}

/// On other systems, the extended attribute name for macOS tags may vary
/// depending on the copy method (e.g. Samba, rsync).
/// Examples:
/// - "user.DosStream.com.apple.metadata:_kMDItemUserTags:$DATA"
/// - "user.com.apple.metadata:_kMDItemUserTags"
#[cfg(not(target_os = "macos"))]
fn check_tags_name(name: &str) -> bool {
    name.contains(TAGS_ATTRIBUTE_NAME)
}

/// A tag is represented as a string containing:
/// - A tag name (predefined or user-defined).
/// - Optionally, a color code after a `\n`.
///
/// The numeric color code corresponds to the [`TagColor`] enum.
/// See its [`std::str::FromStr`] implementation for supported mappings.
///
/// See <https://eclecticlight.co/2024/12/24/solving-finder-tag-problems/>
fn plist_tags_display(value: &[u8]) -> Vec<Tag> {
    let reader = io::Cursor::new(fix_trailing_zero(value));
    plist::Value::from_reader(reader)
        .ok()
        .and_then(plist::Value::into_array)
        .map(|arr| {
            arr.into_iter()
                .filter_map(|x| match x {
                    plist::Value::String(str) => {
                        let lines: Vec<&str> = str.lines().collect();
                        if lines.is_empty() {
                            return None;
                        }
                        let name = lines[0].to_string();
                        let color = if lines.len() >= 2 {
                            lines[1].parse::<TagColor>().ok()
                        } else {
                            None
                        };
                        Some(Tag { name, color })
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the file carries Linux file capabilities.
///
/// `LS_COLORS` has a `ca` entry for these, and GNU `ls` honours it. Answering
/// costs one `getxattr` per file, which is why coreutils turned the colouring
/// off by default in 8.31 and why this is only called when a style has
/// actually been set for it.
///
/// The attribute is Linux's alone; everywhere else the answer is no.
#[cfg(target_os = "linux")]
#[must_use]
pub fn has_capabilities(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    const SECURITY_CAPABILITY: &[u8] = b"security.capability\0";

    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: both pointers are valid C strings, and asking for a size of zero
    // with a null buffer is the documented way to test for an attribute
    // without reading it.
    let size = unsafe {
        libc::lgetxattr(
            path.as_ptr(),
            SECURITY_CAPABILITY.as_ptr().cast::<libc::c_char>(),
            std::ptr::null_mut(),
            0,
        )
    };
    size >= 0
}

#[cfg(not(target_os = "linux"))]
#[must_use]
pub fn has_capabilities(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_linux_capabilities_security_attribute_contract() {
        let non_existent = Path::new("/tmp/non_existent_file_path_xyz_12345");
        assert!(!has_capabilities(non_existent));
    }

    #[test]
    fn test_empty_attribute_display() {
        let attr = Attribute {
            name: "user.empty".to_string(),
            value: None,
        };
        assert_eq!(format!("{attr}"), "user.empty: <empty>");
    }

    #[test]
    fn test_utf8_attribute_display() {
        let attr = Attribute {
            name: "user.comment".to_string(),
            value: Some(b"hello world\0".to_vec()),
        };
        assert_eq!(format!("{attr}"), "user.comment: \"hello world\"");
    }

    /// A binary plist is shown as XML on one line. The newlines its writer
    /// puts between elements go; one inside a string or a key is data, and
    /// is shown as `\n`. A Finder tag is stored as `name\ncolour`.
    #[test]
    fn a_binary_plist_keeps_the_newlines_in_its_strings() {
        let mut dict = plist::Dictionary::new();
        dict.insert(
            "tags\nkey".to_owned(),
            plist::Value::Array(vec![
                plist::Value::String("Red\n6".to_owned()),
                plist::Value::String("plain".to_owned()),
            ]),
        );
        let mut binary = Vec::new();
        plist::Value::Dictionary(dict)
            .to_writer_binary(&mut binary)
            .expect("write a binary plist");
        let attr = Attribute {
            name: "user.plist".to_string(),
            value: Some(binary),
        };
        assert_eq!(
            format!("{attr}"),
            "user.plist: <<plist version=\"1.0\"><dict><key>tags\\nkey</key><array>\
             <string>Red\\n6</string><string>plain</string></array></dict></plist>>"
        );
    }

    #[test]
    fn test_binary_hex_fallback_display() {
        let attr = Attribute {
            name: "user.data".to_string(),
            value: Some(vec![0x01, 0x02, 0xff]),
        };
        assert_eq!(format!("{attr}"), "user.data: [01, 02, ff]");
    }

    #[test]
    fn test_binary_long_fallback_display() {
        let attr = Attribute {
            name: "user.big".to_string(),
            value: Some(vec![0xab; 20]),
        };
        assert_eq!(format!("{attr}"), "user.big: <length 20>");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn test_linux_security_capability_display() {
        // V2 format with CAP_NET_RAW (bit 13) and effective flag
        let raw_cap_net_raw: [u8; 20] = [
            0x01, 0x00, 0x00, 0x02, // magic_etc: VFS_CAP_REVISION_2 | VFS_CAP_FLAGS_EFFECTIVE
            0x00, 0x20, 0x00, 0x00, // permitted: 1 << 13 (CAP_NET_RAW)
            0x00, 0x00, 0x00, 0x00, // inheritable: 0
            0x00, 0x00, 0x00, 0x00, // permitted high: 0
            0x00, 0x00, 0x00, 0x00, // inheritable high: 0
        ];
        let attr = Attribute {
            name: "security.capability".to_string(),
            value: Some(raw_cap_net_raw.to_vec()),
        };
        let formatted = format!("{attr}");
        assert!(
            formatted.contains("cap_net_raw"),
            "Expected formatted capability to contain cap_net_raw, got: {formatted}"
        );
        let cap_str = display_capability(&attr);
        assert!(cap_str.is_some());
        assert!(cap_str.unwrap().contains("cap_net_raw"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn test_linux_security_capability_corrupted_payload() {
        let corrupted: [u8; 3] = [0xff, 0xfe, 0xfd];
        let attr = Attribute {
            name: "security.capability".to_string(),
            value: Some(corrupted.to_vec()),
        };
        let cap_str = display_capability(&attr);
        assert!(cap_str.is_none());
        let formatted = format!("{attr}");
        assert_eq!(formatted, "security.capability: [ff, fe, fd]");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn test_macos_lastuseddate_display() {
        // 16 bytes: 8 bytes seconds, 8 bytes nanoseconds
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0_i64.to_le_bytes());
        bytes.extend_from_slice(&0_i64.to_le_bytes());
        let attr = Attribute {
            name: "com.apple.lastuseddate".to_string(),
            value: Some(bytes),
        };
        let formatted = format!("{attr}");
        assert!(
            formatted.starts_with("com.apple.lastuseddate: <1970-01-01")
                || formatted.starts_with("com.apple.lastuseddate: <1969-12-31")
        );
    }

    #[test]
    fn test_decode_posix_acl_valid_and_invalid() {
        let mut raw = Vec::new();
        raw.extend_from_slice(&2u32.to_le_bytes()); // POSIX_ACL_XATTR_VERSION
        for (tag, perm, id) in [
            (0x01u16, 0x06u16, u32::MAX), // user::rw-
            (0x02u16, 0x04u16, 1000u32),  // user:1000:r--
            (0x04u16, 0x04u16, u32::MAX), // group::r--
            (0x08u16, 0x05u16, 100u32),   // group:100:r-x
            (0x10u16, 0x05u16, u32::MAX), // mask::r-x
            (0x20u16, 0x00u16, u32::MAX), // other::---
        ] {
            raw.extend_from_slice(&tag.to_le_bytes());
            raw.extend_from_slice(&perm.to_le_bytes());
            raw.extend_from_slice(&id.to_le_bytes());
        }
        assert_eq!(
            decode_posix_acl(&raw).as_deref(),
            Some("user::rw-, user:1000:r--, group::r--, group:100:r-x, mask::r-x, other::---")
        );

        // Wrong version
        let mut bad_ver = raw.clone();
        bad_ver[0] = 1;
        assert_eq!(decode_posix_acl(&bad_ver), None);

        // Truncated payload
        assert_eq!(decode_posix_acl(&raw[..7]), None);

        // Unknown tag
        let mut bad_tag = vec![2, 0, 0, 0, 0x99, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(decode_posix_acl(&bad_tag), None);
        bad_tag[4] = 0x01;
        bad_tag[6] = 0x08; // invalid perm bit
        assert_eq!(decode_posix_acl(&bad_tag), None);
    }
}
