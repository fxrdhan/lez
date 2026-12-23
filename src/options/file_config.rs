// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Global and per-directory configuration file support (`config.toml`, `.lez.toml`).

use serde::Deserialize;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::options::config::config_dir;
use crate::options::vars::{self, Vars};

/// Upper bound on local configuration file size (1 MiB) so a crafted file in
/// a working directory cannot exhaust memory.
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Top-level configuration file schema (supports both TOML and YAML).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct FileConfig {
    pub config: LocalConfigPolicy,
    pub display: DisplayConfig,
    pub filter: FilterConfig,
    pub git: GitConfig,
    pub icons: IconsConfig,
    pub theme: ThemeConfigSection,
    pub loc: LocConfig,
}

/// Trust policy for per-directory local config files (`.lez.toml`, `.eza.toml`).
///
/// Only honoured when read from the global config file or an explicit config;
/// local configs cannot grant trust to other directories.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct LocalConfigPolicy {
    pub allow_local: Option<bool>,
    pub trusted_dirs: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct DisplayConfig {
    pub mode: Option<String>,
    pub header: Option<bool>,
    pub group: Option<bool>,
    pub numeric: Option<bool>,
    pub links: Option<bool>,
    pub inode: Option<bool>,
    pub mounts: Option<bool>,
    pub blocksize: Option<bool>,
    pub blocks: Option<bool>,
    pub total_size: Option<bool>,
    pub size_digits: Option<u8>,
    pub time_style: Option<String>,
    pub octal_permissions: Option<bool>,
    pub dereference: Option<bool>,
    pub extended: Option<bool>,
    pub security_context: Option<bool>,
    pub file_flags: Option<bool>,
    pub smart_group: Option<bool>,
    pub owner_width: Option<u16>,
    pub classify: Option<String>,
    pub absolute: Option<String>,
    pub hyperlink: Option<String>,
    pub quotes: Option<String>,
    pub language: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct FilterConfig {
    pub all: Option<bool>,
    pub almost_all: Option<bool>,
    pub only_dirs: Option<bool>,
    pub only_files: Option<bool>,
    pub ignore_globs: Option<Vec<String>>,
    pub ignore_submodules: Option<bool>,
    pub git_ignore: Option<bool>,
    pub sort: Option<String>,
    pub reverse: Option<bool>,
    pub level: Option<usize>,
    pub show_dotfiles: Option<bool>,
    #[serde(alias = "hide_system", alias = "no_system_files")]
    pub no_system: Option<bool>,
    #[serde(alias = "hide_hidden_attrib", alias = "no_hidden_attributes")]
    pub no_hidden_attrib: Option<bool>,
    #[serde(alias = "no_junctions")]
    pub no_hidden_links: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct GitConfig {
    pub git: Option<bool>,
    pub git_glyphs: Option<bool>,
    pub git_repos: Option<bool>,
    pub git_repos_no_status: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct IconsConfig {
    pub icons: Option<String>,
    pub spacing: Option<usize>,
    pub probe_empty_dirs: Option<String>,
    pub probe_empty_dirs_paths: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct ThemeConfigSection {
    pub color: Option<String>,
    pub color_scale: Option<String>,
    pub color_scale_mode: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "snake_case")]
pub struct LocConfig {
    pub sub_files: Option<String>,
    pub percent_digits: Option<u8>,
    pub language: Option<bool>,
}

impl FileConfig {
    /// Merge another config into `self`, where fields in `other` take precedence if `Some`.
    pub fn merge_with(&mut self, other: FileConfig) {
        macro_rules! merge_field {
            ($self_struct:expr, $other_struct:expr, $($field:ident),* $(,)?) => {
                $(
                    if $other_struct.$field.is_some() {
                        $self_struct.$field = $other_struct.$field;
                    }
                )*
            };
        }

        merge_field!(
            self.display,
            other.display,
            mode,
            header,
            group,
            numeric,
            links,
            inode,
            mounts,
            blocksize,
            blocks,
            total_size,
            size_digits,
            time_style,
            octal_permissions,
            dereference,
            extended,
            security_context,
            file_flags,
            smart_group,
            owner_width,
            classify,
            absolute,
            hyperlink,
            quotes,
            language,
        );

        merge_field!(
            self.filter,
            other.filter,
            all,
            almost_all,
            only_dirs,
            only_files,
            ignore_globs,
            ignore_submodules,
            git_ignore,
            sort,
            reverse,
            level,
            show_dotfiles,
            no_system,
            no_hidden_attrib,
            no_hidden_links,
        );

        merge_field!(
            self.git,
            other.git,
            git,
            git_glyphs,
            git_repos,
            git_repos_no_status,
        );

        merge_field!(
            self.icons,
            other.icons,
            icons,
            spacing,
            probe_empty_dirs,
            probe_empty_dirs_paths,
        );

        merge_field!(
            self.theme,
            other.theme,
            color,
            color_scale,
            color_scale_mode,
            name,
        );

        merge_field!(self.loc, other.loc, sub_files, percent_digits, language);
    }

    /// Load and parse a config file from a path (supports TOML or YAML).
    pub fn from_file(path: &Path) -> Option<Self> {
        let content = fs::read_to_string(path).ok()?;
        content.parse().ok()
    }

    fn parse_explicit_file(path: &Path) -> Option<Self> {
        match fs::read_to_string(path) {
            Ok(content) => Self::parse_reporting(path, &content),
            Err(e) => {
                eprintln!("lez: Failed to read config file {:?}: {e}", path);
                None
            }
        }
    }

    /// Reads a config file lez looked for on its own in the global config
    /// directory. `None` when there is no file at `path`, so the next candidate
    /// is tried; otherwise the file's settings, or none after reporting why it
    /// could not be read or parsed, as for a file given with `--config`.
    fn discover(path: &Path) -> Option<Option<Self>> {
        match fs::read_to_string(path) {
            Ok(content) => Some(Self::parse_reporting(path, &content)),
            // Asked only on failure: a directory of that name is no file.
            Err(_) if !path.is_file() => None,
            Err(e) => {
                eprintln!("lez: Failed to read config file {:?}: {e}", path);
                Some(None)
            }
        }
    }

    /// Reads a local (per-directory) config file only after verifying it is not
    /// a symlink, is bounded in size, and on Unix is a regular file owned by
    /// the current effective UID, not group- or world-writable, and not inside
    /// a world-writable non-sticky directory.
    fn discover_local(path: &Path) -> Option<Option<Self>> {
        let symlink_meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => {
                eprintln!("lez: Failed to read config file {:?}: {e}", path);
                return Some(None);
            }
        };

        if symlink_meta.file_type().is_dir() {
            return None;
        }
        if symlink_meta.file_type().is_symlink() {
            eprintln!(
                "lez: Ignoring untrusted local config {:?}: symbolic links are not allowed",
                path
            );
            return Some(None);
        }

        #[cfg(unix)]
        if !Self::check_local_unix_metadata(path, &symlink_meta) {
            return Some(None);
        }

        let mut open_opts = fs::OpenOptions::new();
        open_opts.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open_opts.custom_flags(libc::O_NOFOLLOW);
        }

        let file = match open_opts.open(path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("lez: Failed to read config file {:?}: {e}", path);
                return Some(None);
            }
        };

        let meta = match file.metadata() {
            Ok(m) => m,
            Err(e) => {
                eprintln!("lez: Failed to read config file {:?}: {e}", path);
                return Some(None);
            }
        };

        if !meta.is_file() {
            eprintln!(
                "lez: Ignoring untrusted local config {:?}: not a regular file",
                path
            );
            return Some(None);
        }

        #[cfg(unix)]
        if !Self::check_local_unix_metadata(path, &meta) {
            return Some(None);
        }

        let mut buf = Vec::new();
        if let Err(e) = file.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut buf) {
            eprintln!("lez: Failed to read config file {:?}: {e}", path);
            return Some(None);
        }
        if (buf.len() as u64) > MAX_CONFIG_BYTES {
            eprintln!(
                "lez: Ignoring untrusted local config {:?}: exceeds {} byte limit",
                path, MAX_CONFIG_BYTES
            );
            return Some(None);
        }
        let content = match String::from_utf8(buf) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("lez: Failed to read config file {:?}: {e}", path);
                return Some(None);
            }
        };

        Some(Self::parse_reporting(path, &content))
    }

    #[cfg(unix)]
    fn check_local_unix_metadata(path: &Path, meta: &fs::Metadata) -> bool {
        use std::os::unix::fs::MetadataExt;

        // SAFETY: `geteuid` takes no arguments and cannot fail.
        let euid = unsafe { libc::geteuid() };
        if meta.uid() != euid {
            eprintln!(
                "lez: Ignoring untrusted local config {:?}: not owned by current user",
                path
            );
            return false;
        }
        if meta.mode() & 0o022 != 0 {
            eprintln!(
                "lez: Ignoring untrusted local config {:?}: file is group- or world-writable",
                path
            );
            return false;
        }
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
            && let Ok(dir_meta) = fs::symlink_metadata(parent)
            && dir_meta.mode() & 0o002 != 0
            && dir_meta.mode() & 0o1000 == 0
        {
            eprintln!(
                "lez: Ignoring untrusted local config {:?}: parent directory is world-writable without sticky bit",
                path
            );
            return false;
        }
        true
    }

    fn expand_trusted_dir<V: Vars>(entry: &str, vars: &V) -> PathBuf {
        if let Some(rest) = entry.strip_prefix("~/")
            && let Some(home) = vars
                .get(vars::HOME)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .or_else(|| vars.platform_home_dir())
        {
            home.join(rest)
        } else if entry == "~"
            && let Some(home) = vars
                .get(vars::HOME)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .or_else(|| vars.platform_home_dir())
        {
            home
        } else {
            PathBuf::from(entry)
        }
    }

    fn is_local_config_allowed<V: Vars>(global: &FileConfig, vars: &V, cwd: &Path) -> bool {
        if let Some(val) = vars.get(vars::LEZ_ALLOW_LOCAL_CONFIG) {
            let s = val.to_string_lossy();
            if s.eq_ignore_ascii_case("1")
                || s.eq_ignore_ascii_case("true")
                || s.eq_ignore_ascii_case("yes")
            {
                return true;
            }
            if s.eq_ignore_ascii_case("0")
                || s.eq_ignore_ascii_case("false")
                || s.eq_ignore_ascii_case("no")
            {
                return false;
            }
        }

        if global.config.allow_local == Some(true) {
            return true;
        }

        if let Some(trusted_dirs) = &global.config.trusted_dirs {
            let resolved_cwd = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
            for entry in trusted_dirs {
                let candidate = Self::expand_trusted_dir(entry, vars);
                let resolved_candidate =
                    fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
                if resolved_cwd.starts_with(&resolved_candidate) {
                    return true;
                }
            }
        }

        false
    }

    fn parse_reporting(path: &Path, content: &str) -> Option<Self> {
        let toml_err = match toml::from_str::<Self>(content) {
            Ok(cfg) => return Some(cfg),
            Err(e) => e,
        };
        let yaml_err = match serde_norway::from_str::<Self>(content) {
            Ok(cfg) => return Some(cfg),
            Err(e) => e,
        };
        let is_yaml = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"));
        let err_msg = if is_yaml {
            yaml_err.to_string()
        } else {
            toml_err.to_string()
        };
        // A TOML error ends its own last line, under the snippet it quotes.
        let err_msg = err_msg.trim_end();
        eprintln!("lez: Failed to parse config file {:?}: {err_msg}", path);
        None
    }

    /// Load global and local configuration with precedence:
    /// local (`.lez.toml` in cwd) > global (`config.toml` in config dir).
    pub fn load_merged<V: Vars>(
        custom_file: Option<&Path>,
        no_config: bool,
        vars: &V,
        cwd: Option<&Path>,
    ) -> Self {
        if no_config {
            return Self::default();
        }

        // 1. If explicit config file was requested via CLI or env var
        if let Some(custom) = custom_file {
            return Self::parse_explicit_file(custom).unwrap_or_default();
        }

        // An empty variable names no file, as an unset one does, so it
        // neither shadows the next name nor turns discovery off.
        if let Some(env_file) = [
            vars::LEZ_CONFIG_FILE,
            vars::EZA_CONFIG_FILE,
            vars::EXA_CONFIG_FILE,
        ]
        .into_iter()
        .find_map(|name| vars.get(name).filter(|value| !value.is_empty()))
        {
            let path = PathBuf::from(env_file);
            return Self::parse_explicit_file(&path).unwrap_or_default();
        }

        let mut config = Self::default();

        // 2. Discover and load Global config
        let config_dir = config_dir(vars);
        if !config_dir.as_os_str().is_empty() {
            let candidates = [
                config_dir.join("config.toml"),
                config_dir.join("lez.toml"),
                config_dir.join("config.yaml"),
                config_dir.join("config.yml"),
            ];
            // The first file there is the one used; one that does not parse
            // is reported rather than passed over for the next.
            if let Some(global_cfg) = candidates.iter().find_map(|path| Self::discover(path)) {
                let global_cfg = global_cfg.unwrap_or_default();
                config.config = global_cfg.config.clone();
                config.merge_with(global_cfg);
            }
        }

        // 3. Discover and load Local (per-directory) config (.lez.toml / .eza.toml)
        // only when explicitly opted in via LEZ_ALLOW_LOCAL_CONFIG or global [config].
        let cwd_path = cwd.map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        if Self::is_local_config_allowed(&config, vars, &cwd_path) {
            let local_candidates = [
                cwd_path.join(".lez.toml"),
                cwd_path.join(".lez.yaml"),
                cwd_path.join(".lez.yml"),
                cwd_path.join(".eza.toml"),
                cwd_path.join(".eza.yaml"),
            ];

            if let Some(local_cfg) = local_candidates
                .iter()
                .find_map(|path| Self::discover_local(path))
            {
                config.merge_with(local_cfg.unwrap_or_default());
            }
        }

        config
    }
}

impl std::str::FromStr for FileConfig {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Ok(config) = toml::from_str::<FileConfig>(s) {
            return Ok(config);
        }
        if let Ok(config) = serde_norway::from_str::<FileConfig>(s) {
            return Ok(config);
        }
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn parse_toml_config() {
        let toml_str = r#"
[display]
header = true
size_digits = 4
time_style = "relative-recent"
classify = "auto"

[git]
git = true
git_glyphs = true

[icons]
icons = "always"
spacing = 2
"#;
        let config = FileConfig::from_str(toml_str).unwrap();
        assert_eq!(config.display.header, Some(true));
        assert_eq!(config.display.size_digits, Some(4));
        assert_eq!(
            config.display.time_style,
            Some("relative-recent".to_string())
        );
        assert_eq!(config.display.classify, Some("auto".to_string()));
        assert_eq!(config.git.git, Some(true));
        assert_eq!(config.git.git_glyphs, Some(true));
        assert_eq!(config.icons.icons, Some("always".to_string()));
        assert_eq!(config.icons.spacing, Some(2));
    }

    #[test]
    fn merge_local_overrides_global() {
        let global_str = r#"
[display]
header = true
size_digits = 3
classify = "auto"

[git]
git = true
"#;
        let local_str = r#"
[display]
size_digits = 5
classify = "always"

[git]
git = false
"#;
        let mut global = FileConfig::from_str(global_str).unwrap();
        let local = FileConfig::from_str(local_str).unwrap();

        global.merge_with(local);

        assert_eq!(global.display.header, Some(true)); // inherited from global
        assert_eq!(global.display.size_digits, Some(5)); // overridden by local
        assert_eq!(global.display.classify.as_deref(), Some("always")); // overridden by local
        assert_eq!(global.git.git, Some(false)); // overridden by local
    }

    #[test]
    fn parse_and_merge_probe_empty_dirs_config() {
        let global_str = r#"
[icons]
probe_empty_dirs = "auto"
probe_empty_dirs_paths = ["/mnt/user/projects"]
"#;
        let local_str = r#"
[icons]
probe_empty_dirs = "always"
"#;
        let mut global = FileConfig::from_str(global_str).unwrap();
        assert_eq!(global.icons.probe_empty_dirs.as_deref(), Some("auto"));
        assert_eq!(
            global.icons.probe_empty_dirs_paths,
            Some(vec!["/mnt/user/projects".to_string()])
        );

        let yaml_str =
            "icons:\n  probe_empty_dirs: never\n  probe_empty_dirs_paths:\n    - ~/work\n";
        let yaml_cfg = FileConfig::from_str(yaml_str).unwrap();
        assert_eq!(yaml_cfg.icons.probe_empty_dirs.as_deref(), Some("never"));
        assert_eq!(
            yaml_cfg.icons.probe_empty_dirs_paths,
            Some(vec!["~/work".to_string()])
        );

        let local = FileConfig::from_str(local_str).unwrap();
        global.merge_with(local);
        assert_eq!(global.icons.probe_empty_dirs.as_deref(), Some("always"));
        assert_eq!(
            global.icons.probe_empty_dirs_paths,
            Some(vec!["/mnt/user/projects".to_string()])
        );
    }
}
