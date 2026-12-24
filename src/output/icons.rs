// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;

use nu_ansi_term::Style;
use phf::{Map, phf_map};

use crate::fs::{EmptyDirProbe, EmptyDirStatus, File};

#[non_exhaustive]
struct Icons;

#[rustfmt::skip]
impl Icons {
    const AUDIO: char           = '\u{f001}';  // 
    const BICEP: char           = '\u{e63b}';  // 
    const BINARY: char          = '\u{eae8}';  // 
    const BOOK: char            = '\u{e28b}';  // 
    const CALENDAR: char        = '\u{eab0}';  // 
    const CACHE: char           = '\u{f49b}';  // 
    const CAD: char             = '\u{f0eeb}'; // 󰻫
    const CLOCK: char           = '\u{f43a}';  // 
    const COMPRESSED: char      = '\u{f410}';  // 
    const CONFIG: char          = '\u{f107b}'; // 󱁻
    const LANG_CSS: char        = '\u{e749}';  // 
    const DATABASE: char        = '\u{f1c0}';  // 
    const DIFF: char            = '\u{f440}';  // 
    const DISK_IMAGE: char      = '\u{e271}';  // 
    const DOCKER: char          = '\u{e650}';  // 
    const DOCUMENT: char        = '\u{f1c2}';  // 
    const DOWNLOAD: char        = '\u{f01da}'; // 󰇚
    const EDA_SCH: char         = '\u{f0b45}'; // 󰭅
    const EDA_PCB: char         = '\u{eabe}';  // 
    const EMACS: char           = '\u{e632}';  // 
    const ESLINT: char          = '\u{e655}';  // 
    const FILE: char            = '\u{f15b}';  // 
    const FILE_3D: char         = '\u{f01a7}'; // 󰆧
    const FILE_CLOUD: char      = '\u{f102a}'; // 󱀪
    const FOLDER: char          = '\u{e5ff}';  // 
    const FOLDER_BUILD: char    = '\u{f19fc}'; // 󱧼
    const FOLDER_CLOUD: char    = '\u{f0163}'; // 󰅣
    const FOLDER_CONFIG: char   = '\u{e5fc}';  // 
    const FOLDER_CONTACTS: char = '\u{f024c}'; // 󰉌
    const FOLDER_DESKTOP: char  = '\u{f108}';  // 
    const FOLDER_DOCUMENTS: char= '\u{f0c82}'; // 󰲂
    const FOLDER_DOWNLOADS: char= '\u{f024d}'; // 󰉍
    const FOLDER_EXERCISM: char = '\u{ebe5}';  // 
    const FOLDER_FAVORITES: char= '\u{f069d}'; // 󰚝
    const FOLDER_GIT: char      = '\u{e5fb}';  // 
    const FOLDER_GITHUB: char   = '\u{e5fd}';  // 
    const FOLDER_HIDDEN: char   = '\u{f179e}'; // 󱞞
    const FOLDER_HOME: char     = '\u{f10b5}'; // 󱂵
    const FOLDER_KEY: char      = '\u{f08ac}'; // 󰢬
    const FOLDER_MAIL: char     = '\u{f01f0}'; // 󰇰
    const FOLDER_MOVIES: char   = '\u{f0fce}'; // 󰿎
    const FOLDER_MUSIC: char    = '\u{f1359}'; // 󱍙
    const FOLDER_NPM: char      = '\u{e5fa}';  // 
    const FOLDER_OCAML: char    = '\u{e67a}';  // 
    const FOLDER_OPEN: char     = '\u{f115}';  // 
    const FOLDER_PICTURES: char = '\u{f024f}'; // 󰉏
    const FOLDER_SRC: char      = '\u{f08de}'; // 󰣞
    const FOLDER_TRASH: char    = '\u{f1f8}';  // 
    const FOLDER_VIDEOS: char   = '\u{f03d}';  // 
    const FILE_UNKNOW: char     = '\u{f086f}'; // 󰡯
    const FONT: char            = '\u{f031}';  // 
    const FREECAD: char         = '\u{f336}';  // 
    const GIMP: char            = '\u{f338}';  // 
    const GIST_SECRET: char     = '\u{eafa}';  // 
    const GIT: char             = '\u{f02a2}'; // 󰊢
    const GODOT: char           = '\u{e65f}';  // 
    const GRADLE: char          = '\u{e660}';  // 
    const GRAPH: char           = '\u{f1049}'; // 󱁉
    const GRAPHQL: char         = '\u{e662}';  // 
    const GRUNT: char           = '\u{e611}';  // 
    const GTK: char             = '\u{f362}';  // 
    const GULP: char            = '\u{e610}';  // 
    const LANG_HTML: char       = '\u{f13b}';  // 
    const IMAGE: char           = '\u{f1c5}';  // 
    const INFO: char            = '\u{f129}';  // 
    const INTELLIJ: char        = '\u{e7b5}';  // 
    const JSON: char            = '\u{e60b}';  // 
    const KEY: char             = '\u{eb11}';  // 
    const KDENLIVE: char        = '\u{f33c}';  // 
    const KEYPASS: char         = '\u{f23e}';  // 
    const KICAD: char           = '\u{f34c}';  // 
    const KRITA: char           = '\u{f33d}';  // 
    const LANG_ADA: char        = '\u{e6b5}';  // 
    const LANG_ARDUINO: char    = '\u{f34b}';  // 
    const LANG_ASSEMBLY: char   = '\u{e637}';  // 
    const LANG_C: char          = '\u{e61e}';  // 
    const LANG_CLOJURE: char    = '\u{e768}';  // 
    const LANG_CPP: char        = '\u{e61d}';  // 
    const LANG_CSHARP: char     = '\u{f031b}'; // 󰌛
    const LANG_D: char          = '\u{e7af}';  // 
    const LANG_ELIXIR: char     = '\u{e62d}';  // 
    const LANG_FENNEL: char     = '\u{e6af}';  // 
    const LANG_FORTRAN: char    = '\u{f121a}'; // 󱈚
    const LANG_FSHARP: char     = '\u{e7a7}';  // 
    const LANG_GLEAM: char      = '\u{f09a5}'; // 󰦥
    const LANG_GO: char         = '\u{e65e}';  // 
    const LANG_GROOVY: char     = '\u{e775}';  // 
    const LANG_HASKELL: char    = '\u{e777}';  // 
    const LANG_HDL: char        = '\u{f035b}'; // 󰍛
    const LANG_HOLYC: char      = '\u{f00a2}'; // 󰂢
    const LANG_JANET: char      = '\u{f0af7}'; // 󰫷
    const LANG_JAVA: char       = '\u{e256}';  // 
    const LANG_JAVASCRIPT: char = '\u{e74e}';  // 
    const LANG_KOTLIN: char     = '\u{e634}';  // 
    const LANG_LISP: char       = '\u{e6b0}';  // 
    const LANG_LUA: char        = '\u{e620}';  // 
    const LANG_NIM: char        = '\u{e677}';  // 
    const LANG_OCAML: char      = '\u{e67a}';  // 
    const LANG_ODIN: char       = '\u{f0afc}'; // 󰫼
    const LANG_PERL: char       = '\u{e67e}';  // 
    const LANG_PHP: char        = '\u{e73d}';  // 
    const LANG_PYTHON: char     = '\u{e606}';  // 
    const LANG_R: char          = '\u{e68a}';  // 
    const LANG_RUBY: char       = '\u{e739}';  // 
    const LANG_RUBYRAILS: char  = '\u{e73b}';  // 
    const LANG_RUST: char       = '\u{e68b}';  // 
    const LANG_SASS: char       = '\u{e603}';  // 
    const LANG_SCALA: char      = '\u{e737}';  // 
    const LANG_SCHEME: char     = '\u{e6b1}';  // 
    const LANG_STYLUS: char     = '\u{e600}';  // 
    const LANG_TEX: char        = '\u{e69b}';  // 
    const LANG_TYPESCRIPT: char = '\u{e628}';  // 
    const LANG_V: char          = '\u{e6ac}';  // 
    const LANG_ZIG: char        = '\u{e6a9}';  // 
    const LIBRARY: char         = '\u{eb9c}';  // 
    const LICENSE: char         = '\u{f02d}';  // 
    const LOCK: char            = '\u{f023}';  // 
    const LOG: char             = '\u{f18d}';  // 
    const MAIL: char            = '\u{f003}';  // 
    const MAKE: char            = '\u{e673}';  // 
    const MARKDOWN: char        = '\u{f48a}';  // 
    const MUSTACHE: char        = '\u{e60f}';  // 
    const NEWS: char            = '\u{f1ea}';  // 
    const NODEJS: char          = '\u{e718}';  // 
    const NOTEBOOK: char        = '\u{e678}';  // 
    const NPM: char             = '\u{e71e}';  // 
    const OS_ANDROID: char      = '\u{e70e}';  // 
    const OS_APPLE: char        = '\u{f179}';  // 
    const OS_LINUX: char        = '\u{f17c}';  // 
    const OS_WINDOWS: char      = '\u{f17a}';  // 
    const OS_WINDOWS_CMD: char  = '\u{ebc4}';  // 
    const PDF: char             = '\u{f1c1}';  // 
    const PLAYLIST: char        = '\u{f0cb9}'; // 󰲹
    const POWERSHELL: char      = '\u{ebc7}';  // 
    const PRIVATE_KEY: char     = '\u{f0306}'; // 󰌆
    const PUBLIC_KEY: char      = '\u{f0dd6}'; // 󰷖
    const QT: char              = '\u{f375}';  // 
    const RAZOR: char           = '\u{f1fa}';  // 
    const REACT: char           = '\u{e7ba}';  // 
    const README: char          = '\u{f00ba}'; // 󰂺
    const SHEET: char           = '\u{f1c3}';  // 
    const SHELL: char           = '\u{f1183}'; // 󱆃
    const SHELL_CMD: char       = '\u{f489}';  // 
    const SHIELD_CHECK: char    = '\u{f0565}'; // 󰕥
    const SHIELD_KEY: char      = '\u{f0bc4}'; // 󰯄
    const SHIELD_LOCK: char     = '\u{f099d}'; // 󰦝
    const SIGNED_FILE: char     = '\u{f19c3}'; // 󱧃
    const SLIDE: char           = '\u{f1c4}';  // 
    const SQLITE: char          = '\u{e7c4}';  // 
    const SUBLIME: char         = '\u{e7aa}';  // 
    const SUBTITLE: char        = '\u{f0a16}'; // 󰨖
    const TCL: char             = '\u{f06d3}'; // 󰛓
    const TERRAFORM: char       = '\u{f1062}'; // 󱁢
    const TEXT: char            = '\u{f15c}';  // 
    const TODO: char            = '\u{f0ae}';  // 
    const TYPST: char           = '\u{f37f}';  // 
    const TMUX: char            = '\u{ebc8}';  // 
    const TOML: char            = '\u{e6b2}';  // 
    const TRANSLATION: char     = '\u{f05ca}'; // 󰗊
    const UNITY: char           = '\u{e721}';  // 
    const VECTOR: char          = '\u{f0559}'; // 󰕙
    const VIDEO: char           = '\u{f03d}';  // 
    const VIM: char             = '\u{e7c5}';  // 
    const WRENCH: char          = '\u{f0ad}';  // 
    const XML: char             = '\u{f05c0}'; // 󰗀
    const XORG:char             = '\u{f369}';  // 
    const YAML: char            = '\u{e8eb}';  // 
    const YARN: char            = '\u{e6a7}';  // 
}

/// Mapping from full filenames to directory icon. This mapping should contain
/// all the directories that have a custom icon.
const DIRECTORY_ICONS: Map<&'static str, char> = phf_map! {
    ".atom"               => '\u{e764}',              // 
    ".config"             => Icons::FOLDER_CONFIG,    // 
    ".exercism"           => Icons::FOLDER_EXERCISM,  // 
    ".git"                => Icons::FOLDER_GIT,       // 
    ".github"             => Icons::FOLDER_GITHUB,    // 
    ".idea"               => Icons::INTELLIJ,         // 
    ".npm"                => Icons::FOLDER_NPM,       // 
    ".opam"               => Icons::FOLDER_OCAML,     // 
    ".rvm"                => Icons::LANG_RUBY,        // 
    ".ssh"                => Icons::FOLDER_KEY,       // 󰢬
    ".Trash"              => Icons::FOLDER_TRASH,     // 
    ".zsh_sessions"       => Icons::SHELL,            // 󱆃
    "build"               => Icons::FOLDER_BUILD,     // 󱧼
    "config"              => Icons::FOLDER_CONFIG,    // 
    "Contacts"            => Icons::FOLDER_CONTACTS,  // 󰉌
    "cron.d"              => Icons::FOLDER_CONFIG,    // 
    "cron.daily"          => Icons::FOLDER_CONFIG,    // 
    "cron.hourly"         => Icons::FOLDER_CONFIG,    // 
    "cron.minutely"       => Icons::FOLDER_CONFIG,    // 
    "cron.monthly"        => Icons::FOLDER_CONFIG,    // 
    "cron.weekly"         => Icons::FOLDER_CONFIG,    // 
    "Desktop"             => Icons::FOLDER_DESKTOP,   // 
    "Dev"                 => '\u{f121}',              // 
    "Documents"           => Icons::FOLDER_DOCUMENTS, // 󰲂
    "Downloads"           => Icons::FOLDER_DOWNLOADS, // 󰉍
    "etc"                 => Icons::FOLDER_CONFIG,    // 
    "Favorites"           => Icons::FOLDER_FAVORITES, // 󰚝
    "hidden"              => Icons::FOLDER_HIDDEN,    // 󱞞
    "home"                => Icons::FOLDER_HOME,      // 󱂵
    "include"             => Icons::FOLDER_CONFIG,    // 
    "Mail"                => Icons::FOLDER_MAIL,      // 󰇰
    "Movies"              => Icons::FOLDER_MOVIES,    // 󰿎
    "Music"               => Icons::FOLDER_MUSIC,     // 󱍙
    "node_modules"        => Icons::FOLDER_NPM,       // 
    "npm_cache"           => Icons::FOLDER_NPM,       // 
    "pacman.d"            => Icons::FOLDER_CONFIG,    // 
    "pam.d"               => Icons::FOLDER_KEY,       // 󰢬
    "Pictures"            => Icons::FOLDER_PICTURES,  // 󰉏
    "src"                 => Icons::FOLDER_SRC,       // 󰣞
    "ssh"                 => Icons::FOLDER_KEY,       // 󰢬
    "sudoers.d"           => Icons::FOLDER_KEY,       // 󰢬
    "Videos"              => Icons::FOLDER_VIDEOS,    // 
    "xbps.d"              => Icons::FOLDER_CONFIG,    // 
    "xorg.conf.d"         => Icons::FOLDER_CONFIG,    // 
    "cabal"               => Icons::LANG_HASKELL,     // 
};

/// Mapping from full filenames to file icon. This mapping should also contain
/// all the "dot" files that have a custom icon.
const FILENAME_ICONS: Map<&'static str, char> = phf_map! {
    ".aliases"            => Icons::SHELL,          // 󱆃
    ".bashrc"             => Icons::SHELL,          // 󱆃
    ".bash_aliases"       => Icons::SHELL,          // 󱆃
    ".bash_history"       => Icons::SHELL,          // 󱆃
    ".bash_logout"        => Icons::SHELL,          // 󱆃
    ".bash_profile"       => Icons::SHELL,          // 󱆃
    ".CFUserTextEncoding" => Icons::OS_APPLE,       // 
    ".clang-format"       => Icons::CONFIG,         // 󱁻
    ".clang-tidy"         => Icons::CONFIG,         // 󱁻
    ".codespellrc"        => '\u{f04c6}',           // 󰓆
    ".condarc"            => '\u{e715}',            // 
    ".cshrc"              => Icons::SHELL,          // 󱆃
    ".DS_Store"           => Icons::OS_APPLE,       // 
    ".editorconfig"       => '\u{e652}',            // 
    ".emacs"              => Icons::EMACS,          // 
    ".envrc"              => '\u{f462}',            // 
    ".eslintignore"       => Icons::ESLINT,         // 
    ".eslintrc.cjs"       => Icons::ESLINT,         // 
    ".eslintrc.js"        => Icons::ESLINT,         // 
    ".eslintrc.json"      => Icons::ESLINT,         // 
    ".eslintrc.yaml"      => Icons::ESLINT,         // 
    ".eslintrc.yml"       => Icons::ESLINT,         // 
    ".gcloudignore"       => '\u{f11f6}',           // 󱇶
    ".fennelrc"           => Icons::LANG_FENNEL,    // 
    ".gitattributes"      => Icons::GIT,            // 󰊢
    ".git-blame-ignore-revs" => Icons::GIT,         // 󰊢
    ".gitconfig"          => Icons::GIT,            // 󰊢
    ".gitignore"          => Icons::GIT,            // 󰊢
    ".gitignore_global"   => Icons::GIT,            // 󰊢
    ".gitlab-ci.yml"      => '\u{f296}',            // 
    ".gitmodules"         => Icons::GIT,            // 󰊢
    ".gtkrc-2.0"          => Icons::GTK,            // 
    ".gvimrc"             => Icons::VIM,            // 
    ".htaccess"           => Icons::CONFIG,         // 󱁻
    ".htpasswd"           => Icons::CONFIG,         // 󱁻
    ".ideavimrc"          => Icons::VIM,            // 
    ".inputrc"            => Icons::CONFIG,         // 󱁻
    ".kshrc"              => Icons::SHELL,          // 󱆃
    ".login"              => Icons::SHELL,          // 󱆃
    ".logout"             => Icons::SHELL,          // 󱆃
    ".luacheckrc"         => Icons::CONFIG,         // 󱁻
    ".luaurc"             => Icons::CONFIG,         // 󱁻
    ".nanorc"             => '\u{e838}',            // 
    ".nuxtrc"             => '\u{f1106}',           // 󱄆
    ".ocamlinit"          => Icons::LANG_OCAML,     // 
    ".mailmap"            => Icons::GIT,            // 󰊢
    ".node_repl_history"  => Icons::NODEJS,         // 
    ".npmignore"          => Icons::NPM,            // 
    ".npmrc"              => Icons::NPM,            // 
    ".pre-commit-config.yaml" => '\u{f06e2}',       // 󰛢
    ".prettierignore"     => '\u{e6b4}',            // 
    ".prettierrc"         => '\u{e6b4}',            // 
    ".prettierrc.json"    => '\u{e6b4}',            // 
    ".prettierrc.json5"   => '\u{e6b4}',            // 
    ".prettierrc.toml"    => '\u{e6b4}',            // 
    ".prettierrc.yaml"    => '\u{e6b4}',            // 
    ".prettierrc.yml"     => '\u{e6b4}',            // 
    ".parentlock"         => Icons::LOCK,           // 
    ".profile"            => Icons::SHELL,          // 󱆃
    ".pylintrc"           => Icons::CONFIG,         // 󱁻
    ".python_history"     => Icons::LANG_PYTHON,    // 
    ".rustfmt.toml"       => Icons::LANG_RUST,      // 
    ".rvmrc"              => Icons::LANG_RUBY,      // 
    ".SRCINFO"            => '\u{f303}',            // 
    ".stowrc"             => '\u{eef1}',            // 
    ".tcshrc"             => Icons::SHELL,          // 󱆃
    ".viminfo"            => Icons::VIM,            // 
    ".vimrc"              => Icons::VIM,            // 
    ".Xauthority"         => Icons::XORG,           // 
    ".xinitrc"            => Icons::XORG,           // 
    ".Xresources"         => Icons::XORG,           // 
    ".xsession"           => Icons::XORG,           // 
    ".yarnrc"             => Icons::YARN,           // 
    ".zlogin"             => Icons::SHELL,          // 󱆃
    ".zlogout"            => Icons::SHELL,          // 󱆃
    ".zprofile"           => Icons::SHELL,          // 󱆃
    ".zshenv"             => Icons::SHELL,          // 󱆃
    ".zshrc"              => Icons::SHELL,          // 󱆃
    ".zsh_history"        => Icons::SHELL,          // 󱆃
    "._DS_Store"          => Icons::OS_APPLE,       // 
    "_gvimrc"             => Icons::VIM,            // 
    "_vimrc"              => Icons::VIM,            // 
    "a.out"               => Icons::SHELL_CMD,      // 
    "authorized_keys"     => '\u{f08c0}',           // 󰣀
    "AUTHORS"             => '\u{edca}',            // 
    "AUTHORS.txt"         => '\u{edca}',            // 
    "bashrc"              => Icons::SHELL,          // 󱆃
    "bicepconfig.json"    => Icons::BICEP,          // 
    "Brewfile"            => '\u{f1116}',           // 󱄖
    "Brewfile.lock.json"  => '\u{f1116}',           // 󱄖
    "bspwmrc"             => '\u{f355}',            // 
    "build.gradle.kts"    => Icons::GRADLE,         // 
    "build.zig.zon"       => '\u{e6a9}',            // 
    "bun.lockb"           => '\u{e76f}',            // 
    "cantorrc"            => '\u{f373}',            // 
    "Cargo.lock"          => Icons::LANG_RUST,      // 
    "Cargo.toml"          => Icons::LANG_RUST,      // 
    "CMakeLists.txt"      => '\u{e794}',            // 
    "CHANGELOG"           => Icons::NEWS,           // 
    "CHANGELOG.md"        => Icons::NEWS,           // 
    "CHANGES"             => Icons::NEWS,           // 
    "CHANGES.md"          => Icons::NEWS,           // 
    "CODE_OF_CONDUCT"     => '\u{f4ae}',            // 
    "CODE_OF_CONDUCT.md"  => '\u{f4ae}',            // 
    "composer.json"       => Icons::LANG_PHP,       // 
    "composer.lock"       => Icons::LANG_PHP,       // 
    "config"              => Icons::CONFIG,         // 󱁻
    "config.ru"           => Icons::LANG_RUBY,      // 
    "config.status"       => Icons::CONFIG,         // 󱁻
    "configure"           => Icons::WRENCH,         // 
    "configure.ac"        => Icons::CONFIG,         // 󱁻
    "configure.in"        => Icons::CONFIG,         // 󱁻
    "constraints.txt"     => Icons::LANG_PYTHON,    // 
    "COPYING"             => Icons::LICENSE,        // 
    "COPYRIGHT"           => Icons::LICENSE,        // 
    "crontab"             => Icons::CONFIG,         // 󱁻
    "crypttab"            => Icons::CONFIG,         // 󱁻
    "csh.cshrc"           => Icons::SHELL,          // 󱆃
    "csh.login"           => Icons::SHELL,          // 󱆃
    "csh.logout"          => Icons::SHELL,          // 󱆃
    "docker-compose.yml"  => Icons::DOCKER,         // 
    "Dockerfile"          => Icons::DOCKER,         // 
    "compose.yaml"        => Icons::DOCKER,         // 
    "compose.yml"         => Icons::DOCKER,         // 
    "docker-compose.yaml" => Icons::DOCKER,         // 
    "dropbox"             => '\u{e707}',            // 
    "dune"                => Icons::LANG_OCAML,     // 
    "dune-project"        => Icons::WRENCH,         // 
    "Earthfile"           => '\u{f0ac}',            // 
    "COMMIT_EDITMSG"      => Icons::GIT,            // 
    "environment"         => Icons::CONFIG,         // 󱁻
    "favicon.ico"         => '\u{e623}',            // 
    "flake.lock"          => '\u{f313}',            // 
    "fennelrc"            => Icons::LANG_FENNEL,    // 
    "fonts.conf"          => Icons::FONT,           // 
    "fp-info-cache"       => Icons::KICAD,          // 
    "fp-lib-table"        => Icons::KICAD,          // 
    "FreeCAD.conf"        => Icons::FREECAD,        // 
    "Gemfile"             => Icons::LANG_RUBY,      // 
    "Gemfile.lock"        => Icons::LANG_RUBY,      // 
    "GNUmakefile"         => Icons::MAKE,           // 
    "go.mod"              => Icons::LANG_GO,        // 
    "go.sum"              => Icons::LANG_GO,        // 
    "go.work"             => Icons::LANG_GO,        // 
    "gradle"              => Icons::GRADLE,         // 
    "gradle.properties"   => Icons::GRADLE,         // 
    "gradlew"             => Icons::GRADLE,         // 
    "gradlew.bat"         => Icons::GRADLE,         // 
    "group"               => Icons::LOCK,           // 
    "gruntfile.coffee"    => Icons::GRUNT,          // 
    "gruntfile.js"        => Icons::GRUNT,          // 
    "gruntfile.ls"        => Icons::GRUNT,          // 
    "gshadow"             => Icons::LOCK,           // 
    "gtkrc"               => Icons::GTK,            // 
    "gulpfile.coffee"     => Icons::GULP,           // 
    "gulpfile.js"         => Icons::GULP,           // 
    "gulpfile.ls"         => Icons::GULP,           // 
    "heroku.yml"          => '\u{e77b}',            // 
    "hostname"            => Icons::CONFIG,         // 󱁻
    "hypridle.conf"       => '\u{f359}',            // 
    "hyprland.conf"       => '\u{f359}',            // 
    "hyprlock.conf"       => '\u{f359}',            // 
    "hyprpaper.conf"      => '\u{f359}',            // 
    "i3blocks.conf"       => '\u{f35a}',            // 
    "i3status.conf"       => '\u{f35a}',            // 
    "id_dsa"              => Icons::PRIVATE_KEY,    // 󰌆
    "id_ecdsa"            => Icons::PRIVATE_KEY,    // 󰌆
    "id_ecdsa_sk"         => Icons::PRIVATE_KEY,    // 󰌆
    "id_ed25519"          => Icons::PRIVATE_KEY,    // 󰌆
    "id_ed25519_sk"       => Icons::PRIVATE_KEY,    // 󰌆
    "id_rsa"              => Icons::PRIVATE_KEY,    // 󰌆
    "Icon\r"              => Icons::OS_APPLE,       // 
    "index.theme"         => '\u{ee72}',            // 
    "inputrc"             => Icons::CONFIG,         // 󱁻
    "Jenkinsfile"         => '\u{e66e}',            // 
    "jsconfig.json"       => Icons::LANG_JAVASCRIPT,// 
    "Justfile"            => Icons::WRENCH,         // 
    "justfile"            => Icons::WRENCH,         // 
    "kalgebrarc"          => '\u{f373}',            // 
    "kdeglobals"          => '\u{f373}',            // 
    "kdenlive-layoutsrc"  => Icons::KDENLIVE,       // 
    "kdenliverc"          => Icons::KDENLIVE,       // 
    "known_hosts"         => '\u{f08c0}',           // 󰣀
    "kritadisplayrc"      => Icons::KRITA,          // 
    "kritarc"             => Icons::KRITA,          // 
    "LICENCE"             => Icons::LICENSE,        // 
    "LICENCE.md"          => Icons::LICENSE,        // 
    "LICENCE.txt"         => Icons::LICENSE,        // 
    "LICENSE"             => Icons::LICENSE,        // 
    "LICENSE-APACHE"      => Icons::LICENSE,        // 
    "LICENSE-MIT"         => Icons::LICENSE,        // 
    "LICENSE.md"          => Icons::LICENSE,        // 
    "LICENSE.txt"         => Icons::LICENSE,        // 
    "localized"           => Icons::OS_APPLE,       // 
    "localtime"           => Icons::CLOCK,          // 
    "lock"                => Icons::LOCK,           // 
    "LOCK"                => Icons::LOCK,           // 
    "log"                 => Icons::LOG,            // 
    "LOG"                 => Icons::LOG,            // 
    "lxde-rc.xml"         => '\u{f363}',            // 
    "lxqt.conf"           => '\u{f364}',            // 
    "Makefile"            => Icons::MAKE,           // 
    "makefile"            => Icons::MAKE,           // 
    "Makefile.ac"         => Icons::MAKE,           // 
    "Makefile.am"         => Icons::MAKE,           // 
    "Makefile.in"         => Icons::MAKE,           // 
    "MANIFEST"            => Icons::LANG_PYTHON,    // 
    "MANIFEST.in"         => Icons::LANG_PYTHON,    // 
    "mix.lock"            => Icons::LANG_ELIXIR,    // 
    "mpv.conf"            => '\u{f36e}',            // 
    "NEWS"                => Icons::NEWS,           // 
    "NEWS.md"             => Icons::NEWS,           // 
    "npm-shrinkwrap.json" => Icons::NPM,            // 
    "npmrc"               => Icons::NPM,            // 
    "package-lock.json"   => Icons::NPM,            // 
    "package.json"        => Icons::NPM,            // 
    "passwd"              => Icons::LOCK,           // 
    "php.ini"             => Icons::LANG_PHP,       // 
    "PKGBUILD"            => '\u{f303}',            // 
    "platformio.ini"      => '\u{e682}',            // 
    "pom.xml"             => '\u{e674}',            // 
    "Procfile"            => '\u{e77b}',            // 
    "profile"             => Icons::SHELL,          // 󱆃
    "PrusaSlicer.ini"     => '\u{f351}',            // 
    "PrusaSlicerGcodeViewer.ini" => '\u{f351}',     // 
    "pyvenv.cfg"          => Icons::LANG_PYTHON,    // 
    "pyproject.toml"      => Icons::LANG_PYTHON,    // 
    "qt5ct.conf"          => Icons::QT,             // 
    "qt6ct.conf"          => Icons::QT,             // 
    "QtProject.conf"      => Icons::QT,             // 
    "Rakefile"            => Icons::LANG_RUBY,      // 
    "README"              => Icons::README,         // 󰂺
    "README.md"           => Icons::README,         // 󰂺
    "release.toml"        => Icons::LANG_RUST,      // 
    "renovate.json"       => '\u{f027c}',           // 󰉼
    "requirements.txt"    => Icons::LANG_PYTHON,    // 
    "robots.txt"          => '\u{f06a9}',           // 󰚩
    "rubydoc"             => Icons::LANG_RUBYRAILS, // 
    "rvmrc"               => Icons::LANG_RUBY,      // 
    "SECURITY"            => '\u{f0483}',           // 󰒃
    "SECURITY.md"         => '\u{f0483}',           // 󰒃
    "settings.gradle.kts" => Icons::GRADLE,         // 
    "shadow"              => Icons::LOCK,           // 
    "shells"              => Icons::CONFIG,         // 󱁻
    "sudoers"             => Icons::LOCK,           // 
    "sxhkdrc"             => Icons::CONFIG,         // 
    "sym-lib-table"       => Icons::KICAD,          // 
    "timezone"            => Icons::CLOCK,          // 
    "tmux.conf"           => Icons::TMUX,           // 
    "tmux.conf.local"     => Icons::TMUX,           // 
    "TODO"                => Icons::TODO,           // 
    "TODO.md"             => Icons::TODO,           // 
    "tsconfig.json"       => Icons::LANG_TYPESCRIPT,// 
    "Vagrantfile"         => '\u{2371}',            // ⍱
    "vlcrc"               => '\u{f057c}',           // 󰕼
    "webpack.config.js"   => '\u{f072b}',           // 󰜫
    "xorg.conf"           => Icons::XORG,           // 
    "xsettingsd.conf"     => Icons::XORG,           // 
    "weston.ini"          => '\u{f367}',            // 
    "xmobarrc"            => Icons::XORG,           // 
    "xmobarrc.hs"         => Icons::XORG,           // 
    "xmonad.hs"           => Icons::XORG,           // 
    "yarn.lock"           => Icons::YARN,           // 
    "zlogin"              => Icons::SHELL,          // 󱆃
    "zlogout"             => Icons::SHELL,          // 󱆃
    "zprofile"            => Icons::SHELL,          // 󱆃
    "zshenv"              => Icons::SHELL,          // 󱆃
    "zshrc"               => Icons::SHELL,          // 󱆃
};

/// Mapping from lowercase file extension to icons.  If an image, video, or audio extension is add
/// also update the extension filetype map.
const EXTENSION_ICONS: Map<&'static str, char> = phf_map! {
    "123dx"          => Icons::CAD,              // 󰻫
    "3dm"            => Icons::CAD,              // 󰻫
    "3g2"            => Icons::VIDEO,            // 
    "3gp"            => Icons::VIDEO,            // 
    "3gp2"           => Icons::VIDEO,            // 
    "3gpp"           => Icons::VIDEO,            // 
    "3gpp2"          => Icons::VIDEO,            // 
    "3mf"            => Icons::FILE_3D,          // 󰆧
    "7z"             => Icons::COMPRESSED,       // 
    "a"              => Icons::OS_LINUX,         // 
    "aac"            => Icons::AUDIO,            // 
    "acf"            => '\u{f1b6}',              // 
    "ada"            => Icons::LANG_ADA,         // 
    "adb"            => Icons::LANG_ADA,         // 
    "ads"            => Icons::LANG_ADA,         // 
    "age"            => Icons::SHIELD_LOCK,      // 󰦝
    "ai"             => '\u{e7b4}',              // 
    "aif"            => Icons::AUDIO,            // 
    "aifc"           => Icons::AUDIO,            // 
    "aiff"           => Icons::AUDIO,            // 
    "alac"           => Icons::AUDIO,            // 
    "android"        => Icons::OS_ANDROID,       // 
    "ape"            => Icons::AUDIO,            // 
    "apk"            => Icons::OS_ANDROID,       // 
    "app"            => Icons::BINARY,           // 
    "applescript"    => Icons::OS_APPLE,         // 
    "apple"          => Icons::OS_APPLE,         // 
    "ar"             => Icons::COMPRESSED,       // 
    "arj"            => Icons::COMPRESSED,       // 
    "arrow"          => Icons::DATABASE,         // 
    "arw"            => Icons::IMAGE,            // 
    "asc"            => Icons::SHIELD_LOCK,      // 󰦝
    "asdf"           => Icons::DATABASE,         // 
    "asm"            => Icons::LANG_ASSEMBLY,    // 
    "asp"            => '\u{f121}',              // 
    "astro"          => '\u{e6b3}',              // 
    "ass"            => Icons::SUBTITLE,         // 󰨖
    "aud"            => Icons::AUDIO,            // 
    "avi"            => Icons::VIDEO,            // 
    "avif"           => Icons::IMAGE,            // 
    "avro"           => Icons::JSON,             // 
    "awk"            => Icons::SHELL_CMD,        // 
    "bash"           => Icons::SHELL_CMD,        // 
    "bat"            => Icons::OS_WINDOWS_CMD,   // 
    "bats"           => Icons::SHELL_CMD,        // 
    "bdf"            => Icons::FONT,             // 
    "bicep"          => Icons::BICEP,            // 
    "bicepparam"     => Icons::BICEP,            // 
    "bib"            => Icons::LANG_TEX,         // 
    "bin"            => Icons::BINARY,           // 
    "blend"          => '\u{f00ab}',             // 󰂫
    "bmp"            => Icons::IMAGE,            // 
    "br"             => Icons::COMPRESSED,       // 
    "brd"            => Icons::EDA_PCB,          // 
    "brep"           => Icons::CAD,              // 󰻫
    "bst"            => Icons::LANG_TEX,         // 
    "bundle"         => Icons::OS_APPLE,         // 
    "bz"             => Icons::COMPRESSED,       // 
    "bz2"            => Icons::COMPRESSED,       // 
    "bz3"            => Icons::COMPRESSED,       // 
    "c"              => Icons::LANG_C,           // 
    "c++"            => Icons::LANG_CPP,         // 
    "cab"            => Icons::OS_WINDOWS,       // 
    "cache"          => Icons::CACHE,            // 
    "cast"           => Icons::VIDEO,            // 
    "catpart"        => Icons::CAD,              // 󰻫
    "catproduct"     => Icons::CAD,              // 󰻫
    "cbr"            => Icons::IMAGE,            // 
    "cbz"            => Icons::IMAGE,            // 
    "cb7"            => Icons::IMAGE,            // 
    "cc"             => Icons::LANG_CPP,         // 
    "cdf"            => Icons::DATABASE,         // 
    "cert"           => Icons::GIST_SECRET,      // 
    "cfg"            => Icons::CONFIG,           // 󱁻
    "cjs"            => Icons::LANG_JAVASCRIPT,  // 
    "class"          => Icons::LANG_JAVA,        // 
    "clj"            => '\u{e768}',              // 
    "cljc"           => '\u{e768}',              // 
    "cljs"           => '\u{e76a}',              // 
    "cls"            => Icons::LANG_TEX,         // 
    "cmake"          => '\u{e794}',              // 
    "cmd"            => Icons::OS_WINDOWS,       // 
    "coffee"         => '\u{f0f4}',              // 
    "com"            => '\u{e629}',              // 
    "conda"          => '\u{e715}',              // 
    "conf"           => Icons::CONFIG,           // 󱁻
    "config"         => Icons::CONFIG,           // 󱁻
    "cow"            => '\u{f019a}',             // 󰆚
    "cp"             => Icons::LANG_CPP,         // 
    "cpio"           => Icons::COMPRESSED,       // 
    "cpp"            => Icons::LANG_CPP,         // 
    "cr"             => '\u{e62f}',              // 
    "cr2"            => Icons::IMAGE,            // 
    "crdownload"     => Icons::DOWNLOAD,         // 󰇚
    "crt"            => Icons::GIST_SECRET,      // 
    "cs"             => Icons::LANG_CSHARP,      // 󰌛
    "csh"            => Icons::SHELL_CMD,        // 
    "cshtml"         => Icons::RAZOR,            // 
    "csproj"         => Icons::LANG_CSHARP,      // 󰌛
    "css"            => Icons::LANG_CSS,        // 
    "csv"            => '\u{eefc}',              // 
    "csx"            => Icons::LANG_CSHARP,      // 󰌛
    "cts"            => Icons::LANG_TYPESCRIPT,  // 
    "cu"             => '\u{e64b}',              // 
    "cue"            => Icons::PLAYLIST,         // 󰲹
    "cxx"            => Icons::LANG_CPP,         // 
    "d"              => Icons::LANG_D,           // 
    "dart"           => '\u{e798}',              // 
    "dat"            => Icons::DATABASE,         // 
    "db"             => Icons::DATABASE,         // 
    "db3"            => Icons::SQLITE,           // 
    "dbf"            => Icons::DATABASE,         // 
    "dconf"          => Icons::DATABASE,         // 
    "deb"            => '\u{e77d}',              // 
    "des"            => Icons::IMAGE,            // 
    "desktop"        => '\u{ebd1}',              // 
    "di"             => Icons::LANG_D,           // 
    "diff"           => Icons::DIFF,             // 
    "djv"            => Icons::DOCUMENT,         // 
    "djvu"           => Icons::DOCUMENT,         // 
    "dll"            => Icons::LIBRARY,          // 
    "dmg"            => Icons::DISK_IMAGE,       // 
    "doc"            => Icons::DOCUMENT,         // 
    "docm"           => Icons::DOCUMENT,         // 
    "docx"           => Icons::DOCUMENT,         // 
    "dot"            => Icons::GRAPH,            // 󱁉
    "download"       => Icons::DOWNLOAD,         // 󰇚
    "dockerfile"     => Icons::DOCKER,           // 
    "dockerignore"   => Icons::DOCKER,           // 
    "drawio"         => '\u{ebba}',              // 
    "dump"           => Icons::DATABASE,         // 
    "dvi"            => Icons::IMAGE,            // 
    "dwg"            => Icons::CAD,              // 󰻫
    "dxf"            => Icons::CAD,              // 󰻫
    "dylib"          => Icons::OS_APPLE,         // 
    "ebook"          => Icons::BOOK,             // 
    "ebuild"         => '\u{f30d}',              // 
    "eclass"         => '\u{f30d}',              // 
    "edn"            => '\u{e76a}',              // 
    "editorconfig"   => '\u{e652}',              // 
    "eex"            => Icons::LANG_ELIXIR,      // 
    "ejs"            => '\u{e618}',              // 
    "el"             => Icons::EMACS,            // 
    "elc"            => Icons::EMACS,            // 
    "elf"            => Icons::BINARY,           // 
    "elm"            => '\u{e62c}',              // 
    "eml"            => '\u{f003}',              // 
    "env"            => '\u{f462}',              // 
    "eot"            => Icons::FONT,             // 
    "eps"            => Icons::VECTOR,           // 󰕙
    "epub"           => Icons::BOOK,             // 
    "erb"            => Icons::LANG_RUBYRAILS,   // 
    "erl"            => '\u{e7b1}',              // 
    "ex"             => Icons::LANG_ELIXIR,      // 
    "exe"            => Icons::OS_WINDOWS_CMD,   // 
    "exs"            => Icons::LANG_ELIXIR,      // 
    "f"              => Icons::LANG_FORTRAN,     // 󱈚
    "f#"             => Icons::LANG_FSHARP,      // 
    "f3d"            => Icons::CAD,              // 󰻫
    "f3z"            => Icons::CAD,              // 󰻫
    "f90"            => Icons::LANG_FORTRAN,     // 󱈚
    "fbx"            => Icons::FILE_3D,          // 󰆧
    "fdmdownload"    => Icons::DOWNLOAD,         // 󰇚
    "fcbak"          => Icons::FREECAD,          // 
    "fcmacro"        => Icons::FREECAD,          // 
    "fcmat"          => Icons::FREECAD,          // 
    "fcparam"        => Icons::FREECAD,          // 
    "fcscript"       => Icons::FREECAD,          // 
    "fcstd"          => Icons::FREECAD,          // 
    "fcstd1"         => Icons::FREECAD,          // 
    "fctb"           => Icons::FREECAD,          // 
    "fctl"           => Icons::FREECAD,          // 
    "fish"           => Icons::SHELL_CMD,        // 
    "fit"            => Icons::DATABASE,         // 
    "fits"           => Icons::DATABASE,         // 
    "flac"           => Icons::AUDIO,            // 
    "flc"            => Icons::FONT,             // 
    "flf"            => Icons::FONT,             // 
    "flv"            => Icons::VIDEO,            // 
    "fnl"            => Icons::LANG_FENNEL,      // 
    "fnt"            => Icons::FONT,             // 
    "fodg"           => '\u{f379}',              // 
    "fodp"           => '\u{f37a}',              // 
    "fods"           => '\u{f378}',              // 
    "fodt"           => '\u{f37c}',              // 
    "fon"            => Icons::FONT,             // 
    "font"           => Icons::FONT,             // 
    "for"            => Icons::LANG_FORTRAN,     // 󱈚
    "fs"             => Icons::LANG_FSHARP,      // 
    "fsi"            => Icons::LANG_FSHARP,      // 
    "fsproj"         => Icons::LANG_FSHARP,      // 
    "fsscript"       => Icons::LANG_FSHARP,      // 
    "fsx"            => Icons::LANG_FSHARP,      // 
    "fts"            => Icons::DATABASE,         // 
    "gba"            => '\u{f1393}',             // 󱎓
    "gbl"            => Icons::EDA_PCB,          // 
    "gbo"            => Icons::EDA_PCB,          // 
    "gbp"            => Icons::EDA_PCB,          // 
    "gbr"            => Icons::EDA_PCB,          // 
    "gbs"            => Icons::EDA_PCB,          // 
    "gcode"          => '\u{f0af4}',             // 󰫴
    "gd"             => Icons::GODOT,            // 
    "geojson"        => Icons::JSON,             // 
    "gdoc"           => Icons::DOCUMENT,         // 
    "gem"            => Icons::LANG_RUBY,        // 
    "gemfile"        => Icons::LANG_RUBY,        // 
    "gemspec"        => Icons::LANG_RUBY,        // 
    "gform"          => '\u{f298}',              // 
    "gif"            => Icons::IMAGE,            // 
    "git"            => Icons::GIT,              // 󰊢
    "gleam"          => Icons::LANG_GLEAM,       // 󰦥
    "gm1"            => Icons::EDA_PCB,          // 
    "gml"            => Icons::EDA_PCB,          // 
    "go"             => Icons::LANG_GO,          // 
    "godot"          => Icons::GODOT,            // 
    "gpg"            => Icons::SHIELD_LOCK,      // 󰦝
    "gpr"            => Icons::LANG_ADA,         // 
    "gql"            => Icons::GRAPHQL,          // 
    "gradle"         => Icons::GRADLE,           // 
    "graphql"        => Icons::GRAPHQL,          // 
    "gresource"      => Icons::GTK,              // 
    "groovy"         => Icons::LANG_GROOVY,      // 
    "gsheet"         => Icons::SHEET,            // 
    "gslides"        => Icons::SLIDE,            // 
    "gtl"            => Icons::EDA_PCB,          // 
    "gto"            => Icons::EDA_PCB,          // 
    "gtp"            => Icons::EDA_PCB,          // 
    "gts"            => Icons::EDA_PCB,          // 
    "guardfile"      => Icons::LANG_RUBY,        // 
    "gv"             => Icons::GRAPH,            // 󱁉
    "gvy"            => Icons::LANG_GROOVY,      // 
    "gz"             => Icons::COMPRESSED,       // 
    "h"              => Icons::LANG_C,           // 
    "h++"            => Icons::LANG_CPP,         // 
    "h264"           => Icons::VIDEO,            // 
    "h5"             => Icons::DATABASE,         // 
    "haml"           => '\u{e664}',              // 
    "hbs"            => Icons::MUSTACHE,         // 
    "hc"             => Icons::LANG_HOLYC,       // 󰂢
    "hdf"            => Icons::DATABASE,         // 
    "hdf5"           => Icons::DATABASE,         // 
    "heic"           => Icons::IMAGE,            // 
    "heics"          => Icons::VIDEO,            // 
    "heif"           => Icons::IMAGE,            // 
    "hex"            => '\u{f12a7}',             // 󱊧
    "hh"             => Icons::LANG_CPP,         // 
    "hi"             => Icons::BINARY,           // 
    "hpp"            => Icons::LANG_CPP,         // 
    "hrl"            => '\u{e7b1}',              // 
    "hs"             => Icons::LANG_HASKELL,     // 
    "htm"            => Icons::LANG_HTML,       // 
    "html"           => Icons::LANG_HTML,       // 
    "hxx"            => Icons::LANG_CPP,         // 
    "iam"            => Icons::CAD,              // 󰻫
    "ical"           => Icons::CALENDAR,         // 
    "icalendar"      => Icons::CALENDAR,         // 
    "ico"            => Icons::IMAGE,            // 
    "ics"            => Icons::CALENDAR,         // 
    "ifb"            => Icons::CALENDAR,         // 
    "ifc"            => Icons::CAD,              // 󰻫
    "ige"            => Icons::CAD,              // 󰻫
    "iges"           => Icons::CAD,              // 󰻫
    "igs"            => Icons::CAD,              // 󰻫
    "image"          => Icons::DISK_IMAGE,       // 
    "img"            => Icons::DISK_IMAGE,       // 
    "iml"            => Icons::INTELLIJ,         // 
    "info"           => Icons::INFO,             // 
    "ini"            => Icons::CONFIG,           // 󱁻
    "inl"            => Icons::LANG_C,           // 
    "int"            => Icons::IMAGE,            // 
    "ipynb"          => Icons::NOTEBOOK,              // 
    "ino"            => Icons::LANG_ARDUINO,     // 
    "ipt"            => Icons::CAD,              // 󰻫
    "iso"            => Icons::DISK_IMAGE,       // 
    "j2c"            => Icons::IMAGE,            // 
    "j2k"            => Icons::IMAGE,            // 
    "jad"            => Icons::LANG_JAVA,        // 
    "janet"          => Icons::LANG_JANET,       // 󰫷
    "jar"            => Icons::LANG_JAVA,        // 
    "java"           => Icons::LANG_JAVA,        // 
    "jdn"            => Icons::LANG_JANET,       // 󰫷
    "jwmrc"          => '\u{f35b}',              // 
    "jfi"            => Icons::IMAGE,            // 
    "jfif"           => Icons::IMAGE,            // 
    "jif"            => Icons::IMAGE,            // 
    "jl"             => '\u{e624}',              // 
    "jmd"            => Icons::MARKDOWN,         // 
    "jp2"            => Icons::IMAGE,            // 
    "jpe"            => Icons::IMAGE,            // 
    "jpeg"           => Icons::IMAGE,            // 
    "jpf"            => Icons::IMAGE,            // 
    "jpg"            => Icons::IMAGE,            // 
    "jpx"            => Icons::IMAGE,            // 
    "js"             => Icons::LANG_JAVASCRIPT,  // 
    "json"           => Icons::JSON,             // 
    "json5"          => Icons::JSON,             // 
    "jsonc"          => Icons::JSON,             // 
    "jsx"            => Icons::REACT,            // 
    "jxl"            => Icons::IMAGE,            // 
    "kbx"            => Icons::SHIELD_KEY,       // 󰯄
    "kdb"            => Icons::KEYPASS,          // 
    "kdbx"           => Icons::KEYPASS,          // 
    "kdenlive"       => Icons::KDENLIVE,         // 
    "kdenlivetitle"  => Icons::KDENLIVE,         // 
    "key"            => Icons::KEY,              // 
    "kicad_dru"      => Icons::KICAD,            // 
    "kicad_mod"      => Icons::KICAD,            // 
    "kicad_pcb"      => Icons::KICAD,            // 
    "kicad_prl"      => Icons::KICAD,            // 
    "kicad_pro"      => Icons::KICAD,            // 
    "kicad_sch"      => Icons::KICAD,            // 
    "kicad_sym"      => Icons::KICAD,            // 
    "kicad_wks"      => Icons::KICAD,            // 
    "ko"             => Icons::OS_LINUX,         // 
    "kpp"            => Icons::KRITA,            // 
    "kra"            => Icons::KRITA,            // 
    "krz"            => Icons::KRITA,            // 
    "ksh"            => Icons::SHELL_CMD,        // 
    "kt"             => Icons::LANG_KOTLIN,      // 
    "kts"            => Icons::LANG_KOTLIN,      // 
    "latex"          => Icons::LANG_TEX,         // 
    "lbr"            => Icons::LIBRARY,          // 
    "lck"            => Icons::LOCK,             // 
    "ldb"            => Icons::DATABASE,         // 
    "leex"           => Icons::LANG_ELIXIR,      // 
    "less"           => '\u{e758}',              // 
    "lff"            => Icons::FONT,             // 
    "lhs"            => Icons::LANG_HASKELL,     // 
    "lib"            => Icons::LIBRARY,          // 
    "license"        => Icons::LICENSE,          // 
    "lisp"           => '\u{f0172}',             // 󰅲
    "localized"      => Icons::OS_APPLE,         // 
    "lock"           => Icons::LOCK,             // 
    "log"            => Icons::LOG,              // 
    "lpp"            => Icons::EDA_PCB,          // 
    "lrc"            => Icons::SUBTITLE,         // 󰨖
    "ltx"            => Icons::LANG_TEX,         // 
    "lua"            => Icons::LANG_LUA,         // 
    "luac"           => Icons::LANG_LUA,         // 
    "luau"           => Icons::LANG_LUA,         // 
    "lz"             => Icons::COMPRESSED,       // 
    "lz4"            => Icons::COMPRESSED,       // 
    "lzh"            => Icons::COMPRESSED,       // 
    "lzma"           => Icons::COMPRESSED,       // 
    "lzo"            => Icons::COMPRESSED,       // 
    "m"              => Icons::LANG_C,           // 
    "m2ts"           => Icons::VIDEO,            // 
    "m2v"            => Icons::VIDEO,            // 
    "m3u"            => Icons::PLAYLIST,         // 󰲹
    "m3u8"           => Icons::PLAYLIST,         // 󰲹
    "m4a"            => Icons::AUDIO,            // 
    "m4v"            => Icons::VIDEO,            // 
    "magnet"         => '\u{f076}',              // 
    "markdown"       => Icons::MARKDOWN,         // 
    "md"             => Icons::MARKDOWN,         // 
    "md5"            => Icons::SHIELD_CHECK,     // 󰕥
    "mdb"            => Icons::DATABASE,         // 
    "mdx"            => Icons::MARKDOWN,         // 
    "mid"            => '\u{f08f2}',             // 󰣲
    "mix"            => Icons::COMPRESSED,       // 
    "mjs"            => Icons::LANG_JAVASCRIPT,  // 
    "mk"             => Icons::MAKE,             // 
    "mka"            => Icons::AUDIO,            // 
    "mkd"            => Icons::MARKDOWN,         // 
    "mkv"            => Icons::VIDEO,            // 
    "ml"             => Icons::LANG_OCAML,       // 
    "mli"            => Icons::LANG_OCAML,       // 
    "mll"            => Icons::LANG_OCAML,       // 
    "mly"            => Icons::LANG_OCAML,       // 
    "mm"             => Icons::LANG_CPP,         // 
    "mo"             => Icons::TRANSLATION,      // 󰗊
    "mobi"           => Icons::BOOK,             // 
    "mov"            => Icons::VIDEO,            // 
    "mp2"            => Icons::AUDIO,            // 
    "mp3"            => Icons::AUDIO,            // 
    "mp4"            => Icons::VIDEO,            // 
    "mpeg"           => Icons::VIDEO,            // 
    "mpg"            => Icons::VIDEO,            // 
    "msf"            => '\u{f370}',              // 
    "msi"            => Icons::OS_WINDOWS,       // 
    "mts"            => Icons::LANG_TYPESCRIPT,  // 
    "mustache"       => Icons::MUSTACHE,         // 
    "nc"             => Icons::DATABASE,         // 
    "nef"            => Icons::IMAGE,            // 
    "nfo"            => Icons::INFO,             // 
    "nim"            => Icons::LANG_NIM,         // 
    "nimble"         => Icons::LANG_NIM,         // 
    "nims"           => Icons::LANG_NIM,         // 
    "ninja"          => '\u{f0774}',             // 󰝴
    "nix"            => '\u{f313}',              // 
    "node"           => Icons::NODEJS,           // 
    "npy"            => Icons::LANG_PYTHON,      // 
    "npz"            => Icons::LANG_PYTHON,      // 
    "norg"           => '\u{e847}',              // 
    "nsp"            => '\u{F07E1}',             // 󰟡
    "nu"             => Icons::SHELL_CMD,        // 
    "o"              => Icons::BINARY,           // 
    "obj"            => Icons::FILE_3D,          // 󰆧
    "odb"            => Icons::DATABASE,         // 
    "odf"            => '\u{f37b}',              // 
    "odg"            => '\u{f379}',              // 
    "odin"           => Icons::LANG_ODIN,        // 󰫼
    "odp"            => '\u{f37a}',              // 
    "ods"            => '\u{f378}',              // 
    "odt"            => '\u{f37c}',              // 
    "ogg"            => Icons::AUDIO,            // 
    "ogm"            => Icons::VIDEO,            // 
    "ogv"            => Icons::VIDEO,            // 
    "opam"           => '\u{f0627}',             // 󰘧
    "opml"           => Icons::XML,              // 󰗀
    "opus"           => Icons::AUDIO,            // 
    "orf"            => Icons::IMAGE,            // 
    "org"            => '\u{e633}',              // 
    "otf"            => Icons::FONT,             // 
    "out"            => '\u{eb2c}',              // 
    "p12"            => Icons::KEY,              // 
    "par"            => Icons::COMPRESSED,       // 
    "parquet"        => Icons::DATABASE,         // 
    "part"           => Icons::DOWNLOAD,         // 󰇚
    "patch"          => Icons::DIFF,             // 
    "pbm"            => Icons::IMAGE,            // 
    "pcbdoc"         => Icons::EDA_PCB,          // 
    "pcm"            => Icons::AUDIO,            // 
    "pdf"            => '\u{f1c1}',              // 
    "pem"            => Icons::KEY,              // 
    "pfx"            => Icons::KEY,              // 
    "pgm"            => Icons::IMAGE,            // 
    "phar"           => Icons::LANG_PHP,         // 
    "php"            => Icons::LANG_PHP,         // 
    "pickle"         => Icons::LANG_PYTHON,      // 
    "pkg"            => '\u{eb29}',              // 
    "pkl"            => Icons::LANG_PYTHON,      // 
    "pl"             => Icons::LANG_PERL,        // 
    "plist"          => Icons::OS_APPLE,         // 
    "pls"            => Icons::PLAYLIST,         // 󰲹
    "plx"            => Icons::LANG_PERL,        // 
    "ply"            => Icons::FILE_3D,          // 󰆧
    "pm"             => Icons::LANG_PERL,        // 
    "prj"            => Icons::DATABASE,         // 
    "png"            => Icons::IMAGE,            // 
    "pnm"            => Icons::IMAGE,            // 
    "po"             => Icons::TRANSLATION,      // 󰗊
    "pod"            => Icons::LANG_PERL,        // 
    "pot"            => Icons::TRANSLATION,      // 󰗊
    "pp"             => '\u{e631}',              // 
    "ppm"            => Icons::IMAGE,            // 
    "pps"            => Icons::SLIDE,            // 
    "ppsx"           => Icons::SLIDE,            // 
    "ppt"            => Icons::SLIDE,            // 
    "pptx"           => Icons::SLIDE,            // 
    "prjpcb"         => Icons::EDA_PCB,          // 
    "procfile"       => Icons::LANG_RUBY,        // 
    "properties"     => Icons::JSON,             // 
    "prql"           => Icons::DATABASE,         // 
    "ps"             => Icons::VECTOR,           // 󰕙
    "ps1"            => Icons::POWERSHELL,       // 
    "psb"            => '\u{e7b8}',              // 
    "psd"            => '\u{e7b8}',              // 
    "psd1"           => Icons::POWERSHELL,       // 
    "psf"            => Icons::FONT,             // 
    "psm"            => Icons::CAD,              // 󰻫
    "psm1"           => Icons::POWERSHELL,       // 
    "pub"            => Icons::PUBLIC_KEY,       // 󰷖
    "purs"           => '\u{e630}',              // 
    "pxd"            => Icons::LANG_PYTHON,      // 
    "pxm"            => Icons::IMAGE,            // 
    "py"             => Icons::LANG_PYTHON,      // 
    "pyc"            => Icons::LANG_PYTHON,      // 
    "pyd"            => Icons::LANG_PYTHON,      // 
    "pyi"            => Icons::LANG_PYTHON,      // 
    "pyo"            => Icons::LANG_PYTHON,      // 
    "pyw"            => Icons::LANG_PYTHON,      // 
    "pyx"            => Icons::LANG_PYTHON,      // 
    "qcow"           => Icons::DISK_IMAGE,       // 
    "qcow2"          => Icons::DISK_IMAGE,       // 
    "qm"             => Icons::TRANSLATION,      // 󰗊
    "qml"            => Icons::QT,               // 
    "qrc"            => Icons::QT,               // 
    "qss"            => Icons::QT,               // 
    "r"              => Icons::LANG_R,           // 
    "rake"           => Icons::LANG_RUBY,        // 
    "rakefile"       => Icons::LANG_RUBY,        // 
    "rar"            => Icons::COMPRESSED,       // 
    "raw"            => Icons::IMAGE,            // 
    "razor"          => Icons::RAZOR,            // 
    "rb"             => Icons::LANG_RUBY,        // 
    "rdata"          => Icons::LANG_R,           // 
    "rdb"            => '\u{e76d}',              // 
    "rdoc"           => Icons::MARKDOWN,         // 
    "rds"            => Icons::LANG_R,           // 
    "readme"         => Icons::README,           // 󰂺
    "rkt"            => Icons::LANG_SCHEME,      // 
    "rlib"           => Icons::LANG_RUST,        // 
    "rmd"            => Icons::MARKDOWN,         // 
    "rmeta"          => Icons::LANG_RUST,        // 
    "rpm"            => '\u{e7bb}',              // 
    "rs"             => Icons::LANG_RUST,        // 
    "rspec"          => Icons::LANG_RUBY,        // 
    "rspec_parallel" => Icons::LANG_RUBY,        // 
    "rspec_status"   => Icons::LANG_RUBY,        // 
    "rss"            => '\u{f09e}',              // 
    "rst"            => Icons::TEXT,             // 
    "rtf"            => Icons::TEXT,             // 
    "ru"             => Icons::LANG_RUBY,        // 
    "rubydoc"        => Icons::LANG_RUBYRAILS,   // 
    "s"              => Icons::LANG_ASSEMBLY,    // 
    "s3db"           => Icons::SQLITE,           // 
    "sal"            => '\u{f147b}',             // 󱑻
    "sass"           => Icons::LANG_SASS,        // 
    "sbt"            => Icons::SUBTITLE,         // 󰨖
    "scad"           => '\u{f34e}',              // 
    "scala"          => '\u{e737}',              // 
    "scm"            => Icons::LANG_SCHEME,      // 
    "sch"            => Icons::EDA_SCH,          // 󰭅
    "schdoc"         => Icons::EDA_SCH,          // 󰭅
    "scss"           => Icons::LANG_SASS,        // 
    "service"        => '\u{eba2}',              // 
    "sf2"            => '\u{f0f70}',             // 󰽰
    "sfz"            => '\u{f0f70}',             // 󰽰
    "sh"             => Icons::SHELL_CMD,        // 
    "sha1"           => Icons::SHIELD_CHECK,     // 󰕥
    "sha224"         => Icons::SHIELD_CHECK,     // 󰕥
    "sha256"         => Icons::SHIELD_CHECK,     // 󰕥
    "sha384"         => Icons::SHIELD_CHECK,     // 󰕥
    "sha512"         => Icons::SHIELD_CHECK,     // 󰕥
    "shell"          => Icons::SHELL_CMD,        // 
    "shp"            => Icons::IMAGE,            // 
    "shx"            => Icons::DATABASE,         // 
    "shtml"          => Icons::LANG_HTML,       // 
    "sig"            => Icons::SIGNED_FILE,      // 󱧃
    "signature"      => Icons::SIGNED_FILE,      // 󱧃
    "sld"            => Icons::LANG_SCHEME,      // 
    "skp"            => Icons::CAD,              // 󰻫
    "sl3"            => Icons::SQLITE,           // 
    "sldasm"         => Icons::CAD,              // 󰻫
    "sldprt"         => Icons::CAD,              // 󰻫
    "slim"           => Icons::LANG_RUBYRAILS,   // 
    "sln"            => '\u{e70c}',              // 
    "slnx"           => '\u{e70c}',              // 
    "slvs"           => Icons::CAD,              // 󰻫
    "sno"            => Icons::IMAGE,            // 
    "so"             => Icons::OS_LINUX,         // 
    "sql"            => Icons::DATABASE,         // 
    "sqlite"         => Icons::SQLITE,           // 
    "sqlite3"        => Icons::SQLITE,           // 
    "sr"             => '\u{f147b}',             // 󱑻
    "srt"            => Icons::SUBTITLE,         // 󰨖
    "ss"             => Icons::LANG_SCHEME,      // 
    "ssa"            => Icons::SUBTITLE,         // 󰨖
    "stl"            => Icons::FILE_3D,          // 󰆧
    "ste"            => Icons::CAD,              // 󰻫
    "step"           => Icons::CAD,              // 󰻫
    "stp"            => Icons::CAD,              // 󰻫
    "sty"            => Icons::LANG_TEX,         // 
    "styl"           => Icons::LANG_STYLUS,      // 
    "stylus"         => Icons::LANG_STYLUS,      // 
    "sub"            => Icons::SUBTITLE,         // 󰨖
    "sublime-build"  => Icons::SUBLIME,          // 
    "sublime-keymap" => Icons::SUBLIME,          // 
    "sublime-menu"   => Icons::SUBLIME,          // 
    "sublime-options"=> Icons::SUBLIME,          // 
    "sublime-package"=> Icons::SUBLIME,          // 
    "sublime-project"=> Icons::SUBLIME,          // 
    "sublime-session"=> Icons::SUBLIME,          // 
    "sublime-settings"=>Icons::SUBLIME,          // 
    "sublime-snippet"=> Icons::SUBLIME,          // 
    "sublime-theme"  => Icons::SUBLIME,          // 
    "suo"            => '\u{e70c}',              // 
    "svelte"         => '\u{e697}',              // 
    "sv"             => Icons::LANG_HDL,         // 󰍛
    "svg"            => Icons::VECTOR,           // 󰕙
    "svh"            => Icons::LANG_HDL,         // 󰍛
    "swf"            => Icons::AUDIO,            // 
    "swift"          => '\u{e755}',              // 
    "t"              => Icons::LANG_PERL,        // 
    "tbc"            => Icons::TCL,              // 󰛓
    "tar"            => Icons::COMPRESSED,       // 
    "taz"            => Icons::COMPRESSED,       // 
    "tbz"            => Icons::COMPRESSED,       // 
    "tbz2"           => Icons::COMPRESSED,       // 
    "tc"             => Icons::DISK_IMAGE,       // 
    "tcl"            => Icons::TCL,              // 󰛓
    "tem"            => Icons::IMAGE,            // 
    "tex"            => Icons::LANG_TEX,         // 
    "tf"             => Icons::TERRAFORM,        // 󱁢
    "tfstate"        => Icons::TERRAFORM,        // 󱁢
    "tfvars"         => Icons::TERRAFORM,        // 󱁢
    "tgz"            => Icons::COMPRESSED,       // 
    "tif"            => Icons::IMAGE,            // 
    "tiff"           => Icons::IMAGE,            // 
    "tlz"            => Icons::COMPRESSED,       // 
    "tml"            => Icons::CONFIG,           // 
    "tmux"           => Icons::TMUX,             // 
    "toml"           => Icons::TOML,             // 
    "torrent"        => '\u{e275}',              // 
    "tres"           => Icons::GODOT,            // 
    "ts"             => Icons::LANG_TYPESCRIPT,  // 
    "tscn"           => Icons::GODOT,            // 
    "tsv"            => Icons::SHEET,            // 
    "tsx"            => Icons::REACT,            // 
    "ttc"            => Icons::FONT,             // 
    "ttf"            => Icons::FONT,             // 
    "twig"           => '\u{e61c}',              // 
    "txt"            => Icons::TEXT,             // 
    "typ"            => Icons::TYPST,            // 
    "txz"            => Icons::COMPRESSED,       // 
    "tz"             => Icons::COMPRESSED,       // 
    "tzo"            => Icons::COMPRESSED,       // 
    "tzst"           => Icons::COMPRESSED,       // 
    "ui"             => '\u{f2d0}',              // 
    "unity"          => Icons::UNITY,            // 
    "unity3d"        => Icons::UNITY,            // 
    "v"              => Icons::LANG_V,           // 
    "vala"           => '\u{e8d1}',              // 
    "vdi"            => Icons::DISK_IMAGE,       // 
    "vhd"            => Icons::DISK_IMAGE,       // 
    "vhs"            => '\u{F0A1B}',             // 󰨛
    "vi"             => '\u{e81e}',              // 
    "vhdl"           => Icons::LANG_HDL,         // 󰍛
    "video"          => Icons::VIDEO,            // 
    "vim"            => Icons::VIM,              // 
    "vmdk"           => Icons::DISK_IMAGE,       // 
    "vob"            => Icons::VIDEO,            // 
    "vqa"            => Icons::VIDEO,            // 
    "vqp"            => Icons::VIDEO,            // 
    "vsix"           => '\u{f0a1e}',             // 󰨞
    "vue"            => '\u{f0844}',             // 󰡄
    "war"            => Icons::LANG_JAVA,        // 
    "wav"            => Icons::AUDIO,            // 
    "webm"           => Icons::VIDEO,            // 
    "webmanifest"    => Icons::JSON,             // 
    "webp"           => Icons::IMAGE,            // 
    "whl"            => Icons::LANG_PYTHON,      // 
    "windows"        => Icons::OS_WINDOWS,       // 
    "wma"            => Icons::AUDIO,            // 
    "wmv"            => Icons::VIDEO,            // 
    "woff"           => Icons::FONT,             // 
    "woff2"          => Icons::FONT,             // 
    "wrl"            => Icons::FILE_3D,          // 󰆧
    "wrz"            => Icons::FILE_3D,          // 󰆧
    "wv"             => Icons::AUDIO,            // 
    "xaml"           => '\u{f0673}',             // 󰙳
    "xcf"            => Icons::GIMP,             // 
    "xci"            => '\u{F07E1}',             // 󰟡
    "xcplayground"   => '\u{e755}',              // 
    "xhtml"          => Icons::LANG_HTML,       // 
    "xlr"            => Icons::SHEET,            // 
    "xls"            => Icons::SHEET,            // 
    "xlsm"           => Icons::SHEET,            // 
    "xlsx"           => Icons::SHEET,            // 
    "xml"            => Icons::XML,              // 󰗀
    "xpi"            => '\u{eae6}',              // 
    "xpm"            => Icons::IMAGE,            // 
    "xul"            => Icons::XML,              // 󰗀
    "xz"             => Icons::COMPRESSED,       // 
    "x_b"            => Icons::CAD,              // 󰻫
    "x_t"            => Icons::CAD,              // 󰻫
    "yaml"           => Icons::YAML,             // 
    "yml"            => Icons::YAML,             // 
    "z"              => Icons::COMPRESSED,       // 
    "zig"            => '\u{e6a9}',              // 
    "zip"            => Icons::COMPRESSED,       // 
    "zsh"            => Icons::SHELL_CMD,        // 
    "zsh-theme"      => Icons::SHELL,            // 󱆃
    "zst"            => Icons::COMPRESSED,       // 
    "z64"            => '\u{f1393}',             // 󱎓
};

/// Converts the style used to paint a file name into the style that should be
/// used to paint an icon.
///
/// - The background colour should be preferred to the foreground colour, as
///   if one is set, it’s the more “obvious” colour choice.
/// - If neither is set, just use the default style.
/// - Attributes such as bold or underline should not be used to paint the
///   icon, as they can make it look weird.
pub fn iconify_style(style: Style) -> Style {
    style
        .background
        .or(style.foreground)
        .map(Style::from)
        .unwrap_or_default()
}

/// Lookup the icon for a plain file name and lowercase extension, without
/// needing a whole `File`. Used by the `--code` summary to give each
/// language the icon of a representative source file.
///
/// # Examples
///
/// ```
/// use lez::output::icons::icon_for_name_ext;
///
/// // Known filename
/// let icon = icon_for_name_ext("Dockerfile", None);
/// assert_eq!(icon, '\u{e650}');
///
/// // Known extension
/// let icon = icon_for_name_ext("main.rs", Some("rs"));
/// assert_eq!(icon, '\u{e68b}');
/// ```
pub fn icon_for_name_ext(name: &str, ext: Option<&str>) -> char {
    if let Some(icon) = FILENAME_ICONS.get(name) {
        *icon
    } else if let Some(ext) = ext {
        *EXTENSION_ICONS.get(ext).unwrap_or(&Icons::FILE) //
    } else {
        Icons::FILE_UNKNOW // 󰡯
    }
}

static SPECIAL_DIRS: LazyLock<HashMap<PathBuf, char>> = LazyLock::new(load_special_dirs);

/// The working directory, which a relative path is joined to for a lookup
/// in [`SPECIAL_DIRS`]. lez never changes it, so it is asked for once.
static WORKING_DIR: LazyLock<Option<PathBuf>> = LazyLock::new(|| std::env::current_dir().ok());

/// The icon of one of the user's own folders. [`SPECIAL_DIRS`] holds
/// absolute paths, while a listing of the working directory, or of a path
/// given relative to it, holds relative ones; those are made absolute, but
/// only for a directory named like one of the folders, so other names cost
/// nothing.
fn special_dir_icon(file: &File<'_>) -> Option<char> {
    if file.path.is_absolute() {
        return SPECIAL_DIRS.get(&file.path).copied();
    }
    let name = std::ffi::OsStr::new(&file.name);
    if !SPECIAL_DIRS.keys().any(|dir| dir.file_name() == Some(name)) {
        return None;
    }
    let absolute = path_clean::clean(WORKING_DIR.as_ref()?.join(&file.path));
    SPECIAL_DIRS.get(&absolute).copied()
}

/// Builds up the cache of special directories, mapping the directories it finds to the associated
/// icons.
fn load_special_dirs() -> HashMap<PathBuf, char> {
    let mut map = HashMap::new();

    // NOTE: maybe we should not use this for Windows, since AppData\Roaming is not really
    // a config directory (Windows does not split the config and data directories like this)
    if let Some(p) = dirs::config_dir() {
        map.insert(p, Icons::FOLDER_CONFIG);
    }
    if let Some(p) = dirs::desktop_dir() {
        map.insert(p, Icons::FOLDER_DESKTOP);
    }
    if let Some(p) = dirs::document_dir() {
        map.insert(p, Icons::FOLDER_DOCUMENTS);
    }
    if let Some(p) = dirs::download_dir() {
        map.insert(p, Icons::FOLDER_DOWNLOADS);
    }
    // NOTE: maybe we should make the home dir icon a profile/person icon like  (\uf415)
    // in Windows, instead of a home icon, since that is a more common representation
    // for Users\<User> in Windows
    if let Some(p) = dirs::home_dir() {
        map.insert(p, Icons::FOLDER_HOME);
    }
    if let Some(p) = dirs::audio_dir() {
        map.insert(p, Icons::FOLDER_MUSIC);
    }
    if let Some(p) = dirs::picture_dir() {
        map.insert(p, Icons::FOLDER_PICTURES);
    }
    if let Some(p) = dirs::video_dir() {
        map.insert(p, Icons::FOLDER_VIDEOS);
    }

    map
}

/// Mapping from specific MIME type to icon.
const MIME_ICONS: Map<&'static str, char> = phf_map! {
    "application/pdf"              => Icons::PDF,
    "application/postscript"       => Icons::DOCUMENT,
    "application/zip"              => Icons::COMPRESSED,
    "application/x-tar"            => Icons::COMPRESSED,
    "application/x-bzip"           => Icons::COMPRESSED,
    "application/x-bzip2"          => Icons::COMPRESSED,
    "application/gzip"             => Icons::COMPRESSED,
    "application/x-gzip"           => Icons::COMPRESSED,
    "application/x-lzip"           => Icons::COMPRESSED,
    "application/x-lzma"           => Icons::COMPRESSED,
    "application/x-lzop"           => Icons::COMPRESSED,
    "application/x-xz"             => Icons::COMPRESSED,
    "application/x-compress"       => Icons::COMPRESSED,
    "application/x-7z-compressed"  => Icons::COMPRESSED,
    "application/x-rar"            => Icons::COMPRESSED,
    "application/x-rar-compressed" => Icons::COMPRESSED,
    "application/x-rpm"            => Icons::COMPRESSED,
    "application/x-apple-diskimage"=> Icons::DISK_IMAGE,
    "application/x-deb"            => Icons::COMPRESSED,
    "application/x-hdf5"           => Icons::DATABASE,
    "application/x-parquet"        => Icons::DATABASE,
    "application/x-sqlite3"        => Icons::SQLITE,
    "application/zstd"             => Icons::COMPRESSED,
    "text/csv"                     => '\u{eefc}',
    "text/tab-separated-values"    => Icons::SHEET,
    "text/x-rust"                  => Icons::LANG_RUST,
    "text/x-c"                     => Icons::LANG_C,
    "text/x-csrc"                  => Icons::LANG_C,
    "text/x-c++"                   => Icons::LANG_CPP,
    "text/x-c++src"                => Icons::LANG_CPP,
    "text/x-python"                => Icons::LANG_PYTHON,
    "text/x-python3"               => Icons::LANG_PYTHON,
    "text/x-shellscript"           => Icons::SHELL,
    "text/markdown"                => Icons::MARKDOWN,
    "text/html"                    => Icons::LANG_HTML,
    "text/css"                     => Icons::LANG_CSS,
    "text/x-lisp"                  => Icons::LANG_LISP,
    "text/x-clojure"               => Icons::LANG_CLOJURE,
    "text/x-scala"                 => Icons::LANG_SCALA,
    "text/x-zig"                   => Icons::LANG_ZIG,
    "application/x-executable"     => Icons::BINARY,
    "application/x-sharedlib"      => Icons::LIBRARY,
    "application/x-pie-executable" => Icons::BINARY,
    "application/x-mach-binary"    => Icons::BINARY,
    "message/rfc822"               => Icons::MAIL,
};

/// Mapping from top-level MIME wildcard category to icon.
const MIME_WILDCARD_ICONS: Map<&'static str, char> = phf_map! {
    "image" => Icons::IMAGE,
    "video" => Icons::VIDEO,
    "audio" => Icons::AUDIO,
    "font"  => Icons::FONT,
};

/// Lookup the icon for a file based on the file's name, if the entry is a
/// directory, or by the lowercase file extension.
pub fn icon_for_file(file: &File<'_>, empty_dir_probe: &EmptyDirProbe) -> char {
    icon_with_source(file, empty_dir_probe).0
}

/// Which of the built-in tables gave a file its icon, for `--explain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconSource {
    /// One of the user's own folders, such as the home or downloads folder.
    SpecialDirectory,
    /// A directory known by its name, such as `.git`.
    DirectoryName,
    EmptyDirectory,
    Directory,
    /// A directory rendered with the regular folder icon because probing was
    /// disabled (`--probe-empty-dirs=never`, `LEZ_PROBE_EMPTY_DIRS=never`, or
    /// `LEZ_NO_EMPTY_DIR_ICON`).
    DirectoryNotProbed,
    /// A directory rendered with the regular folder icon because it lies on a
    /// remote, FUSE, or automount filesystem in `auto` mode.
    DirectoryRemoteSkipped,
    /// An online-only cloud directory (`SF_DATALESS` on macOS).
    DatalessDirectory,
    /// A file known by its whole name, such as `Makefile`.
    FileName,
    Extension,
    MimeType,
    /// A file whose MIME type is only known by its kind, such as `image`.
    MimeCategory,
    /// An online-only cloud file (`SF_DATALESS` on macOS).
    DatalessFile,
    /// A file with an extension no table knows.
    File,
    /// A file with no extension, that no table knows.
    FileWithoutExtension,
}

/// The icon for a file, and which table it came from.
pub fn icon_with_source(file: &File<'_>, empty_dir_probe: &EmptyDirProbe) -> (char, IconSource) {
    if file.points_to_directory() {
        let is_dataless = if matches!(empty_dir_probe, EmptyDirProbe::Never) {
            file.is_dataless_if_cached()
        } else {
            file.is_dataless()
        };
        if is_dataless {
            (Icons::FOLDER_CLOUD, IconSource::DatalessDirectory)
        } else if let Some(icon) = special_dir_icon(file) {
            (icon, IconSource::SpecialDirectory)
        } else if let Some(icon) = DIRECTORY_ICONS.get(file.name.as_str()) {
            (*icon, IconSource::DirectoryName)
        // `empty_dir_status` is the expensive part of drawing a listing with
        // icons, so it is asked only when its answer can change the glyph.
        } else if file.is_directory() {
            match file.empty_dir_status(empty_dir_probe) {
                EmptyDirStatus::Empty => (Icons::FOLDER_OPEN, IconSource::EmptyDirectory),
                EmptyDirStatus::NotEmpty => (Icons::FOLDER, IconSource::Directory),
                EmptyDirStatus::Disabled => (Icons::FOLDER, IconSource::DirectoryNotProbed),
                EmptyDirStatus::SkippedRemoteOrAutomount => {
                    (Icons::FOLDER, IconSource::DirectoryRemoteSkipped)
                }
            }
        } else {
            (Icons::FOLDER, IconSource::Directory)
        }
    } else if file.is_dataless() {
        (Icons::FILE_CLOUD, IconSource::DatalessFile)
    } else if let Some(icon) = FILENAME_ICONS.get(file.name.as_str()) {
        (*icon, IconSource::FileName)
    } else if let Some(icon) = file
        .ext
        .as_ref()
        .and_then(|ext| EXTENSION_ICONS.get(ext.as_str()))
    {
        (*icon, IconSource::Extension)
    } else if let Some(found) = file.mimetype().and_then(|mimetype| {
        MIME_ICONS
            .get(mimetype)
            .map(|icon| (*icon, IconSource::MimeType))
            .or_else(|| {
                mimetype
                    .split_once('/')
                    .and_then(|(mime, _)| MIME_WILDCARD_ICONS.get(mime))
                    .map(|icon| (*icon, IconSource::MimeCategory))
            })
    }) {
        found
    } else if file.ext.is_some() {
        (Icons::FILE, IconSource::File)
    } else {
        (Icons::FILE_UNKNOW, IconSource::FileWithoutExtension)
    }
}

/// Whether the built-in tables give `file` an icon of its own, rather than
/// one of the generic file and folder glyphs. Only those are what a theme's
/// `.default_file`, `.default_file_unknown`, `.default_directory` and
/// `.default_directory_empty` entries replace.
pub fn has_specific_icon(file: &File<'_>) -> bool {
    !matches!(
        icon_for_file(file, &EmptyDirProbe::Never),
        Icons::FILE | Icons::FILE_UNKNOW | Icons::FOLDER | Icons::FOLDER_OPEN
    )
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_janet_icon_mapping() {
        assert_eq!(
            icon_for_name_ext("main.janet", Some("janet")),
            Icons::LANG_JANET
        );
        assert_eq!(
            icon_for_name_ext("project.jdn", Some("jdn")),
            Icons::LANG_JANET
        );
    }

    /// Odin has no logo among the Nerd Font glyphs, so it takes a letter, as
    /// Janet does.
    #[test]
    fn test_odin_icon_mapping() {
        assert_eq!(
            icon_for_name_ext("main.odin", Some("odin")),
            Icons::LANG_ODIN
        );
    }

    #[test]
    fn test_tar_shorthand_icon_mapping() {
        for shorthand in ["tbz", "tbz2", "tgz", "tlz", "txz", "tzst"] {
            assert_eq!(
                icon_for_name_ext(&format!("backup.{shorthand}"), Some(shorthand)),
                Icons::COMPRESSED,
                "{shorthand}"
            );
        }
    }

    #[test]
    fn test_cb7_icon_mapping() {
        assert_eq!(icon_for_name_ext("comic.cb7", Some("cb7")), Icons::IMAGE);
    }

    #[test]
    fn test_lang_html_and_css_icon_consts() {
        // Renamed from HTML5/CSS3 to match the LANG_* naming convention.
        assert_eq!(Icons::LANG_HTML, '\u{f13b}');
        assert_eq!(Icons::LANG_CSS, '\u{e749}');
        assert_eq!(
            icon_for_name_ext("index.html", Some("html")),
            Icons::LANG_HTML
        );
        assert_eq!(icon_for_name_ext("page.htm", Some("htm")), Icons::LANG_HTML);
        assert_eq!(
            icon_for_name_ext("site.xhtml", Some("xhtml")),
            Icons::LANG_HTML
        );
        assert_eq!(icon_for_name_ext("style.css", Some("css")), Icons::LANG_CSS);
    }

    #[test]
    fn test_westwood_extension_icons() {
        assert_eq!(icon_for_name_ext("theme.aud", Some("aud")), Icons::AUDIO);
        assert_eq!(icon_for_name_ext("model.des", Some("des")), Icons::IMAGE);
        assert_eq!(icon_for_name_ext("artwork.int", Some("int")), Icons::IMAGE);
        assert_eq!(icon_for_name_ext("pak.mix", Some("mix")), Icons::COMPRESSED);
        assert_eq!(icon_for_name_ext("sprite.shp", Some("shp")), Icons::IMAGE);
        assert_eq!(icon_for_name_ext("tile.sno", Some("sno")), Icons::IMAGE);
        assert_eq!(icon_for_name_ext("tem.pal", Some("tem")), Icons::IMAGE);
        assert_eq!(icon_for_name_ext("movie.vqa", Some("vqa")), Icons::VIDEO);
        assert_eq!(icon_for_name_ext("movie.vqp", Some("vqp")), Icons::VIDEO);
    }

    #[test]
    fn test_ada_icon_mapping() {
        assert_eq!(icon_for_name_ext("main.adb", Some("adb")), Icons::LANG_ADA);
        assert_eq!(icon_for_name_ext("pkg.ads", Some("ads")), Icons::LANG_ADA);
        assert_eq!(icon_for_name_ext("test.ada", Some("ada")), Icons::LANG_ADA);
        assert_eq!(
            icon_for_name_ext("project.gpr", Some("gpr")),
            Icons::LANG_ADA
        );
    }

    #[test]
    fn test_dev_directory_and_extension_icons() {
        // Upstream #1626: Dev directory icon
        assert_eq!(DIRECTORY_ICONS.get("Dev"), Some(&'\u{f121}'));
        assert_eq!(DIRECTORY_ICONS.get("dev"), None); // Ensure lowercase 'dev' does not match

        // Upstream #1759: .eclass extension icon
        assert_eq!(
            icon_for_name_ext("autotools.eclass", Some("eclass")),
            '\u{f30d}'
        );
        assert_eq!(
            icon_for_name_ext("ebuild.ebuild", Some("ebuild")),
            '\u{f30d}'
        );

        // Upstream #1074: .astro extension icon
        assert_eq!(icon_for_name_ext("App.astro", Some("astro")), '\u{e6b3}');
        assert_eq!(icon_for_name_ext("Layout.astro", Some("astro")), '\u{e6b3}');
    }

    #[test]
    fn test_icon_for_name_ext_fallback() {
        assert_eq!(
            icon_for_name_ext("unknown.unknownext123", Some("unknownext123")),
            Icons::FILE
        );
        assert_eq!(icon_for_name_ext("noextension", None), Icons::FILE_UNKNOW);
    }

    #[test]
    fn test_mime_icons_mapping() {
        assert_eq!(MIME_ICONS.get("application/pdf"), Some(&Icons::PDF));
        assert_eq!(MIME_ICONS.get("application/zip"), Some(&Icons::COMPRESSED));
        assert_eq!(MIME_ICONS.get("text/x-rust"), Some(&Icons::LANG_RUST));
        assert_eq!(MIME_ICONS.get("text/x-clojure"), Some(&Icons::LANG_CLOJURE));
        assert_eq!(MIME_ICONS.get("text/x-lisp"), Some(&Icons::LANG_LISP));
        assert_eq!(MIME_ICONS.get("text/x-scala"), Some(&Icons::LANG_SCALA));
        assert_eq!(MIME_ICONS.get("text/x-zig"), Some(&Icons::LANG_ZIG));
        assert_eq!(MIME_ICONS.get("message/rfc822"), Some(&Icons::MAIL));

        assert_eq!(MIME_WILDCARD_ICONS.get("image"), Some(&Icons::IMAGE));
        assert_eq!(MIME_WILDCARD_ICONS.get("video"), Some(&Icons::VIDEO));
        assert_eq!(MIME_WILDCARD_ICONS.get("audio"), Some(&Icons::AUDIO));
        assert_eq!(MIME_WILDCARD_ICONS.get("font"), Some(&Icons::FONT));
    }

    #[test]
    fn dataless_entries_override_builtin_icons_and_skip_empty_probe() {
        let temp = tempfile::Builder::new()
            .prefix("lez_icons_dataless_")
            .tempdir()
            .unwrap();
        for name in ["report.pdf", "Makefile", "noext", "plain.unknownext"] {
            let p = temp.path().join(name);
            std::fs::write(&p, b"").unwrap();
            let file = File::from_args(p, None, None, false, false, false, None);
            file.set_dataless_for_test(true);
            assert_eq!(
                icon_with_source(&file, &EmptyDirProbe::Always),
                (Icons::FILE_CLOUD, IconSource::DatalessFile),
                "{name}"
            );
            assert!(has_specific_icon(&file), "{name}");
        }

        for name in ["cloud_empty", "src"] {
            let p = temp.path().join(name);
            std::fs::create_dir(&p).unwrap();
            let dir = File::from_args(p, None, None, false, false, false, None);
            dir.set_dataless_for_test(true);
            assert_eq!(
                icon_with_source(&dir, &EmptyDirProbe::Always),
                (Icons::FOLDER_CLOUD, IconSource::DatalessDirectory),
                "{name}"
            );
            assert!(has_specific_icon(&dir), "{name}");
        }

        let local_pdf = temp.path().join("local.pdf");
        std::fs::write(&local_pdf, b"").unwrap();
        let local = File::from_args(local_pdf, None, None, false, false, false, None);
        assert_eq!(
            icon_with_source(&local, &EmptyDirProbe::Never),
            (Icons::PDF, IconSource::Extension)
        );

        let local_dir_path = temp.path().join("uncached_dir");
        std::fs::create_dir(&local_dir_path).unwrap();
        let dir_ft = std::fs::symlink_metadata(&local_dir_path)
            .unwrap()
            .file_type();
        let local_dir = File::from_args(
            local_dir_path,
            None,
            None,
            false,
            false,
            false,
            Some(dir_ft),
        );
        assert_eq!(
            icon_with_source(&local_dir, &EmptyDirProbe::Never),
            (Icons::FOLDER, IconSource::DirectoryNotProbed)
        );
        assert!(
            local_dir.metadata.get().is_none(),
            "EmptyDirProbe::Never must not stat directories"
        );

        #[cfg(unix)]
        {
            let target = temp.path().join("target.pdf");
            std::fs::write(&target, b"").unwrap();
            let link_path = temp.path().join("link.pdf");
            std::os::unix::fs::symlink(&target, &link_path).unwrap();
            let link = File::from_args(link_path, None, None, false, false, false, None);
            link.set_dataless_for_test(false);
            assert_eq!(
                icon_with_source(&link, &EmptyDirProbe::Never),
                (Icons::PDF, IconSource::Extension)
            );
        }
    }
}
