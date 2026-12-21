// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! The system's users and groups: the names behind a file's owner and group.
//!
//! `uzers` looks them up everywhere but iOS. Its Apple support is gated on
//! macOS alone, so it does not build there (0.12.2), and the `native` module
//! below asks the C library the same questions instead. Both go by the names
//! `uzers` gives them, so the code that renders a user or a group reads the
//! same on every platform.

#[cfg(not(target_os = "ios"))]
pub use uzers::os::unix::GroupExt;
#[cfg(not(target_os = "ios"))]
pub use uzers::{Group, Groups, User, Users, UsersCache};

#[cfg(target_os = "ios")]
pub use self::native::{Group, GroupExt, Groups, User, Users, UsersCache};

/// Thread-safe caching wrapper around [`UsersCache`] using a lock-free
/// `OnceLock` for the current UID and `RwLock` read-fast-paths for user and
/// group lookups, so Rayon worker threads do not serialize on a single mutex.
pub struct ConcurrentUsersCache {
    current_uid: std::sync::OnceLock<crate::fs::fields::uid_t>,
    users: std::sync::RwLock<
        std::collections::HashMap<crate::fs::fields::uid_t, Option<std::sync::Arc<User>>>,
    >,
    groups: std::sync::RwLock<
        std::collections::HashMap<crate::fs::fields::gid_t, Option<std::sync::Arc<Group>>>,
    >,
    backend: std::sync::Mutex<UsersCache>,
}

// SAFETY: `UsersCache` contains `RefCell`/`Cell` inside `backend: Mutex<UsersCache>`,
// and `Mutex` guarantees exclusive access to it across threads.
unsafe impl Sync for ConcurrentUsersCache {}

impl Default for ConcurrentUsersCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ConcurrentUsersCache {
    #[must_use]
    pub fn new() -> Self {
        Self {
            current_uid: std::sync::OnceLock::new(),
            users: std::sync::RwLock::new(std::collections::HashMap::new()),
            groups: std::sync::RwLock::new(std::collections::HashMap::new()),
            backend: std::sync::Mutex::new(UsersCache::new()),
        }
    }
}

impl Users for ConcurrentUsersCache {
    fn get_user_by_uid(&self, uid: crate::fs::fields::uid_t) -> Option<std::sync::Arc<User>> {
        if let Some(hit) = self
            .users
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&uid)
            .cloned()
        {
            return hit;
        }
        let looked_up = self
            .backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_user_by_uid(uid);
        self.users
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(uid, looked_up.clone());
        looked_up
    }

    fn get_current_uid(&self) -> crate::fs::fields::uid_t {
        *self.current_uid.get_or_init(|| {
            self.backend
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_current_uid()
        })
    }

    #[cfg(not(target_os = "ios"))]
    fn get_user_by_name<S: AsRef<std::ffi::OsStr> + ?Sized>(
        &self,
        username: &S,
    ) -> Option<std::sync::Arc<User>> {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_user_by_name(username)
    }

    #[cfg(not(target_os = "ios"))]
    fn get_current_username(&self) -> Option<std::sync::Arc<std::ffi::OsStr>> {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_current_username()
    }

    #[cfg(not(target_os = "ios"))]
    fn get_effective_uid(&self) -> crate::fs::fields::uid_t {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_effective_uid()
    }

    #[cfg(not(target_os = "ios"))]
    fn get_effective_username(&self) -> Option<std::sync::Arc<std::ffi::OsStr>> {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_effective_username()
    }
}

impl Groups for ConcurrentUsersCache {
    fn get_group_by_gid(&self, gid: crate::fs::fields::gid_t) -> Option<std::sync::Arc<Group>> {
        if let Some(hit) = self
            .groups
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&gid)
            .cloned()
        {
            return hit;
        }
        let looked_up = self
            .backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_group_by_gid(gid);
        self.groups
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(gid, looked_up.clone());
        looked_up
    }

    #[cfg(not(target_os = "ios"))]
    fn get_group_by_name<S: AsRef<std::ffi::OsStr> + ?Sized>(
        &self,
        groupname: &S,
    ) -> Option<std::sync::Arc<Group>> {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_group_by_name(groupname)
    }

    #[cfg(not(target_os = "ios"))]
    fn get_current_gid(&self) -> crate::fs::fields::gid_t {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_current_gid()
    }

    #[cfg(not(target_os = "ios"))]
    fn get_current_groupname(&self) -> Option<std::sync::Arc<std::ffi::OsStr>> {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_current_groupname()
    }

    #[cfg(not(target_os = "ios"))]
    fn get_effective_gid(&self) -> crate::fs::fields::gid_t {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_effective_gid()
    }

    #[cfg(not(target_os = "ios"))]
    fn get_effective_groupname(&self) -> Option<std::sync::Arc<std::ffi::OsStr>> {
        self.backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_effective_groupname()
    }
}

#[cfg(test)]
mod concurrent_tests {
    use super::*;

    #[test]
    fn concurrent_cache_returns_consistent_records_across_threads() {
        let cache = std::sync::Arc::new(ConcurrentUsersCache::new());
        let expected_uid = cache.get_current_uid();
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let c = std::sync::Arc::clone(&cache);
                std::thread::spawn(move || {
                    assert_eq!(c.get_current_uid(), expected_uid);
                    let u1 = c.get_user_by_uid(expected_uid);
                    let u2 = c.get_user_by_uid(expected_uid);
                    assert_eq!(
                        u1.as_ref().map(|u| (u.uid(), u.name().to_owned())),
                        u2.as_ref().map(|u| (u.uid(), u.name().to_owned()))
                    );
                    let g1 = c.get_group_by_gid(0);
                    let g2 = c.get_group_by_gid(0);
                    assert_eq!(
                        g1.as_ref().map(|g| (g.gid(), g.name().to_owned())),
                        g2.as_ref().map(|g| (g.gid(), g.name().to_owned()))
                    );
                    assert_eq!(
                        c.get_user_by_uid(3_999_999_999)
                            .as_ref()
                            .map(|u| (u.uid(), u.name().to_owned())),
                        c.get_user_by_uid(3_999_999_999)
                            .as_ref()
                            .map(|u| (u.uid(), u.name().to_owned()))
                    );
                })
            })
            .collect();
        for h in handles {
            h.join().expect("thread join");
        }
    }
}

/// A fixed set of users and groups, for tests.
#[cfg(test)]
pub mod mock {
    #[cfg(target_os = "ios")]
    pub use super::native::MockUsers;
    #[cfg(not(target_os = "ios"))]
    pub use uzers::mock::MockUsers;
}

// Built for the tests of every Unix as well, where they hold it to what
// `uzers` answers: nothing can run them on iOS in CI.
#[cfg(any(target_os = "ios", test))]
mod native {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::{CStr, OsStr, OsString, c_char};
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;
    use std::ptr;
    use std::sync::Arc;

    use libc::{gid_t, uid_t};

    /// Where the buffer for a record's strings starts. `getpwuid_r` and
    /// `getgrgid_r` say when it is too small, and it is doubled.
    const FIRST_BUFFER: usize = 1024;

    /// Where the doubling stops: a record this large is treated as missing
    /// rather than asked for again.
    const LARGEST_BUFFER: usize = 1 << 20;

    /// A user of the system.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct User {
        uid: uid_t,
        primary_group: gid_t,
        name: Arc<OsStr>,
    }

    impl User {
        pub fn new<S: AsRef<OsStr> + ?Sized>(uid: uid_t, name: &S, primary_group: gid_t) -> Self {
            Self {
                uid,
                primary_group,
                name: Arc::from(name.as_ref()),
            }
        }

        #[must_use]
        pub fn uid(&self) -> uid_t {
            self.uid
        }

        #[must_use]
        pub fn name(&self) -> &OsStr {
            &self.name
        }

        #[must_use]
        pub fn primary_group_id(&self) -> gid_t {
            self.primary_group
        }
    }

    /// A group of the system.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Group {
        gid: gid_t,
        name: Arc<OsStr>,
        members: Vec<OsString>,
    }

    impl Group {
        pub fn new<S: AsRef<OsStr> + ?Sized>(gid: gid_t, name: &S) -> Self {
            Self {
                gid,
                name: Arc::from(name.as_ref()),
                members: Vec::new(),
            }
        }

        #[must_use]
        pub fn gid(&self) -> gid_t {
            self.gid
        }

        #[must_use]
        pub fn name(&self) -> &OsStr {
            &self.name
        }
    }

    /// The users a group lists as its members. A trait because `uzers` has
    /// it as one.
    pub trait GroupExt {
        fn members(&self) -> &[OsString];

        #[must_use]
        fn add_member<S: AsRef<OsStr> + ?Sized>(self, name: &S) -> Self;
    }

    impl GroupExt for Group {
        fn members(&self) -> &[OsString] {
            &self.members
        }

        fn add_member<S: AsRef<OsStr> + ?Sized>(mut self, name: &S) -> Self {
            self.members.push(name.as_ref().to_owned());
            self
        }
    }

    pub trait Users {
        fn get_user_by_uid(&self, uid: uid_t) -> Option<Arc<User>>;
        fn get_current_uid(&self) -> uid_t;
    }

    pub trait Groups {
        fn get_group_by_gid(&self, gid: gid_t) -> Option<Arc<Group>>;
    }

    /// The system's users and groups, each asked for once. An ID with no
    /// record is remembered as well, so a directory of files owned by one
    /// costs one lookup rather than one per file.
    #[derive(Default)]
    pub struct UsersCache {
        users: RefCell<HashMap<uid_t, Option<Arc<User>>>>,
        groups: RefCell<HashMap<gid_t, Option<Arc<Group>>>>,
        uid: Cell<Option<uid_t>>,
    }

    impl UsersCache {
        #[must_use]
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl Users for UsersCache {
        fn get_user_by_uid(&self, uid: uid_t) -> Option<Arc<User>> {
            self.users
                .borrow_mut()
                .entry(uid)
                .or_insert_with(|| user_by_uid(uid, FIRST_BUFFER).map(Arc::new))
                .clone()
        }

        fn get_current_uid(&self) -> uid_t {
            if let Some(uid) = self.uid.get() {
                return uid;
            }
            // SAFETY: `getuid` takes nothing and cannot fail.
            let uid = unsafe { libc::getuid() };
            self.uid.set(Some(uid));
            uid
        }
    }

    impl Groups for UsersCache {
        fn get_group_by_gid(&self, gid: gid_t) -> Option<Arc<Group>> {
            self.groups
                .borrow_mut()
                .entry(gid)
                .or_insert_with(|| group_by_gid(gid, FIRST_BUFFER).map(Arc::new))
                .clone()
        }
    }

    /// The bytes of a C string as an `OsStr`, or `None` for a null pointer.
    ///
    /// # Safety
    ///
    /// `text` is null or points to a NUL-terminated string that outlives the
    /// returned borrow.
    unsafe fn os_str<'a>(text: *const c_char) -> Option<&'a OsStr> {
        if text.is_null() {
            return None;
        }
        // SAFETY: as the caller promises.
        let text = unsafe { CStr::from_ptr(text) };
        Some(OsStr::from_bytes(text.to_bytes()))
    }

    /// The user database's record for `uid`, with a buffer of `buffer` bytes
    /// to start from.
    fn user_by_uid(uid: uid_t, buffer: usize) -> Option<User> {
        let mut strings = vec![0 as c_char; buffer.max(1)];
        loop {
            let mut record = MaybeUninit::<libc::passwd>::uninit();
            let mut found = ptr::null_mut();
            // SAFETY: every pointer is to a live local, and the length given
            // is the buffer's own.
            let status = unsafe {
                libc::getpwuid_r(
                    uid,
                    record.as_mut_ptr(),
                    strings.as_mut_ptr(),
                    strings.len(),
                    &raw mut found,
                )
            };
            if status == libc::ERANGE && strings.len() < LARGEST_BUFFER {
                strings.resize(strings.len() * 2, 0);
                continue;
            }
            if status != 0 || found.is_null() {
                return None;
            }
            // SAFETY: a non-null `found` is `record`, which the call filled
            // in, with its strings in `strings`. Both live to the end of the
            // loop body, and the name is copied before then.
            return unsafe {
                let record = &*found;
                os_str(record.pw_name).map(|name| User::new(uid, name, record.pw_gid))
            };
        }
    }

    /// The group database's record for `gid`, with a buffer of `buffer`
    /// bytes to start from.
    fn group_by_gid(gid: gid_t, buffer: usize) -> Option<Group> {
        let mut strings = vec![0 as c_char; buffer.max(1)];
        loop {
            let mut record = MaybeUninit::<libc::group>::uninit();
            let mut found = ptr::null_mut();
            // SAFETY: every pointer is to a live local, and the length given
            // is the buffer's own.
            let status = unsafe {
                libc::getgrgid_r(
                    gid,
                    record.as_mut_ptr(),
                    strings.as_mut_ptr(),
                    strings.len(),
                    &raw mut found,
                )
            };
            if status == libc::ERANGE && strings.len() < LARGEST_BUFFER {
                strings.resize(strings.len() * 2, 0);
                continue;
            }
            if status != 0 || found.is_null() {
                return None;
            }
            // SAFETY: a non-null `found` is `record`, which the call filled
            // in, with its strings and its member list in `strings`. The
            // list is null or ends with a null pointer, and everything is
            // copied before the buffer goes.
            return unsafe {
                let record = &*found;
                let mut group = Group::new(gid, os_str(record.gr_name)?);
                let mut member = record.gr_mem;
                // The list sits wherever in the buffer the C library put it,
                // which need not be where a pointer is aligned.
                while !member.is_null() {
                    let Some(name) = os_str(member.read_unaligned()) else {
                        break;
                    };
                    group = group.add_member(name);
                    member = member.add(1);
                }
                Some(group)
            };
        }
    }

    /// A fixed set of users and groups, for tests.
    #[cfg(test)]
    pub struct MockUsers {
        users: HashMap<uid_t, Arc<User>>,
        groups: HashMap<gid_t, Arc<Group>>,
        uid: uid_t,
    }

    #[cfg(test)]
    impl MockUsers {
        pub fn with_current_uid(uid: uid_t) -> Self {
            Self {
                users: HashMap::new(),
                groups: HashMap::new(),
                uid,
            }
        }

        pub fn add_user(&mut self, user: User) -> Option<Arc<User>> {
            self.users.insert(user.uid(), Arc::new(user))
        }

        pub fn add_group(&mut self, group: Group) -> Option<Arc<Group>> {
            self.groups.insert(group.gid(), Arc::new(group))
        }
    }

    #[cfg(test)]
    impl Users for MockUsers {
        fn get_user_by_uid(&self, uid: uid_t) -> Option<Arc<User>> {
            self.users.get(&uid).cloned()
        }

        fn get_current_uid(&self) -> uid_t {
            self.uid
        }
    }

    #[cfg(test)]
    impl Groups for MockUsers {
        fn get_group_by_gid(&self, gid: gid_t) -> Option<Arc<Group>> {
            self.groups.get(&gid).cloned()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// IDs worth asking about: the superuser's, whoever runs the tests,
        /// a few low ones that are system accounts on some hosts and nothing
        /// on others, and two that are no one's.
        fn ids() -> Vec<u32> {
            // SAFETY: neither takes anything, and neither can fail.
            let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
            vec![0, 1, 2, 12, 20, 100, uid, gid, 3_999_999_999, u32::MAX - 1]
        }

        #[test]
        fn the_current_user_is_the_one_running_the_tests() {
            // SAFETY: `getuid` takes nothing and cannot fail.
            let uid = unsafe { libc::getuid() };
            let cache = UsersCache::new();
            assert_eq!(cache.get_current_uid(), uid);
            assert_eq!(cache.get_current_uid(), uid);
        }

        #[test]
        fn a_record_is_looked_up_once() {
            let cache = UsersCache::new();
            for id in ids() {
                let (first, again) = (cache.get_user_by_uid(id), cache.get_user_by_uid(id));
                assert_eq!(first, again, "user {id}");
                if let (Some(first), Some(again)) = (first, again) {
                    assert!(Arc::ptr_eq(&first, &again), "user {id}");
                }

                let (first, again) = (cache.get_group_by_gid(id), cache.get_group_by_gid(id));
                assert_eq!(first, again, "group {id}");
                if let (Some(first), Some(again)) = (first, again) {
                    assert!(Arc::ptr_eq(&first, &again), "group {id}");
                }
            }
        }

        #[test]
        fn a_buffer_too_small_for_the_record_grows_until_it_fits() {
            for id in ids() {
                assert_eq!(user_by_uid(id, 1), user_by_uid(id, 1 << 16), "user {id}");
                assert_eq!(group_by_gid(id, 1), group_by_gid(id, 1 << 16), "group {id}");
            }
        }

        #[test]
        fn a_record_says_what_it_was_asked_for() {
            for id in ids() {
                if let Some(user) = user_by_uid(id, FIRST_BUFFER) {
                    assert_eq!(user.uid(), id);
                    assert!(!user.name().is_empty(), "user {id}");
                }
                if let Some(group) = group_by_gid(id, FIRST_BUFFER) {
                    assert_eq!(group.gid(), id);
                    assert!(!group.name().is_empty(), "group {id}");
                }
            }
        }

        /// What iOS gets is what `uzers` gives every other Unix.
        #[test]
        #[cfg(not(target_os = "ios"))]
        fn it_answers_as_uzers_does() {
            use uzers::os::unix::GroupExt as _;
            use uzers::{Groups as _, Users as _};

            let (ours, theirs) = (UsersCache::new(), uzers::UsersCache::new());
            assert_eq!(ours.get_current_uid(), theirs.get_current_uid());
            for id in ids() {
                assert_eq!(
                    ours.get_user_by_uid(id)
                        .map(|u| (u.name().to_owned(), u.primary_group_id())),
                    theirs
                        .get_user_by_uid(id)
                        .map(|u| (u.name().to_owned(), u.primary_group_id())),
                    "user {id}"
                );
                assert_eq!(
                    ours.get_group_by_gid(id)
                        .map(|g| (g.name().to_owned(), g.members().to_vec())),
                    theirs
                        .get_group_by_gid(id)
                        .map(|g| (g.name().to_owned(), g.members().to_vec())),
                    "group {id}"
                );
            }
        }

        #[test]
        fn the_mock_holds_what_it_was_given() {
            let mut users = MockUsers::with_current_uid(1000);
            assert!(users.add_user(User::new(1000, "enoch", 100)).is_none());
            assert!(
                users
                    .add_group(Group::new(100, "folk").add_member("enoch"))
                    .is_none()
            );

            assert_eq!(users.get_current_uid(), 1000);
            let user = users.get_user_by_uid(1000).expect("the user added");
            assert_eq!(
                (user.name(), user.primary_group_id()),
                ("enoch".as_ref(), 100)
            );
            let group = users.get_group_by_gid(100).expect("the group added");
            assert_eq!(group.name(), "folk");
            assert_eq!(group.members(), ["enoch"]);
            assert!(users.get_user_by_uid(1).is_none());
            assert!(users.get_group_by_gid(1).is_none());
        }
    }
}
