// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! `packaging/install.sh`, the `curl | bash` installer, run offline against
//! stand-ins for `uname`, `ldd`, `curl` and `cargo`. A platform it recognises
//! either downloads the release's prebuilt binary or, where the release has
//! none, builds that release with Cargo; anything else is refused.

#![cfg(unix)]

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use crate::common::TempTestDir;

const TAG: &str = "v9.9.9";

/// What a download installs: a `lez` that only names itself.
const STAND_IN_LEZ: &str = "#!/bin/sh\necho stand-in lez\n";

/// Prints the platform the test names.
const UNAME: &str = r#"#!/bin/sh
case "$1" in
    -s) echo "$STUB_OS" ;;
    -m) echo "$STUB_ARCH" ;;
    *) exit 1 ;;
esac
"#;

/// Names the C library the test names, each the way its own `ldd` does:
/// glibc's on stdout, musl's on stderr and with a failing status.
const LDD: &str = r#"#!/bin/sh
case "$STUB_LIBC" in
    musl)
        echo "musl libc (x86_64)" >&2
        echo "Version 1.2.5" >&2
        exit 1
        ;;
    *) echo "ldd (GNU libc) 2.39" ;;
esac
"#;

/// Answers the API with the release below and serves the assets it lists.
/// Any other URL fails the way `curl -f` fails on a 404.
const CURL: &str = r#"#!/bin/sh
url=""
out=""
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out="$2"; shift 2 ;;
        -*) shift ;;
        *) url="$1"; shift ;;
    esac
done
echo "curl $url" >> "$STUB_LOG"
case "$url" in
    https://api.github.com/*) cat "$STUB_RELEASE" ;;
    *)
        if grep -qF "\"$url\"" "$STUB_RELEASE"; then
            cp "$STUB_ARCHIVE" "$out"
        else
            echo "curl: (22) The requested URL returned error: 404" >&2
            exit 22
        fi
        ;;
esac
"#;

const CARGO: &str = r#"#!/bin/sh
echo "cargo $*" >> "$STUB_LOG"
"#;

/// The release the API answers with.
#[derive(Clone, Copy)]
enum Release {
    /// The one the release workflow builds, read from its matrix of targets.
    AsTheWorkflowBuilds,
    /// One as the release workflow now builds them: for Linux, a glibc and a
    /// static musl binary on each of x86_64 and ARM64.
    WithMusl,
    /// One as v0.29.1 was: Linux on ARM64, and nothing for musl.
    WithLinuxArm64,
    /// One as they were up to v0.29.0, with neither.
    WithoutLinuxArm64,
}

/// The C library `ldd` reports on the system the installer runs on.
#[derive(Clone, Copy, Debug)]
enum Libc {
    Glibc,
    Musl,
}

/// The latest release as the GitHub API prints it, cut down to what the
/// installer reads: prebuilt binaries for Linux on x86_64, for macOS and for
/// Windows, and whichever other Linux binaries the release has.
fn release_json(release: Release) -> String {
    let more_linux: &[&str] = match release {
        Release::AsTheWorkflowBuilds => &[],
        Release::WithMusl => &[
            "lez_aarch64-unknown-linux-gnu.tar.gz",
            "lez_x86_64-unknown-linux-musl.tar.gz",
            "lez_aarch64-unknown-linux-musl.tar.gz",
        ],
        Release::WithLinuxArm64 => &["lez_aarch64-unknown-linux-gnu.tar.gz"],
        Release::WithoutLinuxArm64 => &[],
    };
    let names: Vec<String> = if matches!(release, Release::AsTheWorkflowBuilds) {
        super::binstall_metadata::release_archives()
            .into_iter()
            .map(|(target, archive)| format!("lez_{target}.{archive}"))
            .collect()
    } else {
        [
            "lez_x86_64-unknown-linux-gnu.tar.gz",
            "lez_aarch64-apple-darwin.tar.gz",
            "lez_x86_64-apple-darwin.tar.gz",
            "lez_x86_64-pc-windows-msvc.zip",
        ]
        .into_iter()
        .chain(more_linux.iter().copied())
        .map(str::to_owned)
        .collect()
    };
    let assets = names
        .iter()
        .map(|name| {
            format!(
                "    {{\n      \"name\": \"{name}\",\n      \"browser_download_url\": \
                 \"https://github.com/fxrdhan/lez/releases/download/{TAG}/{name}\"\n    }}"
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    format!("{{\n  \"tag_name\": \"{TAG}\",\n  \"assets\": [\n{assets}\n  ]\n}}\n")
}

struct Run {
    output: Output,
    /// Each URL the installer fetched and each `cargo` command it ran.
    log: String,
    /// The `lez` it put in `INSTALL_DIR`, if any.
    installed: Option<String>,
}

impl Run {
    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn ran_cargo(&self) -> bool {
        self.log.lines().any(|line| line.starts_with("cargo "))
    }
}

/// On a glibc system, which every platform but the musl ones is tested as.
fn run_installer(release: Release, os: &str, arch: &str, with_cargo: bool) -> Run {
    run_installer_on(release, os, arch, Libc::Glibc, with_cargo)
}

fn run_installer_on(release: Release, os: &str, arch: &str, libc: Libc, with_cargo: bool) -> Run {
    let dir = TempTestDir::new("install_sh");
    let bin = dir.create_dir("bin");
    let stand_ins = [("uname", UNAME), ("ldd", LDD), ("curl", CURL)]
        .into_iter()
        .chain(with_cargo.then_some(("cargo", CARGO)));
    for (name, script) in stand_ins {
        let path = bin.join(name);
        fs::write(&path, script).expect("failed to write a stand-in");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .expect("failed to make a stand-in executable");
    }

    let release = dir.create_file("release.json", release_json(release).as_bytes());
    let staged = dir.create_file("staged/lez", STAND_IN_LEZ.as_bytes());
    let archive = dir.path().join("archive.tar.gz");
    let tar = Command::new("tar")
        .arg("czf")
        .arg(&archive)
        .arg("-C")
        .arg(staged.parent().expect("the staged lez has a parent"))
        .arg("lez")
        .status()
        .expect("failed to run tar");
    assert!(tar.success(), "tar could not build the release archive");

    // The stand-ins come first, and a directory with a real `cargo` is left
    // out, so that only the stand-in, if there is one, can be found.
    let path = env::join_paths(
        std::iter::once(bin).chain(
            env::split_paths(&env::var_os("PATH").unwrap_or_default())
                .filter(|dir| !dir.join("cargo").exists()),
        ),
    )
    .expect("PATH should join");

    let log = dir.path().join("log");
    let install_dir = dir.path().join("install");
    let output = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/install.sh"))
        .env("PATH", path)
        .env("STUB_OS", os)
        .env("STUB_ARCH", arch)
        .env(
            "STUB_LIBC",
            match libc {
                Libc::Glibc => "glibc",
                Libc::Musl => "musl",
            },
        )
        .env("STUB_LOG", &log)
        .env("STUB_RELEASE", &release)
        .env("STUB_ARCHIVE", &archive)
        .env("INSTALL_DIR", &install_dir)
        .output()
        .expect("failed to run bash");

    Run {
        output,
        log: fs::read_to_string(&log).unwrap_or_default(),
        installed: fs::read_to_string(install_dir.join("lez")).ok(),
    }
}

/// Linux and macOS on either architecture install the release's binary,
/// whichever name `uname -m` gives the architecture. A glibc system takes the
/// glibc binary though the release has a musl one too.
#[test]
fn a_platform_with_a_prebuilt_binary_downloads_it() {
    for (os, arch, target) in [
        ("Linux", "x86_64", "x86_64-unknown-linux-gnu"),
        ("Linux", "amd64", "x86_64-unknown-linux-gnu"),
        ("Linux", "aarch64", "aarch64-unknown-linux-gnu"),
        ("Linux", "arm64", "aarch64-unknown-linux-gnu"),
        ("Darwin", "arm64", "aarch64-apple-darwin"),
        ("Darwin", "x86_64", "x86_64-apple-darwin"),
    ] {
        let run = run_installer(Release::WithMusl, os, arch, true);
        assert!(run.output.status.success(), "{os} {arch}: {}", run.stderr());
        let download = format!(
            "curl https://github.com/fxrdhan/lez/releases/download/{TAG}/lez_{target}.tar.gz"
        );
        assert!(run.log.contains(&download), "{os} {arch}: {}", run.log);
        assert!(!run.ran_cargo(), "{os} {arch}: {}", run.log);
        assert_eq!(run.installed.as_deref(), Some(STAND_IN_LEZ), "{os} {arch}");
    }
}

/// Where the C library is musl, as on Alpine, the glibc binary cannot start:
/// the loader it names is not there. Such a system takes the static musl
/// binary, on either architecture. `ldd` is not what names the system, so
/// macOS takes its own binary whatever an `ldd` there would say.
#[test]
fn a_musl_system_downloads_the_musl_binary() {
    for (os, arch, target) in [
        ("Linux", "x86_64", "x86_64-unknown-linux-musl"),
        ("Linux", "amd64", "x86_64-unknown-linux-musl"),
        ("Linux", "aarch64", "aarch64-unknown-linux-musl"),
        ("Linux", "arm64", "aarch64-unknown-linux-musl"),
        ("Darwin", "arm64", "aarch64-apple-darwin"),
    ] {
        let run = run_installer_on(Release::WithMusl, os, arch, Libc::Musl, true);
        assert!(run.output.status.success(), "{os} {arch}: {}", run.stderr());
        let download = format!(
            "curl https://github.com/fxrdhan/lez/releases/download/{TAG}/lez_{target}.tar.gz"
        );
        assert!(run.log.contains(&download), "{os} {arch}: {}", run.log);
        assert!(!run.log.contains("linux-gnu"), "{os} {arch}: {}", run.log);
        assert!(!run.ran_cargo(), "{os} {arch}: {}", run.log);
        assert_eq!(run.installed.as_deref(), Some(STAND_IN_LEZ), "{os} {arch}");
    }
}

/// FreeBSD takes the release's FreeBSD binary on either architecture, which
/// `uname -m` calls `amd64` and `arm64` there.
#[test]
fn freebsd_downloads_the_freebsd_binary() {
    for (arch, target) in [
        ("amd64", "x86_64-unknown-freebsd"),
        ("arm64", "aarch64-unknown-freebsd"),
    ] {
        let run = run_installer(Release::AsTheWorkflowBuilds, "FreeBSD", arch, true);
        assert!(run.output.status.success(), "{arch}: {}", run.stderr());
        let download = format!(
            "curl https://github.com/fxrdhan/lez/releases/download/{TAG}/lez_{target}.tar.gz"
        );
        assert!(run.log.contains(&download), "{arch}: {}", run.log);
        assert!(!run.ran_cargo(), "{arch}: {}", run.log);
        assert_eq!(run.installed.as_deref(), Some(STAND_IN_LEZ), "{arch}");
    }
}

/// Each platform the installer has a name for gets a binary from the release
/// the workflow builds, under the name the installer asks for: with no Cargo
/// to fall back on, it still installs. `INSTALL.md` lists the archive it took.
#[test]
fn every_platform_the_installer_names_is_one_the_release_workflow_builds() {
    let install_md = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("INSTALL.md"))
        .expect("failed to read INSTALL.md");
    for (os, arch, libc) in [
        ("Linux", "x86_64", Libc::Glibc),
        ("Linux", "aarch64", Libc::Glibc),
        ("Linux", "x86_64", Libc::Musl),
        ("Linux", "aarch64", Libc::Musl),
        ("Darwin", "arm64", Libc::Glibc),
        ("Darwin", "x86_64", Libc::Glibc),
        ("FreeBSD", "amd64", Libc::Glibc),
        ("FreeBSD", "arm64", Libc::Glibc),
    ] {
        let run = run_installer_on(Release::AsTheWorkflowBuilds, os, arch, libc, false);
        assert!(
            run.output.status.success(),
            "{os} {arch} {libc:?}: {}",
            run.stderr()
        );
        assert_eq!(
            run.installed.as_deref(),
            Some(STAND_IN_LEZ),
            "{os} {arch} {libc:?}"
        );
        let archive = run
            .log
            .lines()
            .filter_map(|line| line.rsplit('/').next())
            .find(|name| name.starts_with("lez_"))
            .unwrap_or_else(|| panic!("{os} {arch} {libc:?}: no archive fetched: {}", run.log));
        assert!(
            install_md.contains(&format!("`{archive}`")),
            "{os} {arch} {libc:?}: INSTALL.md does not list {archive}"
        );
    }
}

/// No release up to v0.29.1 has a musl binary. The installer used to put the
/// glibc one on a musl system all the same, where it cannot run; it builds
/// the release's tag with Cargo instead, as for any platform a release has
/// no binary for.
#[test]
fn a_musl_system_is_not_given_the_glibc_binary() {
    for arch in ["x86_64", "aarch64"] {
        let run = run_installer_on(Release::WithLinuxArm64, "Linux", arch, Libc::Musl, true);
        assert!(run.output.status.success(), "{arch}: {}", run.stderr());
        assert!(!run.log.contains("linux-gnu"), "{arch}: {}", run.log);
        let build =
            format!("cargo install --git https://github.com/fxrdhan/lez.git --tag {TAG} --locked");
        assert!(run.log.contains(&build), "{arch}: {}", run.log);
        assert_eq!(run.installed, None, "{arch}");
    }
}

/// No release up to v0.29.0 has a binary for Linux on ARM64. The installer
/// used to ask for one anyway and stop at the 404; where the latest release
/// has none for the platform, it builds the release's tag with Cargo.
#[test]
fn a_release_without_a_binary_for_the_platform_is_built_with_cargo() {
    for arch in ["aarch64", "arm64"] {
        let run = run_installer(Release::WithoutLinuxArm64, "Linux", arch, true);
        assert!(run.output.status.success(), "{arch}: {}", run.stderr());
        let fetched: Vec<&str> = run
            .log
            .lines()
            .filter(|line| line.starts_with("curl "))
            .collect();
        assert_eq!(
            fetched,
            ["curl https://api.github.com/repos/fxrdhan/lez/releases/latest"],
            "{arch}: only the release should be looked up"
        );
        let build =
            format!("cargo install --git https://github.com/fxrdhan/lez.git --tag {TAG} --locked");
        assert!(run.log.contains(&build), "{arch}: {}", run.log);
        assert_eq!(run.installed, None, "{arch}");
    }
}

/// Without Cargo it cannot build one either, and says what to do instead.
#[test]
fn a_release_without_a_binary_and_no_cargo_says_how_to_install() {
    let run = run_installer(Release::WithoutLinuxArm64, "Linux", "aarch64", false);
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stderr());
    let stderr = run.stderr();
    assert!(
        stderr.contains(&format!(
            "{TAG} has no prebuilt binary for aarch64-unknown-linux-gnu"
        )),
        "{stderr}"
    );
    assert!(stderr.contains("https://rustup.rs"), "{stderr}");
    assert!(stderr.contains("INSTALL.md"), "{stderr}");
    assert!(!stderr.contains("404"), "{stderr}");
}

/// A system or an architecture it has no name for is refused before
/// anything is fetched.
#[test]
fn an_unknown_platform_is_refused() {
    for (os, arch, message) in [
        ("NetBSD", "amd64", "Unsupported operating system: NetBSD"),
        ("Linux", "riscv64", "Unsupported CPU architecture: riscv64"),
    ] {
        let run = run_installer(Release::WithMusl, os, arch, true);
        assert_eq!(run.output.status.code(), Some(1), "{os} {arch}");
        assert!(
            run.stderr().contains(message),
            "{os} {arch}: {}",
            run.stderr()
        );
        assert!(run.log.is_empty(), "{os} {arch}: {}", run.log);
    }
}
