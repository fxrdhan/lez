// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2
//! Drops privileges that `lez` never needs at startup using Landlock on Linux.
//!
//! `lez` only reads directory entries, metadata, and files to render output, so
//! writes, program execution, and external signals are always denied. Unix
//! domain sockets and network access are denied as well unless the active view
//! needs them:
//! - user or group columns (`Details`, `GridDetails`, or `Json`) may resolve
//!   names through NSS, nscd, or LDAP over Unix sockets or the network;
//! - Linux SELinux `--context` (`-Z`) calls `libselinux`'s
//!   `selinux_raw_to_trans_context`, which talks to `mcstransd` over a Unix
//!   socket.

use crate::options::Options;
use crate::output::{Mode, details, grid_details, json, table};

/// Privileges that must stay open after startup for the chosen [`Options`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxPolicy {
    pub allow_unix_sockets: bool,
    pub allow_network: bool,
}

impl SandboxPolicy {
    /// Derives the least-privilege policy needed to execute `options`.
    #[must_use]
    pub fn from_options(options: &Options) -> Self {
        let table: Option<&table::Options> = match options.view.mode {
            Mode::Details(details::Options { ref table, .. })
            | Mode::GridDetails(grid_details::Options {
                details: details::Options { ref table, .. },
                ..
            })
            | Mode::Json(json::Options {
                details: Some(details::Options { ref table, .. }),
                ..
            }) => table.as_ref(),
            _ => None,
        };

        let Some(table) = table else {
            return Self {
                allow_unix_sockets: false,
                allow_network: false,
            };
        };

        // `users.rs` and `groups.rs` still consult `env.users()` under `-n`, so
        // keep account-resolution sockets open whenever either column is shown.
        let resolves_accounts = table.columns.user || table.columns.group;
        let translates_selinux = table.columns.security_context;

        Self {
            allow_unix_sockets: resolves_accounts || translates_selinux,
            allow_network: resolves_accounts,
        }
    }
}

/// Applies the Landlock ruleset implied by `policy` to the calling thread and
/// any threads spawned later (including the rayon pool).
///
/// Best effort: kernels without Landlock, or with an older ABI, apply the
/// subset they support and log the outcome via `log`.
#[cfg(target_os = "linux")]
pub fn restrict(policy: SandboxPolicy) {
    match try_restrict(policy) {
        Ok(status) => log::debug!("Landlock: {status:?}"),
        Err(err) => log::warn!("Landlock: {err}"),
    }
}

#[cfg(target_os = "linux")]
fn try_restrict(
    policy: SandboxPolicy,
) -> Result<landlock::RestrictionStatus, landlock::RulesetError> {
    use landlock::{ABI, Access, AccessFs, AccessNet, Ruleset, RulesetAttr, Scope};

    let abi = ABI::V10;
    let mut access_fs = AccessFs::from_write(abi) | AccessFs::Execute;
    if policy.allow_unix_sockets {
        access_fs.remove(AccessFs::ResolveUnix);
    }

    // No path/port rules are added, so every handled right is denied.
    let mut ruleset = Ruleset::default()
        .handle_access(access_fs)?
        .scope(Scope::Signal)?;
    if !policy.allow_unix_sockets {
        ruleset = ruleset.scope(Scope::AbstractUnixSocket)?;
    }
    if !policy.allow_network {
        ruleset = ruleset.handle_access(AccessNet::from_all(abi))?;
    }
    ruleset.create()?.restrict_self()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::file_config::FileConfig;
    use crate::options::parser::test::mock_cli;
    use crate::options::vars::test::MockVars;

    fn policy_for(args: &[&str], config: &FileConfig) -> SandboxPolicy {
        let options =
            Options::deduce_with_config(&mock_cli(args.to_vec()), &MockVars::default(), config)
                .expect("deduce options");
        SandboxPolicy::from_options(&options)
    }

    #[test]
    fn plain_views_deny_sockets_and_network() {
        let none = FileConfig::default();
        let closed = SandboxPolicy {
            allow_unix_sockets: false,
            allow_network: false,
        };
        for args in [
            &[][..],
            &["-1"],
            &["--grid"],
            &["-T"],
            &["-R"],
            &["--zero"],
            &["--code"],
            &["--explain"],
            &["--json"],
            &["-l", "--no-user"],
            &["--json", "-l", "--no-user"],
        ] {
            assert_eq!(policy_for(args, &none), closed, "{args:?}");
        }
    }

    #[test]
    fn selinux_context_only_opens_unix_sockets() {
        let none = FileConfig::default();
        let unix_only = SandboxPolicy {
            allow_unix_sockets: true,
            allow_network: false,
        };
        for args in [
            &["-l", "--no-user", "-Z"][..],
            &["-lG", "--no-user", "-Z"],
            &["--json", "-l", "--no-user", "-Z"],
        ] {
            assert_eq!(policy_for(args, &none), unix_only, "{args:?}");
        }
    }

    #[test]
    fn account_columns_open_unix_sockets_and_network() {
        let none = FileConfig::default();
        let open = SandboxPolicy {
            allow_unix_sockets: true,
            allow_network: true,
        };
        for args in [
            &["-l"][..],
            &["-lG"],
            &["--json", "-l"],
            &["-l", "--no-user", "-g"],
            &["--json", "-l", "--no-user", "-g"],
            &["-l", "-n"],
            &["-l", "-Z"],
        ] {
            assert_eq!(policy_for(args, &none), open, "{args:?}");
        }
    }

    #[test]
    fn config_driven_columns_shape_policy() {
        let mut long_mode = FileConfig::default();
        long_mode.display.mode = Some("long".to_owned());
        assert_eq!(
            policy_for(&[], &long_mode),
            SandboxPolicy {
                allow_unix_sockets: true,
                allow_network: true,
            }
        );

        let mut with_selinux = FileConfig::default();
        with_selinux.display.security_context = Some(true);
        assert_eq!(
            policy_for(&["-l", "--no-user"], &with_selinux),
            SandboxPolicy {
                allow_unix_sockets: true,
                allow_network: false,
            }
        );

        let mut with_group = FileConfig::default();
        with_group.display.group = Some(true);
        assert_eq!(
            policy_for(&["-l", "--no-user"], &with_group),
            SandboxPolicy {
                allow_unix_sockets: true,
                allow_network: true,
            }
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn full_lockdown_denies_write_exec_and_network() {
        use landlock::RulesetStatus;
        use std::fs::OpenOptions;
        use std::io::ErrorKind;
        use std::net::TcpListener;
        use std::process::Command;

        // Avoid relying on `/bin/true` or `/usr/bin/true`, neither of which
        // exists inside the Nix Linux build sandbox.
        let exec_target = std::env::current_exe().expect("resolve current test executable");

        std::thread::spawn(move || {
            let status = try_restrict(SandboxPolicy {
                allow_unix_sockets: false,
                allow_network: false,
            })
            .expect("apply Landlock ruleset");
            if status.ruleset == RulesetStatus::NotEnforced {
                return;
            }

            assert!(OpenOptions::new().read(true).open("/dev/null").is_ok());

            let write_err = OpenOptions::new()
                .write(true)
                .open("/dev/null")
                .expect_err("write must be denied");
            assert_eq!(write_err.kind(), ErrorKind::PermissionDenied);

            let exec_err = Command::new(&exec_target)
                .arg("--help")
                .status()
                .expect_err("exec must be denied");
            assert_eq!(exec_err.kind(), ErrorKind::PermissionDenied);

            if let Err(net_err) = TcpListener::bind("127.0.0.1:0") {
                assert_eq!(net_err.kind(), ErrorKind::PermissionDenied);
            }
        })
        .join()
        .expect("sandbox thread completed");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unix_socket_policy_controls_pathname_socket_access() {
        use landlock::RulesetStatus;
        use std::fs::OpenOptions;
        use std::io::ErrorKind;
        use std::os::unix::net::{UnixListener, UnixStream};

        let dir = tempfile::tempdir().expect("create temp dir");
        let sock_path = dir.path().join("probe.sock");
        let _listener = UnixListener::bind(&sock_path).expect("bind unix socket");

        let allowed_path = sock_path.clone();
        std::thread::spawn(move || {
            let status = try_restrict(SandboxPolicy {
                allow_unix_sockets: true,
                allow_network: false,
            })
            .expect("apply unix-socket policy");
            assert!(
                UnixStream::connect(&allowed_path).is_ok(),
                "unix socket connect must stay allowed"
            );
            if status.ruleset != RulesetStatus::NotEnforced {
                let write_err = OpenOptions::new()
                    .write(true)
                    .open("/dev/null")
                    .expect_err("write must still be denied");
                assert_eq!(write_err.kind(), ErrorKind::PermissionDenied);
            }
        })
        .join()
        .expect("allowed thread completed");

        let denied_path = sock_path;
        std::thread::spawn(move || {
            let status = try_restrict(SandboxPolicy {
                allow_unix_sockets: false,
                allow_network: false,
            })
            .expect("apply closed policy");
            if status.ruleset == RulesetStatus::NotEnforced {
                return;
            }
            if let Err(err) = UnixStream::connect(&denied_path) {
                assert_eq!(err.kind(), ErrorKind::PermissionDenied);
            }
        })
        .join()
        .expect("denied thread completed");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn restrict_runs_without_panicking() {
        std::thread::spawn(|| {
            restrict(SandboxPolicy {
                allow_unix_sockets: false,
                allow_network: false,
            });
            assert!(std::fs::File::open("/dev/null").is_ok());
        })
        .join()
        .expect("restrict thread completed");
    }
}
