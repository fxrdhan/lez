<!--
SPDX-FileCopyrightText: 2023-2024 Christina Sørensen
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-FileContributor: Christina Sørensen
SPDX-FileContributor: fxrdhan

SPDX-License-Identifier: EUPL-1.2
-->
# Installation

`lez` is available for macOS, Linux, Windows and FreeBSD across several installation channels.

### Homebrew (macOS & Linux)

Install from the official [fxrdhan tap](https://github.com/fxrdhan/homebrew-tap):

```bash
brew install fxrdhan/tap/lez
```

Or install the latest development build from `main`:

```bash
brew install --HEAD fxrdhan/tap/lez
```

### Standalone Shell Installer (Linux, macOS & FreeBSD)

Download and install the latest prebuilt binary to `~/.local/bin` in one step:

```bash
curl -fsSL https://raw.githubusercontent.com/fxrdhan/lez/main/packaging/install.sh | bash
```

It downloads the release's prebuilt binary for Linux on x86_64 and ARM64, for
macOS on Apple silicon and Intel, and for FreeBSD on x86_64 and ARM64, where it
needs `pkg install bash curl` first; to put it somewhere else, set `INSTALL_DIR`,
as in `curl ... | INSTALL_DIR="$HOME/bin" bash`. On a Linux system whose C
library is musl, such as Alpine, it takes the static musl binary. Where the
release has no binary for the platform, it builds the same release with Cargo
if Cargo is installed, which puts `lez` in `~/.cargo/bin`.

### Prebuilt Binaries

Every [release](https://github.com/fxrdhan/lez/releases/latest) carries a build
for each of these platforms, with their SHA-256 checksums in its notes:

| Platform | File |
| --- | --- |
| Linux, x86_64 | `lez_x86_64-unknown-linux-gnu.tar.gz` |
| Linux, ARM64 | `lez_aarch64-unknown-linux-gnu.tar.gz` |
| Linux, x86_64, static (musl) | `lez_x86_64-unknown-linux-musl.tar.gz` |
| Linux, ARM64, static (musl) | `lez_aarch64-unknown-linux-musl.tar.gz` |
| Debian and Ubuntu, x86_64 | `lez_<version>-1_amd64.deb` |
| Debian and Ubuntu, ARM64 | `lez_<version>-1_arm64.deb` |
| macOS, Apple silicon | `lez_aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `lez_x86_64-apple-darwin.tar.gz` |
| iOS, ARM64 (jailbroken) | `lez_aarch64-apple-ios.tar.gz` |
| Windows, x86_64 | `lez_x86_64-pc-windows-msvc.zip` |
| Windows, ARM64 | `lez_aarch64-pc-windows-msvc.zip` |
| FreeBSD, x86_64 | `lez_x86_64-unknown-freebsd.tar.gz` |
| FreeBSD, ARM64 | `lez_aarch64-unknown-freebsd.tar.gz` |

Each archive holds the `lez` binary (`lez.exe` on Windows), to put in a
directory on your `PATH`. The `.deb` also installs the man pages and the bash,
zsh and fish completions; on ARM64, it is the one ending in `_arm64.deb`:

```bash
sudo apt install ./lez_<version>-1_amd64.deb
```

The FreeBSD binaries are linked against FreeBSD 14.0, the first release of the
oldest major release still supported. Releases carry them starting with v0.31.0.

The man pages and the completions for every shell are attached to each release
as well, as `man-v<version>.tar.gz` and `completions-v<version>.tar.gz`.

#### The static musl binaries

The `-musl` archives hold a statically linked binary, which asks the system for
no C library. It is the one for Alpine, where the `-gnu` binary does not start,
and for a distribution whose glibc is older than the `-gnu` binary asks for.

Elsewhere, prefer the `-gnu` binary. A static binary cannot load the system's
NSS modules, so it reads user and group names from `/etc/passwd` and
`/etc/group` alone: an owner known only through LDAP, SSSD or systemd-homed is
listed by number. It is also the slower of the two on a large listing.

#### The iOS binary

`lez_aarch64-apple-ios.tar.gz` is for a terminal on a jailbroken iPhone or
iPad, built for iOS 12.0 and later. It is not signed, and it has never been run
on a device: what it is built from runs in the iOS simulator. Extended
attributes, mount details and file flags are not read on iOS, so `-@`, `-M`
and `-O` show none.

To build it yourself, on a Mac with Xcode, give the deployment target. Without
it the C libraries in the binary are built for a newer iOS than Rust links
for, and the link fails:

```bash
rustup target add aarch64-apple-ios
IPHONEOS_DEPLOYMENT_TARGET=12.0 cargo build --release --target aarch64-apple-ios
```

### Windows

Download `lez_x86_64-pc-windows-msvc.zip`, or `lez_aarch64-pc-windows-msvc.zip`
on ARM, from the [latest release](https://github.com/fxrdhan/lez/releases/latest).
Extract `lez.exe` into a folder of your choice and add that folder to your
`PATH`.

`cargo install lez` builds it on Windows too, with the Visual Studio C++ build
tools that Rust's MSVC toolchain needs. By default lez reads its configuration
from `%APPDATA%\lez`. For PowerShell completions, see [PowerShell](#powershell).

### Cargo / crates.io

Install `lez` from crates.io:

```bash
cargo install lez
```

Or install the precompiled binary instantly via `cargo-binstall`:

```bash
cargo binstall lez
```

To track the latest commit on `main` instead:

```bash
cargo install --git https://github.com/fxrdhan/lez.git
```

Or clone and build from your local copy:

```bash
git clone https://github.com/fxrdhan/lez.git
cd lez
cargo install --path .
```

Cargo will compile the `lez` binary and install it to your Cargo binary directory (`$HOME/.cargo/bin`).

Building requires a C compiler and libgit2 for the `git2` crate. To skip Git
support entirely and drop that requirement:

```bash
cargo install lez --no-default-features
```

### Nix (Linux, macOS)

> **Note**
> Installing packages imperatively isn't idiomatic Nix, as this can lead to [many issues](https://stop-using-nix-env.privatevoid.net/).

`lez` ships a flake, so you can run it without installing anything:

```shell
nix run github:fxrdhan/lez
```

Pass arguments after `--`, for example `nix run github:fxrdhan/lez -- -la --icons`.

To install it into a profile:

```shell
nix profile install github:fxrdhan/lez
```

To add it to a NixOS or home-manager configuration, add this repository as a
flake input and use its `packages.${system}.default` output.

**Binary cache**

CI builds `x86_64-linux` flake outputs and pushes them to a public
[Cachix](https://www.cachix.org) cache (from `dev`, `main`, and pull requests),
so `x86_64-linux` users can substitute prebuilt outputs instead of compiling
from source. macOS (`aarch64-darwin`) and `aarch64-linux` are not currently
cached and build locally:

```bash
cachix use lez
nix run github:fxrdhan/lez
```

### Manual build

```shell
git clone https://github.com/fxrdhan/lez.git
cd lez
cargo build --release
sudo install -m 755 target/release/lez /usr/local/bin/lez
```

Man pages are generated from the sources in `man/` with `pandoc`; the `just man`
recipe builds them and `just mangen` writes them into the target directory.

### Completions

Shell completions live in [`completions/`](completions/), and each release
attaches them as `completions-v<version>.tar.gz`. Homebrew, the `.deb` and the
Nix package install the bash, zsh and fish ones for you. For any other install,
and for nushell and PowerShell, wire them up yourself.

The binary carries the same scripts, so an install that brings the binary alone,
such as mise or aqua, needs no clone: `lez --completions=SHELL` prints the one
for `bash`, `zsh`, `fish`, `nushell` or `powershell`. Save it where the steps
below put the file, or, in bash, load it directly:

```sh
source <(lez --completions=bash)
lez --completions=zsh > ~/.zfunc/_lez   # a folder in $fpath
lez --completions=fish > ~/.config/fish/completions/lez.fish
```

#### zsh

> **Note**
> Change `~/.zshrc` to your preferred zsh config file.

Clone the repository, then point `FPATH` at the completion directory —
replacing `<path_to_lez>` with wherever you cloned it:

```sh
git clone https://github.com/fxrdhan/lez.git
echo 'export FPATH="<path_to_lez>/completions/zsh:$FPATH"' >> ~/.zshrc
source ~/.zshrc
```

#### bash

```sh
sudo install -m 644 completions/bash/lez /usr/share/bash-completion/completions/lez
```

#### fish

```sh
install -m 644 completions/fish/lez.fish ~/.config/fish/completions/lez.fish
```

#### nushell

Add this line to your `config.nu`, replacing `<path_to_lez>` with wherever the
file is:

```nu
source <path_to_lez>/completions/nush/lez.nu
```

Or copy `lez.nu` into one of the directories in `$nu.user-autoload-dirs`, whose
files nushell loads at startup.

#### PowerShell

Add this line to your profile (the file `$PROFILE` names), replacing
`<path_to_lez>` with wherever the file is:

```powershell
. <path_to_lez>\completions\pwsh\_lez.ps1
```

#### zsh with homebrew

In case zsh completions don't work out of the box with homebrew, add the
following to your `~/.zshrc`:

```bash
if type brew &>/dev/null; then
    FPATH="$(brew --prefix)/share/zsh/site-functions:${FPATH}"
    autoload -Uz compinit
    compinit
fi
```

For reference:
- https://docs.brew.sh/Shell-Completion#configuring-completions-in-zsh
- https://github.com/Homebrew/brew/issues/8984
