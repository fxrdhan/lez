// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use crate::theme::lsc::Pair;
use nu_ansi_term::{
    Color::{Black, Blue, Cyan, Fixed, Green, Purple, Red, Yellow},
    Style,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::default::Default;

#[derive(Debug, Default, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct IconStyle {
    pub glyph: Option<String>,
    pub style: Option<Style>,
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct FileNameStyle {
    pub icon: Option<IconStyle>,
    pub filename: Option<Style>,
}

#[rustfmt::skip]
#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct UiStyles {
    pub colourful: Option<bool>,

    pub filekinds:        Option<FileKinds>,
    pub perms:            Option<Permissions>,
    pub size:             Option<Size>,
    pub users:            Option<Users>,
    pub links:            Option<Links>,
    pub git:              Option<Git>,
    pub git_repo:         Option<GitRepo>,
    pub security_context: Option<SecurityContext>,
    pub file_type:        Option<FileType>,
    pub tags:             Option<Tags>,

    pub punctuation:  Option<Style>,          // xx
    pub date:         Option<Style>,          // da
    pub inode:        Option<Style>,          // in
    pub blocks:       Option<Style>,          // bl
    pub header:       Option<Style>,          // hd
    pub octal:        Option<Style>,          // oc
    pub flags:        Option<Style>,          // ff
    pub hidden_warning: Option<Style>,        // hw
    pub quote:        Option<Style>,          // qu

    pub symlink_path:         Option<Style>,  // lp
    pub control_char:         Option<Style>,  // cc
    pub broken_symlink:       Option<Style>,  // or
    pub broken_path_overlay:  Option<Style>,  // bO
    pub missing_target:       Option<Style>,  // mi
    pub capability:           Option<Style>,  // ca
    pub multi_hardlink:       Option<Style>,  // mh
    pub setuid:               Option<Style>,  // LS_COLORS su
    pub setgid:               Option<Style>,  // LS_COLORS sg
    pub sticky_other_writable: Option<Style>, // LS_COLORS tw
    pub other_writable:       Option<Style>,  // LS_COLORS ow
    pub sticky:               Option<Style>,  // LS_COLORS st

    pub filenames: Option<HashMap<String, FileNameStyle>>,
    pub extensions: Option<HashMap<String, FileNameStyle>>,
    pub directorynames: Option<HashMap<String, FileNameStyle>>,
    pub mimetypes: Option<HashMap<String, FileNameStyle>>,
}
// Macro to generate .unwrap_or_default getters for each field to cut down boilerplate
macro_rules! field_accessors {
    ($struct_name:ident, $($field_name:ident: Option<$type:ty>),*) => {
        impl $struct_name {
            $(
                #[allow(clippy::wrong_self_convention, clippy::new_ret_no_self)]
                #[must_use] pub fn $field_name(&self) -> $type {
                    self.$field_name.unwrap_or_default()
                }
            )*
        }
    };
}
macro_rules! update_field_accessors {
    ($struct_name:ident, $($field_name:ident: Option<$type:ty>),*) => {
        impl $struct_name {
            $(
                pub fn $field_name(&mut self) -> &mut $type {
                    self.$field_name.get_or_insert_with(Default::default)
                }
            )*
        }
    };
}

update_field_accessors!(
    UiStyles,
    colourful: Option<bool>,
    filekinds: Option<FileKinds>,
    perms: Option<Permissions>,
    size: Option<Size>,
    file_type: Option<FileType>,
    security_context: Option<SecurityContext>,
    users: Option<Users>,
    links: Option<Links>,
    git: Option<Git>,
    git_repo: Option<GitRepo>,
    tags: Option<Tags>
);

field_accessors!(
    UiStyles,
    punctuation: Option<Style>,
    date: Option<Style>,
    inode: Option<Style>,
    blocks: Option<Style>,
    header: Option<Style>,
    octal: Option<Style>,
    flags: Option<Style>,
    hidden_warning: Option<Style>,
    quote: Option<Style>,
    symlink_path: Option<Style>,
    control_char: Option<Style>,
    broken_symlink: Option<Style>,
    broken_path_overlay: Option<Style>,
    capability: Option<Style>,
    multi_hardlink: Option<Style>,
    setuid: Option<Style>,
    setgid: Option<Style>,
    sticky_other_writable: Option<Style>,
    other_writable: Option<Style>,
    sticky: Option<Style>
);

/// How symbolic links should be coloured: with a fixed style, or by
/// following `ln=target` and borrowing the target file's colour instead.
#[rustfmt::skip]
#[derive(Clone, Eq, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LinkStyle {
    AnsiStyle(Style),
    Target(Style),
}

impl LinkStyle {
    /// Returns whether this link style follows the target file's colour.
    #[must_use]
    pub fn is_target(&self) -> bool {
        matches!(self, Self::Target(_))
    }

    /// Returns the modifier/attribute style associated with this link style.
    #[must_use]
    pub fn style(&self) -> Style {
        match self {
            Self::AnsiStyle(s) | Self::Target(s) => *s,
        }
    }
}

impl Default for LinkStyle {
    fn default() -> Self {
        Self::AnsiStyle(Style::default())
    }
}

/// Returns true if the string specifies `target` (case-insensitively), optionally with ANSI codes.
#[must_use]
pub fn is_target_str(s: &str) -> bool {
    s.split(';')
        .any(|p| p.trim().eq_ignore_ascii_case("target"))
}

/// Merges style attributes from an existing theme style and an environment variable style for target symlinks.
#[must_use]
pub fn merge_target_styles(existing: Style, env_style: Style) -> Style {
    Style {
        foreground: None,
        background: env_style.background.or(existing.background),
        is_bold: env_style.is_bold || existing.is_bold,
        is_dimmed: env_style.is_dimmed || existing.is_dimmed,
        is_italic: env_style.is_italic || existing.is_italic,
        is_underline: env_style.is_underline || existing.is_underline,
        is_blink: env_style.is_blink || existing.is_blink,
        is_reverse: env_style.is_reverse || existing.is_reverse,
        is_hidden: env_style.is_hidden || existing.is_hidden,
        is_strikethrough: env_style.is_strikethrough || existing.is_strikethrough,
        prefix_with_reset: env_style.prefix_with_reset || existing.prefix_with_reset,
    }
}

#[rustfmt::skip]
#[derive(Clone, Eq, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileKinds {
    pub normal: Option<Style>,        // fi
    pub directory: Option<Style>,     // di
    pub symlink: Option<LinkStyle>,   // ln
    pub pipe: Option<Style>,          // pi
    pub block_device: Option<Style>,  // bd
    pub char_device: Option<Style>,   // cd
    pub socket: Option<Style>,        // so
    pub special: Option<Style>,       // sp
    pub executable: Option<Style>,    // ex
    pub mount_point: Option<Style>,   // mp
    pub btrfs_subvol: Option<Style>,  // sv
}

impl Default for FileKinds {
    fn default() -> Self {
        Self {
            normal: Some(Style::default()),
            directory: Some(Blue.bold()),
            symlink: Some(LinkStyle::AnsiStyle(Cyan.normal())),
            pipe: Some(Yellow.normal()),
            block_device: Some(Yellow.bold()),
            char_device: Some(Yellow.bold()),
            socket: Some(Red.bold()),
            special: Some(Yellow.normal()),
            executable: Some(Green.bold()),
            mount_point: Some(Blue.bold().underline()),
            btrfs_subvol: Some(Blue.underline()),
        }
    }
}
field_accessors!(
    FileKinds,
    normal: Option<Style>,
    directory: Option<Style>,
    symlink: Option<LinkStyle>,
    pipe: Option<Style>,
    block_device: Option<Style>,
    char_device: Option<Style>,
    socket: Option<Style>,
    special: Option<Style>,
    executable: Option<Style>,
    mount_point: Option<Style>,
    btrfs_subvol: Option<Style>
);

#[rustfmt::skip]
#[derive(Clone, Copy,Eq, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Permissions {
    pub user_read:         Option<Style>,  // ur
    pub user_write:         Option<Style>,  // uw
    pub user_execute_file:  Option<Style>,  // ux
    pub user_execute_other: Option<Style>,  // ue

    pub group_read:    Option<Style>,       // gr
    pub group_write:   Option<Style>,       // gw
    pub group_execute: Option<Style>,       // gx

    pub other_read:    Option<Style>,       // tr
    pub other_write:   Option<Style>,       // tw
    pub other_execute: Option<Style>,       // tx

    pub special_user_file: Option<Style>,   // su
    pub special_other:     Option<Style>,   // sf

    pub attribute: Option<Style>,           // xa
}
field_accessors!(
    Permissions,
    user_read: Option<Style>,
    user_write: Option<Style>,
    user_execute_file: Option<Style>,
    user_execute_other: Option<Style>,
    group_read: Option<Style>,
    group_write: Option<Style>,
    group_execute: Option<Style>,
    other_read: Option<Style>,
    other_write: Option<Style>,
    other_execute: Option<Style>,
    special_user_file: Option<Style>,
    special_other: Option<Style>,
    attribute: Option<Style>
);

#[rustfmt::skip]
#[derive(Clone, Copy, Eq, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub major: Option<Style>,        // df
    pub minor: Option<Style>,        // ds

    pub number_byte: Option<Style>,  // sn nb
    pub number_kilo: Option<Style>,  // sn nk
    pub number_mega: Option<Style>,  // sn nm
    pub number_giga: Option<Style>,  // sn ng
    pub number_huge: Option<Style>,  // sn nt

    pub unit_byte: Option<Style>,    // sb ub
    pub unit_kilo: Option<Style>,    // sb uk
    pub unit_mega: Option<Style>,    // sb um
    pub unit_giga: Option<Style>,    // sb ug
    pub unit_huge: Option<Style>,    // sb ut
}
field_accessors!(
    Size,
    major: Option<Style>,
    minor: Option<Style>,
    number_byte: Option<Style>,
    number_kilo: Option<Style>,
    number_mega: Option<Style>,
    number_giga: Option<Style>,
    number_huge: Option<Style>,
    unit_byte: Option<Style>,
    unit_kilo: Option<Style>,
    unit_mega: Option<Style>,
    unit_giga: Option<Style>,
    unit_huge: Option<Style>
);

#[rustfmt::skip]
#[derive(Clone, Copy, Debug,Eq, Default, PartialEq, Serialize, Deserialize)]
pub struct Users {
    pub user_you: Option<Style>,           // uu
    pub user_root: Option<Style>,          // uR
    pub user_other: Option<Style>,         // un
    pub group_yours: Option<Style>,        // gu
    pub group_other: Option<Style>,        // gn
    pub group_root: Option<Style>,         // gR
}
field_accessors!(
    Users,
    user_you: Option<Style>,
    user_root: Option<Style>,
    user_other: Option<Style>,
    group_yours: Option<Style>,
    group_other: Option<Style>,
    group_root: Option<Style>
);

#[rustfmt::skip]
#[allow(unused)]
#[derive(Clone, Copy, Debug, Eq, Default, PartialEq, Serialize, Deserialize)]
pub struct Links {
    pub normal: Option<Style>,           // lc
    pub multi_link_file: Option<Style>,  // lm
}
field_accessors!(Links, normal: Option<Style>, multi_link_file: Option<Style>);

#[rustfmt::skip]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Git {
    pub new: Option<Style>,         // ga
    pub modified: Option<Style>,    // gm
    pub deleted: Option<Style>,     // gd
    pub renamed: Option<Style>,     // gv
    pub typechange: Option<Style>,  // gt
    pub ignored: Option<Style>,     // gi
    pub conflicted: Option<Style>,  // gc
    pub not_modified: Option<Style>,

    pub new_glyph: Option<String>,
    pub modified_glyph: Option<String>,
    pub deleted_glyph: Option<String>,
    pub renamed_glyph: Option<String>,
    pub typechange_glyph: Option<String>,
    pub ignored_glyph: Option<String>,
    pub conflicted_glyph: Option<String>,
    pub not_modified_glyph: Option<String>,
}

field_accessors!(
    Git,
    new: Option<Style>,
    modified: Option<Style>,
    deleted: Option<Style>,
    renamed: Option<Style>,
    typechange: Option<Style>,
    ignored: Option<Style>,
    conflicted: Option<Style>,
    not_modified: Option<Style>
);
impl Default for Git {
    fn default() -> Self {
        Git {
            new: Some(Green.normal()),
            modified: Some(Blue.normal()),
            deleted: Some(Red.normal()),
            renamed: Some(Yellow.normal()),
            typechange: Some(Purple.normal()),
            ignored: Some(Style::default().dimmed()),
            conflicted: Some(Red.normal()),
            not_modified: None,

            new_glyph: None,
            modified_glyph: None,
            deleted_glyph: None,
            renamed_glyph: None,
            typechange_glyph: None,
            ignored_glyph: None,
            conflicted_glyph: None,
            not_modified_glyph: None,
        }
    }
}

#[rustfmt::skip]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GitRepo {
    pub branch_main: Option<Style>,     //Gm
    pub branch_other: Option<Style>,    //Go
    pub git_clean: Option<Style>,       //Gc
    pub git_dirty: Option<Style>,       //Gd
    pub branch_worktree: Option<Style>, //Gw

    pub git_clean_glyph: Option<String>,
    pub git_dirty_glyph: Option<String>,
}
field_accessors!(
    GitRepo,
    branch_main: Option<Style>,
    branch_other: Option<Style>,
    git_clean: Option<Style>,
    git_dirty: Option<Style>,
    branch_worktree: Option<Style>
);
impl Default for GitRepo {
    fn default() -> Self {
        Self {
            branch_main: Some(Green.normal()),
            branch_other: Some(Yellow.normal()),
            git_clean: Some(Green.normal()),
            git_dirty: Some(Yellow.bold()),
            branch_worktree: Some(Cyan.normal()),
            git_clean_glyph: None,
            git_dirty_glyph: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Default, PartialEq, Serialize, Deserialize)]
pub struct SELinuxContext {
    pub colon: Option<Style>,
    pub user: Option<Style>,  // Su
    pub role: Option<Style>,  // Sr
    pub typ: Option<Style>,   // St
    pub range: Option<Style>, // Sl
}
field_accessors!(
    SELinuxContext,
    colon: Option<Style>,
    user: Option<Style>,
    role: Option<Style>,
    typ: Option<Style>,
    range: Option<Style>
);

#[rustfmt::skip]
#[derive(Clone, Eq, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SecurityContext {
    pub none:    Option<Style>, // Sn
    pub selinux: Option<SELinuxContext>,
}
field_accessors!(
    SecurityContext,
    none: Option<Style>,
    selinux: Option<SELinuxContext>
);

impl Default for SecurityContext {
    fn default() -> Self {
        SecurityContext {
            none: Some(Style::default()),
            selinux: Some(SELinuxContext {
                colon: Some(Style::default().dimmed()),
                user: Some(Blue.normal()),
                role: Some(Green.normal()),
                typ: Some(Yellow.normal()),
                range: Some(Cyan.normal()),
            }),
        }
    }
}

/// Drawing styles based on the type of file (video, image, compressed, etc)
#[rustfmt::skip]
#[derive(Clone, Copy, Debug, Eq, Default, PartialEq, Serialize, Deserialize)]
pub struct FileType {
    pub image: Option<Style>,       // im - image file
    pub video: Option<Style>,       // vi - video file
    pub music: Option<Style>,       // mu - lossy music
    pub lossless: Option<Style>,    // lo - lossless music
    pub crypto: Option<Style>,      // cr - related to cryptography
    pub document: Option<Style>,    // do - document file
    pub compressed: Option<Style>,  // co - compressed file
    pub temp: Option<Style>,        // tm - temporary file
    pub compiled: Option<Style>,    // cm - compilation artifact
    pub build: Option<Style>,       // bu - file that is used to build a project
    pub source: Option<Style>,      // sc - source code
    pub data: Option<Style>,        // dt - data file
}

#[rustfmt::skip]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Tags {
    pub none: Option<Style>,
    pub grey: Option<Style>,
    pub green: Option<Style>,
    pub purple: Option<Style>,
    pub blue: Option<Style>,
    pub yellow: Option<Style>,
    pub red: Option<Style>,
    pub orange: Option<Style>,
}
field_accessors!(
    Tags,
    none: Option<Style>,
    grey: Option<Style>,
    green: Option<Style>,
    purple: Option<Style>,
    blue: Option<Style>,
    yellow: Option<Style>,
    red: Option<Style>,
    orange: Option<Style>
);

impl Default for Tags {
    fn default() -> Self {
        Tags {
            none: Some(Style::default()),
            grey: Some(Style::from(Black).on(Fixed(248))),
            green: Some(Style::from(Black).on(Fixed(114))),
            purple: Some(Style::from(Black).on(Fixed(177))),
            blue: Some(Style::from(Black).on(Fixed(75))),
            yellow: Some(Style::from(Black).on(Fixed(227))),
            red: Some(Style::from(Black).on(Fixed(9))),
            orange: Some(Style::from(Black).on(Fixed(208))),
        }
    }
}

impl UiStyles {
    /// Creates an uncoloured, plain `UiStyles` instance where all styling defaults to `Style::default()`.
    ///
    /// # Examples
    /// ```
    /// use lez::theme::UiStyles;
    ///
    /// let plain = UiStyles::plain();
    /// assert_eq!(plain.colourful, Some(false));
    /// ```
    #[must_use]
    pub fn plain() -> Self {
        Self {
            colourful: Some(false),

            #[rustfmt::skip]
            filekinds: Some(FileKinds {
            normal: Some(Style::default()),
            directory: Some(Style::default()),
            symlink: Some(LinkStyle::AnsiStyle(Style::default())),
            pipe: Some(Style::default()),
            block_device: Some(Style::default()),
            char_device: Some(Style::default()),
            socket: Some(Style::default()),
            special: Some(Style::default()),
            executable: Some(Style::default()),
            mount_point: Some(Style::default()),
            btrfs_subvol: Some(Style::default()),
            }),

            #[rustfmt::skip]
            perms: Some(Permissions {
                user_read:           Some(Style::default()),
                user_write:          Some(Style::default()),
                user_execute_file:   Some(Style::default()),
                user_execute_other:  Some(Style::default()),

                group_read:          Some(Style::default()),
                group_write:         Some(Style::default()),
                group_execute:       Some(Style::default()),

                other_read:          Some(Style::default()),
                other_write:         Some(Style::default()),
                other_execute:       Some(Style::default()),

                special_user_file:   Some(Style::default()),
                special_other:       Some(Style::default()),

                attribute:           Some(Style::default()),
            }),

            size: Some(Size::default()),

            #[rustfmt::skip]
            users:Some(Users {
                user_you:                       Some(Style::default()),
                user_other:                     Some(Style::default()),
                user_root:                      Some(Style::default()),
                group_yours:                    Some(Style::default()),
                group_other:                    Some(Style::default()),
                group_root:                     Some(Style::default()),
            }),

            #[rustfmt::skip]
            links: Some(Links {
                normal:          Some(Style::default()),
                multi_link_file: Some(Style::default()),
            }),

            #[rustfmt::skip]
            git: Some(Git {
                new:                 Some(Style::default()),
                modified:            Some(Style::default()),
                deleted:             Some(Style::default()),
                renamed:             Some(Style::default()),
                typechange:          Some(Style::default()),
                ignored:             Some(Style::default()),
                conflicted:          Some(Style::default()),
                not_modified:        Some(Style::default()),
                new_glyph:           None,
                modified_glyph:      None,
                deleted_glyph:       None,
                renamed_glyph:       None,
                typechange_glyph:    None,
                ignored_glyph:       None,
                conflicted_glyph:    None,
                not_modified_glyph:  None,
            }),

            git_repo: Some(GitRepo {
                branch_main: Some(Style::default()),
                branch_other: Some(Style::default()),
                git_clean: Some(Style::default()),
                git_dirty: Some(Style::default()),
                branch_worktree: Some(Style::default()),
                git_clean_glyph: None,
                git_dirty_glyph: None,
            }),

            security_context: Some(SecurityContext {
                none: Some(Style::default()),
                #[rustfmt::skip]
                selinux: Some(SELinuxContext {
                    colon: Some(Style::default()),
                    user:  Some(Style::default()),
                    role:  Some(Style::default()),
                    typ:   Some(Style::default()),
                    range: Some(Style::default()),
                }),
            }),

            #[rustfmt::skip]
            file_type: Some(FileType {
                image:      Some(Style::default()),
                video:      Some(Style::default()),
                music:      Some(Style::default()),
                lossless:   Some(Style::default()),
                crypto:     Some(Style::default()),
                document:   Some(Style::default()),
                compressed: Some(Style::default()),
                temp:       Some(Style::default()),
                compiled:   Some(Style::default()),
                build:      Some(Style::default()),
                source:     Some(Style::default()), // Need to discuss color
                data:       Some(Style::default()),
            }),

            #[rustfmt::skip]
            tags: Some(Tags {
                none:   Some(Style::default()),
                grey:   Some(Style::default()),
                green:  Some(Style::default()),
                purple: Some(Style::default()),
                blue:   Some(Style::default()),
                yellow: Some(Style::default()),
                red:    Some(Style::default()),
                orange: Some(Style::default()),
            }),

            punctuation: Some(Style::default()),
            date: Some(Style::default()),
            inode: Some(Style::default()),
            blocks: Some(Style::default()),
            octal: Some(Style::default()),
            flags: Some(Style::default()),
            header: Some(Style::default()),
            hidden_warning: Some(Style::default()),
            quote: Some(Style::default()),

            symlink_path: Some(Style::default()),
            control_char: Some(Style::default()),
            broken_symlink: Some(Style::default()),
            capability: Some(Style::default()),
            multi_hardlink: Some(Style::default()),
            setuid: None,
            setgid: None,
            sticky_other_writable: None,
            other_writable: None,
            sticky: None,
            broken_path_overlay: Some(Style::default()),
            missing_target: None,

            filenames: None,
            extensions: None,
            directorynames: None,
            mimetypes: None,
        }
    }

    /// Creates a version of these styles with every colour removed while
    /// preserving themed icon and Git glyphs, so custom icons and glyphs keep
    /// rendering when colours are disabled.
    #[must_use]
    pub fn plain_colors(mut self) -> Self {
        let mut entries = Vec::new();
        if let Some(map) = self.filenames.as_mut() {
            entries.extend(map.values_mut());
        }
        if let Some(map) = self.extensions.as_mut() {
            entries.extend(map.values_mut());
        }
        if let Some(map) = self.directorynames.as_mut() {
            entries.extend(map.values_mut());
        }
        if let Some(map) = self.mimetypes.as_mut() {
            entries.extend(map.values_mut());
        }
        for entry in entries {
            entry.filename = Some(Style::default());
            if let Some(icon) = entry.icon.as_mut() {
                icon.style = Some(Style::default());
            }
        }

        let mut git = self.git;
        if let Some(g) = git.as_mut() {
            g.new = Some(Style::default());
            g.modified = Some(Style::default());
            g.deleted = Some(Style::default());
            g.renamed = Some(Style::default());
            g.typechange = Some(Style::default());
            g.ignored = Some(Style::default());
            g.conflicted = Some(Style::default());
            g.not_modified = Some(Style::default());
        }

        let mut git_repo = self.git_repo;
        if let Some(r) = git_repo.as_mut() {
            r.branch_main = Some(Style::default());
            r.branch_other = Some(Style::default());
            r.git_clean = Some(Style::default());
            r.git_dirty = Some(Style::default());
            r.branch_worktree = Some(Style::default());
        }

        UiStyles {
            filenames: self.filenames,
            extensions: self.extensions,
            directorynames: self.directorynames,
            mimetypes: self.mimetypes,
            git,
            git_repo,
            ..UiStyles::plain()
        }
    }
}

impl UiStyles {
    /// Sets a value on this set of colours using one of the keys understood
    /// by the `LS_COLORS` environment variable. Invalid keys set nothing, but
    /// return false.
    #[rustfmt::skip]
    pub fn set_ls(&mut self, pair: &Pair<'_>) -> bool {
        match pair.key {
            "di" => self.filekinds().directory    = Some(pair.to_style()),  // DIR
            "ex" => self.filekinds().executable   = Some(pair.to_style()),  // EXEC
            "fi" => self.filekinds().normal       = Some(pair.to_style()),  // FILE
            "pi" => self.filekinds().pipe         = Some(pair.to_style()),  // FIFO
            "so" => self.filekinds().socket       = Some(pair.to_style()),  // SOCK
            "bd" => self.filekinds().block_device = Some(pair.to_style()),  // BLK
            "cd" => self.filekinds().char_device  = Some(pair.to_style()),  // CHR
            "ln" => {
                let fk = self.filekinds();
                if is_target_str(pair.value) {
                    let parsed = pair.to_style();
                    let existing = fk.symlink.unwrap_or_default().style();
                    let merged = merge_target_styles(existing, parsed);
                    fk.symlink = Some(LinkStyle::Target(merged));
                } else {
                    fk.symlink = Some(LinkStyle::AnsiStyle(pair.to_style()));
                } // LINK
            }
            "or" => self.broken_symlink         = Some(pair.to_style()),  // ORPHAN
            "mi" => self.missing_target         = pair.to_optional_style(),  // MISSING
            "ca" => self.capability             = pair.to_optional_style(),  // CAPABILITY
            "mh" => self.multi_hardlink         = pair.to_optional_style(),  // MULTIHARDLINK
             _   => return false,
             // Codes handled exclusively from LS_COLORS via `set_ls_only`
             // because `su`/`tw` already map to permissions column codes in LEZ_COLORS.
        }
        true
    }

    /// Sets `LS_COLORS`-only security indicator keys that must not collide with
    /// `LEZ_COLORS` permission column codes (`su` = `perms.special_user_file`,
    /// `tw` = `perms.other_write`).
    #[rustfmt::skip]
    pub fn set_ls_only(&mut self, pair: &Pair<'_>) -> bool {
        match pair.key {
            "su" => self.setuid                = pair.to_optional_style(),  // SETUID
            "sg" => self.setgid                = pair.to_optional_style(),  // SETGID
            "tw" => self.sticky_other_writable = pair.to_optional_style(),  // STICKY_OTHER_WRITABLE
            "ow" => self.other_writable        = pair.to_optional_style(),  // OTHER_WRITABLE
            "st" => self.sticky                = pair.to_optional_style(),  // STICKY
            _    => return false,
        }
        true
    }

    /// Sets a value on this set of colours using one of the keys understood
    /// by the `EZA_COLORS` environment variable. Invalid keys set nothing,
    /// but return false. This doesn’t take the `LS_COLORS` keys into account,
    /// so `set_ls` should have been run first.
    #[rustfmt::skip]
    pub fn set_exa(&mut self, pair: &Pair<'_>) -> bool {
        match pair.key {
            "ur" => self.perms().user_read                = Some(pair.to_style()),
            "uw" => self.perms().user_write               = Some(pair.to_style()),
            "ux" => self.perms().user_execute_file        = Some(pair.to_style()),
            "ue" => self.perms().user_execute_other       = Some(pair.to_style()),
            "gr" => self.perms().group_read               = Some(pair.to_style()),
            "gw" => self.perms().group_write              = Some(pair.to_style()),
            "gx" => self.perms().group_execute            = Some(pair.to_style()),
            "tr" => self.perms().other_read               = Some(pair.to_style()),
            "tw" => self.perms().other_write              = Some(pair.to_style()),
            "tx" => self.perms().other_execute            = Some(pair.to_style()),
            "su" => self.perms().special_user_file        = Some(pair.to_style()),
            "sf" => self.perms().special_other            = Some(pair.to_style()),
            "xa" => self.perms().attribute                = Some(pair.to_style()),

            "sn" => self.set_number_style(pair.to_style()),
            "sb" => self.set_unit_style(pair.to_style()),
            "nb" => self.size().number_byte               = Some(pair.to_style()),
            "nk" => self.size().number_kilo               = Some(pair.to_style()),
            "nm" => self.size().number_mega               = Some(pair.to_style()),
            "ng" => self.size().number_giga               = Some(pair.to_style()),
            "nt" => self.size().number_huge               = Some(pair.to_style()),
            "ub" => self.size().unit_byte                 = Some(pair.to_style()),
            "uk" => self.size().unit_kilo                 = Some(pair.to_style()),
            "um" => self.size().unit_mega                 = Some(pair.to_style()),
            "ug" => self.size().unit_giga                 = Some(pair.to_style()),
            "ut" => self.size().unit_huge                 = Some(pair.to_style()),
            "df" => self.size().major                     = Some(pair.to_style()),
            "ds" => self.size().minor                     = Some(pair.to_style()),

            "uu" => self.users().user_you                 = Some(pair.to_style()),
            "un" => self.users().user_other               = Some(pair.to_style()),
            "uR" => self.users().user_root                = Some(pair.to_style()),
            "gu" => self.users().group_yours              = Some(pair.to_style()),
            "gn" => self.users().group_other              = Some(pair.to_style()),
            "gR" => self.users().group_root               = Some(pair.to_style()),

            "lc" => self.links().normal                   = Some(pair.to_style()),
            "lm" => self.links().multi_link_file          = Some(pair.to_style()),

            "ga" => self.git().new                        = Some(pair.to_style()),
            "gm" => self.git().modified                   = Some(pair.to_style()),
            "gd" => self.git().deleted                    = Some(pair.to_style()),
            "gv" => self.git().renamed                    = Some(pair.to_style()),
            "gt" => self.git().typechange                 = Some(pair.to_style()),
            "gi" => self.git().ignored                    = Some(pair.to_style()),
            "gc" => self.git().conflicted                 = Some(pair.to_style()),

            "Gm" => self.git_repo().branch_main           = Some(pair.to_style()),
            "Go" => self.git_repo().branch_other          = Some(pair.to_style()),
            "Gc" => self.git_repo().git_clean             = Some(pair.to_style()),
            "Gd" => self.git_repo().git_dirty             = Some(pair.to_style()),
            "Gw" => self.git_repo().branch_worktree       = Some(pair.to_style()),
            "xx" => self.punctuation                     = Some(pair.to_style()),
            "da" => self.date                            = Some(pair.to_style()),
            "in" => self.inode                           = Some(pair.to_style()),
            "bl" => self.blocks                          = Some(pair.to_style()),
            "hd" => self.header                          = Some(pair.to_style()),
            "oc" => self.octal                           = Some(pair.to_style()),
            "hw" => self.hidden_warning                  = Some(pair.to_style()),
            "ff" => self.flags                           = Some(pair.to_style()),
            "qu" => self.quote                           = Some(pair.to_style()),
            "lp" => self.symlink_path                    = Some(pair.to_style()),
            "cc" => self.control_char                    = Some(pair.to_style()),
            "bO" => self.broken_path_overlay             = Some(pair.to_style()),

            "mp" => self.filekinds().mount_point          = Some(pair.to_style()),
            "sv" => self.filekinds().btrfs_subvol        = Some(pair.to_style()),
            "sp" => self.filekinds().special              = Some(pair.to_style()),  // Catch-all for unrecognized file kind

            "im" => self.file_type().image                = Some(pair.to_style()),
            "vi" => self.file_type().video                = Some(pair.to_style()),
            "mu" => self.file_type().music                = Some(pair.to_style()),
            "lo" => self.file_type().lossless             = Some(pair.to_style()),
            "cr" => self.file_type().crypto               = Some(pair.to_style()),
            "do" => self.file_type().document             = Some(pair.to_style()),
            "co" => self.file_type().compressed           = Some(pair.to_style()),
            "tm" => self.file_type().temp                 = Some(pair.to_style()),
            "cm" => self.file_type().compiled             = Some(pair.to_style()),
            "bu" => self.file_type().build                = Some(pair.to_style()),
            "sc" => self.file_type().source               = Some(pair.to_style()),
            "dt" => self.file_type().data                 = Some(pair.to_style()),

            "Sn" => self.security_context().none          = Some(pair.to_style()),
            "Su" => self.security_context().selinux().user  = Some(pair.to_style()),
            "Sr" => self.security_context().selinux().role  = Some(pair.to_style()),
            "St" => self.security_context().selinux().typ   = Some(pair.to_style()),
            "Sl" => self.security_context().selinux().range = Some(pair.to_style()),

            "Tn" => self.tags().none                      = Some(pair.to_style()),
            "Tg" => self.tags().grey                      = Some(pair.to_style()),
            "Te" => self.tags().green                     = Some(pair.to_style()),
            "Tp" => self.tags().purple                    = Some(pair.to_style()),
            "Tb" => self.tags().blue                      = Some(pair.to_style()),
            "Ty" => self.tags().yellow                    = Some(pair.to_style()),
            "Tr" => self.tags().red                       = Some(pair.to_style()),
            "To" => self.tags().orange                    = Some(pair.to_style()),

             _   => return false,
        }

        true
    }

    pub fn set_number_style(&mut self, style: Style) {
        self.size().number_byte = Some(style);
        self.size().number_kilo = Some(style);
        self.size().number_mega = Some(style);
        self.size().number_giga = Some(style);
        self.size().number_huge = Some(style);
    }

    pub fn set_unit_style(&mut self, style: Style) {
        self.size().unit_byte = Some(style);
        self.size().unit_kilo = Some(style);
        self.size().unit_mega = Some(style);
        self.size().unit_giga = Some(style);
        self.size().unit_huge = Some(style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::lsc::Pair;
    use nu_ansi_term::Color::Purple;

    #[test]
    fn test_set_exa_gw_short_code() {
        let mut styles = UiStyles::default();
        let pair = Pair {
            key: "Gw",
            value: "35;4",
        };
        assert!(styles.set_exa(&pair));
        assert_eq!(styles.git_repo().branch_worktree, Some(Purple.underline()));
    }
}
