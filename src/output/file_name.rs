// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use nu_ansi_term::{AnsiString as ANSIString, Style};
use path_clean;
use unicode_width::UnicodeWidthStr;

use crate::fs::feature::xattr::display_tags;
use crate::fs::fields::TagColor;
use crate::fs::{EmptyDirProbe, File, FileTarget};
use crate::output::cell::TextCellContents;
use crate::output::escape;
use crate::output::icons::{icon_for_file, iconify_style};
use crate::output::render::FiletypeColours;
use crate::theme::{FileNameStyle, LinkStyle as LinkColouring};

/// Basically a file name factory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Whether to append file class characters to file names.
    pub classify: Classify,

    /// Whether to prepend icon characters before file names.
    pub show_icons: ShowIcons,

    /// How to display file names with spaces (with or without quotes).
    pub quote_style: QuoteStyle,

    /// Whether to make file names hyperlinks.
    pub embed_hyperlinks: EmbedHyperlinks,

    /// Whether to display files with their absolute path.
    pub absolute: Absolute,

    /// Whether to abbreviate Nix store hashes in file names and paths.
    pub short_nix: bool,

    /// Whether to show symlink targets (the `-> ...`).
    pub show_symlink_targets: ShowSymlinkTargets,

    /// Whether we are in a console or redirecting the output
    pub is_a_tty: bool,

    /// Policy controlling whether an empty directory is probed so it can get a
    /// different glyph or theme override from a populated one.
    ///
    /// Answering that question costs a `stat` for every directory listed, and
    /// a read of its contents when the link count does not settle it. Controlled
    /// via `--probe-empty-dirs`, `LEZ_PROBE_EMPTY_DIRS`, `[icons]` config keys,
    /// and legacy `LEZ_NO_EMPTY_DIR_ICON`.
    pub empty_dir_probe: EmptyDirProbe,

    /// Active WSL distribution name from `WSL_DISTRO_NAME`, if any, used for
    /// formatting clickable OSC 8 hyperlinks under WSL.
    pub wsl_distro: Option<String>,

    /// Parsed uppercase Windows executable extensions from `PATHEXT`, if set.
    /// When `None`, Windows executable detection uses `.COM;.EXE;.BAT;.CMD`.
    pub pathext: Option<HashSet<String>>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Auto,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: false,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        }
    }
}

/// How many characters of a Nix store hash to keep when `--short-nix`
/// abbreviates it. Eight is enough to stay recognisable and unambiguous at
/// a glance, like a short git commit id.
const SHORT_NIX_HASH_LENGTH: usize = 8;

/// Whether this byte belongs to Nix’s base32 alphabet, which deliberately
/// omits `e`, `o`, `t`, and `u` to avoid accidentally spelling words.
const fn is_nix_base32(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'd' | b'f'..=b'n' | b'p'..=b's' | b'v'..=b'z')
}

/// If `component` starts with a Nix store hash — exactly 32 characters of
/// Nix base32 followed by a dash — return the hash and the rest.
fn split_nix_hash(component: &str) -> Option<(&str, &str)> {
    let (hash, rest) = component.split_at_checked(32)?;
    if rest.starts_with('-') && hash.bytes().all(is_nix_base32) {
        Some((hash, rest))
    } else {
        None
    }
}

/// One piece of a display name: either an abbreviated Nix store hash, to be
/// painted dim, or ordinary text painted in the file’s usual style.
#[derive(Debug, PartialEq, Eq)]
enum NameSegment {
    Hash(String),
    Text(String),
}

/// The separator a path ends in as it is written, as `dir/` does, if any.
fn trailing_separator(path: &OsStr) -> Option<char> {
    path.as_encoded_bytes()
        .last()
        .map(|&byte| char::from(byte))
        .filter(|&last| std::path::is_separator(last))
}

/// Whether a separator has to be written between `parent` and a name after
/// it.
///
/// Not where the parent ends in one already, as the root of a drive does:
/// `C:\` and `Program Files` are `C:\Program Files`, which used to be printed
/// with two. Nor after a drive alone: `C:` and `notes.txt` are `C:notes.txt`,
/// a file in that drive's current directory, and a separator would name one
/// in its root. `Path::join` knows both, so it is asked what it would add.
fn needs_separator(parent: &Path) -> bool {
    parent.join("x").as_os_str().len() > parent.as_os_str().len() + 1
}

/// Split a display name (which may be a whole path) into segments, replacing
/// every path component’s leading Nix store hash with its abbreviation.
fn shorten_nix_segments(name: &str) -> Vec<NameSegment> {
    let mut segments = Vec::new();
    let mut text = String::new();

    for (i, component) in name.split('/').enumerate() {
        if i > 0 {
            text.push('/');
        }
        if let Some((hash, rest)) = split_nix_hash(component) {
            if !text.is_empty() {
                segments.push(NameSegment::Text(std::mem::take(&mut text)));
            }
            segments.push(NameSegment::Hash(format!(
                "{}…",
                &hash[..SHORT_NIX_HASH_LENGTH]
            )));
            text.push_str(rest);
        } else {
            text.push_str(component);
        }
    }

    if !text.is_empty() {
        segments.push(NameSegment::Text(text));
    }
    segments
}

impl Options {
    /// Whether icons should actually be displayed based on configuration and tty state.
    #[must_use]
    pub fn are_icons_enabled(&self) -> bool {
        match self.show_icons {
            ShowIcons::Always(_) => true,
            ShowIcons::Automatic(_) => self.is_a_tty,
            ShowIcons::Never => false,
        }
    }

    /// Create a new `FileName` that prints the given file’s name, painting it
    /// with the remaining arguments.
    pub fn for_file<'a, 'dir, C>(
        &'a self,
        file: &'a File<'dir>,
        colours: &'a C,
    ) -> FileName<'a, 'dir, C> {
        FileName {
            file,
            colours,
            link_style: LinkStyle::JustFilenames,
            options: self,
            target: if file.is_link() {
                Some(file.link_target())
            } else {
                None
            },
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        }
    }
}

/// When displaying a file name, there needs to be some way to handle broken
/// links, depending on how long the resulting Cell can be.
#[derive(PartialEq, Debug, Copy, Clone)]
enum LinkStyle {
    /// Just display the file names, but colour them differently if they’re
    /// a broken link or can’t be followed.
    JustFilenames,

    /// Display all files in their usual style, but follow each link with an
    /// arrow pointing to their path, colouring the path differently if it’s
    /// a broken link, and doing nothing if it can’t be followed.
    FullLinkPaths,
}

/// Whether to append file class characters to the file names.
#[derive(PartialEq, Eq, Debug, Default, Copy, Clone)]
pub enum Classify {
    /// Just display the file names, without any characters.
    #[default]
    JustFilenames,

    /// Always add a character after the file name depending on what class of
    /// file it is.
    AddFileIndicators,

    // Like previous, but only when output is going to a terminal, not otherwise.
    AutomaticAddFileIndicators,
}

/// Whether to show macOS tags.
#[derive(PartialEq, Debug, Copy, Clone)]
enum Tags {
    Off,
    On,
}

/// When displaying a directory name, there needs to be some way to handle
/// mount details, depending on how long the resulting Cell can be.
#[derive(PartialEq, Debug, Copy, Clone)]
enum MountStyle {
    /// Just display the directory names.
    JustDirectoryNames,

    /// Display mount points as directories and include information about
    /// the filesystem that's mounted there.
    MountInfo,
}

/// Whether and how to show icons.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum ShowIcons {
    /// Display icons next to file names, with the given number of spaces between
    /// the icon and the file name, even when output isn’t going to a terminal.
    Always(u32),

    /// Same as Always, but only when output is going to a terminal, not otherwise.
    Automatic(u32),

    /// Never display them, even when output is going to a terminal.
    Never,
}

/// Whether to embed hyperlinks.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum EmbedHyperlinks {
    /// Never embed hyperlinks, even when output is going to a terminal.
    Never,

    /// Embed hyperlinks automatically, based on the output destination.
    Automatic,

    /// Always embed hyperlinks, even when the output isn't going to a terminal.
    Always,
}

/// Whether to show absolute paths
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum Absolute {
    On,
    Follow,
    Off,
}

/// When to wrap file names in quotes.
#[derive(PartialEq, Eq, Debug, Copy, Clone, Default)]
pub enum QuoteStyle {
    /// Quote every file name, space or not.
    Always,

    /// Quote file names holding anything a shell gives a meaning to (a
    /// space, a quote, `$`, `;`, `*` and the rest GNU `ls` quotes for), in
    /// whichever form a shell reads back as the name on disk: single quotes
    /// by default, double quotes for a name holding an apostrophe and nothing
    /// they would expand, and otherwise single quotes broken out of for each
    /// apostrophe.
    #[default]
    Auto,

    /// Don't ever quote file names.
    Never,
}

impl QuoteStyle {
    /// Whether the given name needs to be quoted under this style.
    #[must_use]
    pub fn quotes_needed(self, name_needs_quotes: bool) -> bool {
        match self {
            Self::Always => true,
            Self::Auto => name_needs_quotes,
            Self::Never => false,
        }
    }
}

/// Whether to show symlink targets.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum ShowSymlinkTargets {
    NoSymlinkTargets,
    ShowSymlinkTargets,
}

/// A **file name** holds all the information necessary to display the name
/// of the given file. This is used in all of the views.
pub struct FileName<'a, 'dir, C> {
    /// A reference to the file that we’re getting the name of.
    file: &'a File<'dir>,

    /// The colours used to paint the file name and its surrounding text.
    colours: &'a C,

    /// The file that this file points to if it’s a link.
    target: Option<FileTarget<'dir>>, // todo: remove?

    /// How to handle displaying links.
    link_style: LinkStyle,

    pub options: &'a Options,

    /// How to handle displaying a mounted filesystem.
    mount_style: MountStyle,

    tags: Tags,
}

impl<C> FileName<'_, '_, C> {
    /// Sets the flag on this file name to display link targets with an
    /// arrow followed by their path.
    #[must_use]
    pub fn with_link_paths(mut self) -> Self {
        if !self.file.deref_links {
            self.link_style = LinkStyle::FullLinkPaths;
        }
        self
    }

    /// Sets the flag on this file name to display link targets with an
    /// arrow followed by their path if configured to do so.
    #[must_use]
    pub fn use_symlink_targets(self) -> Self {
        if self.options.show_symlink_targets == ShowSymlinkTargets::ShowSymlinkTargets {
            self.with_link_paths()
        } else {
            self
        }
    }

    /// Sets the flag on this file name to display mounted filesystem
    ///details.
    #[must_use]
    pub fn with_mount_details(mut self, enable: bool) -> Self {
        self.mount_style = if enable {
            MountStyle::MountInfo
        } else {
            MountStyle::JustDirectoryNames
        };
        self
    }

    /// Sets the flag on this file name to display macOS tags.
    #[must_use]
    pub fn with_tags(mut self, enable: bool) -> Self {
        self.tags = if enable { Tags::On } else { Tags::Off };
        self
    }
}

/// Which rule gave a name its colour, for `--explain`. Each is one branch of
/// [`FileName::name_colour`], which the listing's own colouring runs too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourRule {
    /// Colours are off.
    Plain,
    /// An entry of the theme file, or a glob from `LEZ_COLORS` laid over it.
    ThemeEntry,
    /// A link whose target is missing, listed without its target (`or`).
    BrokenLink,
    /// A glob from the colour variables, or a built-in file type that
    /// cannot be an executable's.
    FileStyle,
    /// A file with capabilities (`ca`).
    Capability,
    /// A setuid regular file (`LS_COLORS` `su`).
    Setuid,
    /// A setgid regular file (`LS_COLORS` `sg`).
    Setgid,
    /// An executable file (`ex`).
    Executable,
    /// A file with more than one hard link (`mh`).
    MultiHardlink,
    /// A regular file none of the above took: a built-in file type, or `fi`.
    RegularFile,
    /// A sticky and other-writable directory (`LS_COLORS` `tw`).
    StickyOtherWritable,
    /// An other-writable directory (`LS_COLORS` `ow`).
    OtherWritable,
    /// A sticky directory (`LS_COLORS` `st`).
    Sticky,
    MountPoint,
    BtrfsSubvolume,
    Directory,
    Symlink,
    /// `ln=target`: the colour of the file at the end of the link's chain.
    LinkTarget,
    /// `ln=target` on a link whose chain ends nowhere (`or`).
    BrokenLinkTarget,
    Pipe,
    BlockDevice,
    CharDevice,
    Socket,
    Special,
}

impl<C: Colours> FileName<'_, '_, C> {
    /// Paints the name of the file using the colours, resulting in a vector
    /// of coloured cells that can be printed to the terminal.
    ///
    /// This method returns some `TextCellContents`, rather than a `TextCell`,
    /// because for the last cell in a table, it doesn’t need to have its
    /// width calculated.
    #[must_use]
    pub fn paint(&self) -> TextCellContents {
        let mut bits = Vec::with_capacity(6);
        let (icon_override, filename_style_override) = match self.colours.style_override(self.file)
        {
            Some(FileNameStyle { icon, filename }) => (icon, filename),
            None => (None, None),
        };

        let spaces_count_opt = match self.options.show_icons {
            ShowIcons::Always(spaces_count) => Some(spaces_count),
            ShowIcons::Automatic(spaces_count) if self.options.is_a_tty => Some(spaces_count),
            _ => None,
        };

        let should_add_classify_char = match self.options.classify {
            Classify::AddFileIndicators => true,
            Classify::AutomaticAddFileIndicators if self.options.is_a_tty => true,
            _ => false,
        };

        // A theme's colour for the name is the icon's too, unless the theme
        // gives the icon one of its own.
        let file_style = filename_style_override.unwrap_or_else(|| self.style());

        if let Some(spaces_count) = spaces_count_opt {
            let (style, icon) = match icon_override {
                Some(icon_override) => (
                    if let Some(style_override) = icon_override.style {
                        style_override
                    } else {
                        iconify_style(file_style)
                    },
                    icon_override.glyph.unwrap_or_else(|| {
                        icon_for_file(self.file, &self.options.empty_dir_probe).to_string()
                    }),
                ),
                None => (
                    iconify_style(file_style),
                    icon_for_file(self.file, &self.options.empty_dir_probe).to_string(),
                ),
            };

            bits.push(style.paint(icon));
            bits.push(style.paint(" ".repeat(spaces_count as usize)));
        }

        let should_embed_hyperlink = match self.options.embed_hyperlinks {
            EmbedHyperlinks::Never => false,
            EmbedHyperlinks::Automatic => self.options.is_a_tty,
            EmbedHyperlinks::Always => true,
        };
        let hyperlink_start_tag = should_embed_hyperlink
            .then(|| self.file.absolute_path())
            .flatten()
            .and_then(|p| p.as_os_str().to_str())
            .map(|p| {
                escape::get_hyperlink_start_tag_with_distro(p, self.options.wsl_distro.as_deref())
            });

        if let Some(start_tag) = hyperlink_start_tag.as_ref() {
            bits.push(ANSIString::from(start_tag.clone()));
        }

        let parent = if self.file.parent_dir.is_none() && self.options.absolute == Absolute::Off {
            self.file.path.parent()
        } else {
            None
        };

        let display_name = self.display_name();

        self.append_path_and_name_bits(
            &mut bits,
            parent,
            &display_name,
            file_style,
            self.options.quote_style,
        );

        if hyperlink_start_tag.is_some() {
            bits.push(ANSIString::from(escape::HYPERLINK_CLOSING));
        }

        if let (LinkStyle::FullLinkPaths, Some(target)) = (self.link_style, self.target.as_ref()) {
            match target {
                FileTarget::Ok(target) => {
                    bits.push(Style::default().paint(" "));
                    bits.push(self.colours.normal_arrow().paint("->"));
                    bits.push(Style::default().paint(" "));

                    let target_style = self.resolve_file_style(target);
                    // A device node is painted as one unit, parent directory
                    // included, so `/dev/null` reads as a device rather than a
                    // directory-coloured `/dev/` followed by the node name.
                    let (target_parent, target_display_name) =
                        if target.is_char_device() || target.is_block_device() {
                            (None, target.path.as_os_str().to_owned())
                        } else {
                            (target.path.parent(), Self::link_text_name(target))
                        };

                    self.append_path_and_name_bits(
                        &mut bits,
                        target_parent,
                        &target_display_name,
                        target_style,
                        self.options.quote_style,
                    );

                    // A target written with a trailing slash, or `/` itself,
                    // already shows it is a directory.
                    if should_add_classify_char
                        && let Some(class) = Self::classify_char(target)
                        && !(class == "/" && trailing_separator(&target_display_name).is_some())
                    {
                        bits.push(self.colours.classify_char().paint(class));
                    }
                }

                FileTarget::Broken(broken_path) => {
                    bits.push(Style::default().paint(" "));
                    bits.push(self.colours.broken_symlink().paint("->"));
                    bits.push(Style::default().paint(" "));

                    escape::escape_with_quote_style(
                        broken_path,
                        &mut bits,
                        self.colours.broken_filename(),
                        self.colours.broken_control_char(),
                        self.colours.quote(),
                        self.options.quote_style,
                    );
                }

                FileTarget::Err(_) => {
                    // Do nothing — the error gets displayed on the next line
                }
            }
        } else if should_add_classify_char && let Some(class) = Self::classify_char(self.file) {
            bits.push(self.colours.classify_char().paint(class));
        }

        if self.mount_style == MountStyle::MountInfo
            && let Some(mount_details) = self.file.mount_point_info()
        {
            // This is a filesystem mounted on the directory, output its details
            bits.push(Style::default().paint(" ["));
            bits.push(Style::default().paint(mount_details.source.clone()));
            if !mount_details.dest.as_os_str().is_empty()
                && mount_details.dest.as_path() != Path::new("/")
            {
                bits.push(Style::default().paint(" on "));
                bits.push(Style::default().paint(mount_details.dest.display().to_string()));
            }
            bits.push(Style::default().paint(" ("));
            bits.push(Style::default().paint(mount_details.fstype.clone()));
            bits.push(Style::default().paint(")]"));
        }

        if self.tags == Tags::On {
            self.file.extended_attributes().iter().for_each(|attr| {
                if let Some(tags) = display_tags(attr) {
                    for tag in &tags {
                        let color = tag.color.as_ref().unwrap_or(&TagColor::None);
                        bits.push(Style::default().paint(" "));
                        bits.push(self.colours.tag(color).paint(tag.name.clone()));
                    }
                }
            });
        }

        bits.into()
    }

    /// Appends the parent path components and file name to the bits vector,
    /// escaping control characters and wrapping the entire composite path
    /// in a single set of quotes if required.
    fn append_path_and_name_bits<'unused>(
        &self,
        bits: &mut Vec<ANSIString<'unused>>,
        parent_opt: Option<&Path>,
        display_name: &OsStr,
        file_style: Style,
        quote_style: QuoteStyle,
    ) {
        let separator = std::path::MAIN_SEPARATOR.to_string();

        // A path or a name is kept as the filesystem has it: one that is
        // not UTF-8 is escaped byte for byte further down, where its lossy
        // form would have lost the bytes. A Nix store path is ASCII, so
        // only what is UTF-8 is looked at for a hash to shorten.
        //
        // Beside the parent goes whether a separator follows it. None
        // follows the root, which is one, or a parent that ends in one.
        let parent_info = if let Some(parent) = parent_opt {
            let coconut = parent.components().count();
            if coconut == 1 && parent.has_root() {
                Some((OsString::from(&separator), false))
            } else if coconut >= 1 {
                let shortened = parent
                    .to_str()
                    .filter(|_| self.options.short_nix)
                    .map(|parent| {
                        shorten_nix_segments(parent)
                            .into_iter()
                            .map(|segment| match segment {
                                NameSegment::Hash(s) | NameSegment::Text(s) => s,
                            })
                            .collect::<String>()
                    });
                Some((
                    shortened.map_or_else(|| parent.as_os_str().to_owned(), OsString::from),
                    needs_separator(parent),
                ))
            } else {
                None
            }
        } else {
            None
        };

        let mut full_path_for_quoting = OsString::new();
        if let Some((parent, separated)) = &parent_info {
            full_path_for_quoting.push(parent);
            if *separated {
                full_path_for_quoting.push(&separator);
            }
        }
        full_path_for_quoting.push(display_name);

        let quoting = escape::Quoting::for_name(&full_path_for_quoting, quote_style);

        if let Some(opening) = quoting.opening_bit(self.colours.quote()) {
            bits.push(opening);
        }

        if let Some((parent, separated)) = parent_info {
            escape::escape_inner_name(
                &parent,
                bits,
                self.colours.symlink_path(),
                self.colours.control_char(),
                quoting,
            );
            if separated {
                bits.push(self.colours.symlink_path().paint(separator));
            }
        }

        if !display_name.is_empty() {
            if self.options.short_nix
                && let Some(display_name) = display_name.to_str()
            {
                for segment in shorten_nix_segments(display_name) {
                    match segment {
                        NameSegment::Hash(hash) => {
                            bits.push(self.colours.nix_hash().paint(hash));
                        }
                        NameSegment::Text(text) => escape::escape_inner_chars(
                            &text,
                            bits,
                            file_style,
                            self.colours.control_char(),
                            quoting,
                        ),
                    }
                }
            } else {
                escape::escape_inner_name(
                    display_name,
                    bits,
                    file_style,
                    self.colours.control_char(),
                    quoting,
                );
            }
        }

        if let Some(closing) = quoting.closing_bit(self.colours.quote()) {
            bits.push(closing);
        }
    }

    /// The name of a symlink target as the link spells it. `File::name`
    /// drops a trailing slash (`ln -s dir/ link`), which is put back here.
    fn link_text_name(target: &File<'_>) -> OsString {
        let mut name = target.name_os().to_owned();
        let text = target.path.as_os_str();
        if text.len() > 1
            && let Some(separator) = trailing_separator(text)
        {
            name.push(separator.to_string());
        }
        name
    }

    /// The character to be displayed after a file when classifying is on, if
    /// the file’s type has one associated with it. With `--dereference`, a
    /// link is classified by the file at the end of its chain.
    #[cfg(unix)]
    pub(crate) fn classify_char(file: &File<'_>) -> Option<&'static str> {
        if let Some(end) = file.dereferenced() {
            return Self::classify_char(end);
        }
        if file.is_executable_file() {
            Some("*")
        } else if file.is_directory() {
            Some("/")
        } else if file.is_pipe() {
            Some("|")
        } else if file.is_link() {
            Some("@")
        } else if file.is_socket() {
            Some("=")
        } else {
            None
        }
    }

    #[cfg(windows)]
    pub(crate) fn classify_char(file: &File<'_>) -> Option<&'static str> {
        if let Some(end) = file.dereferenced() {
            return Self::classify_char(end);
        }
        if file.is_directory() {
            Some("/")
        } else if file.is_link() {
            Some("@")
        } else {
            None
        }
    }

    /// Returns the string that should be displayed as the file's name.
    fn display_name(&self) -> OsString {
        match self.options.absolute {
            Absolute::On => std::env::current_dir()
                .ok()
                .map(|p| path_clean::clean(p.join(&self.file.path)).into_os_string()),
            // When the row is about the link itself (its target is shown after
            // the arrow, or `--dereference` describes the target in the other
            // columns), resolve the directories leading to it but keep the
            // link's own name rather than replacing it with the target's.
            Absolute::Follow
                if self.file.is_link()
                    && (self.link_style == LinkStyle::FullLinkPaths || self.file.deref_links) =>
            {
                self.file
                    .path_with_resolved_parent()
                    .map(PathBuf::into_os_string)
            }
            Absolute::Follow => self.file.absolute_path().map(|p| p.as_os_str().to_owned()),
            Absolute::Off => None,
        }
        .unwrap_or_else(|| self.file.name_os().to_owned())
    }

    /// Resolves the complete display style for any given file entry,
    /// honoring plain styling, theme overrides, filekind classifications,
    /// and extension rules.
    #[must_use]
    pub fn resolve_file_style(&self, file: &File<'_>) -> Style {
        if self.colours.is_plain() {
            return Style::default();
        }

        if let Some(FileNameStyle {
            filename: Some(style),
            ..
        }) = self.colours.style_override(file)
        {
            return style;
        }

        self.style_for_file(file)
    }

    /// Figures out which colour to paint the filename part of the output,
    /// depending on which “type” of file it appears to be — either from the
    /// class on the filesystem or from its name. (Or the broken link colour,
    /// if there’s nowhere else for that fact to be shown.)
    #[must_use]
    pub fn style(&self) -> Style {
        self.style_with_rule().0
    }

    /// The colour `paint` gives the name, and the rule that chose it, for
    /// `--explain`.
    #[must_use]
    pub fn name_colour(&self) -> (Style, ColourRule) {
        if self.colours.is_plain() {
            return (Style::default(), ColourRule::Plain);
        }
        if let Some(FileNameStyle {
            filename: Some(style),
            ..
        }) = self.colours.style_override(self.file)
        {
            return (style, ColourRule::ThemeEntry);
        }
        self.style_with_rule()
    }

    fn style_with_rule(&self) -> (Style, ColourRule) {
        // Everything below picks between styles that are all the default
        // one here, so the answer is known before any of it runs.
        if self.colours.is_plain() {
            return (Style::default(), ColourRule::Plain);
        }

        if let LinkStyle::JustFilenames = self.link_style
            && let Some(ref target) = self.target
            && target.is_broken()
        {
            return (self.colours.broken_symlink(), ColourRule::BrokenLink);
        }

        self.style_for_file_with_rule(self.file)
    }

    /// Resolves the colour for a single file, without any symlink-target
    /// handling; `ln=target` links recurse into their target through here.
    fn style_for_file(&self, file: &File<'_>) -> Style {
        self.style_for_file_with_rule(file).0
    }

    /// The colour for a single file, and the rule that chose it.
    fn style_for_file_with_rule(&self, file: &File<'_>) -> (Style, ColourRule) {
        use ColourRule as R;

        if file.is_file() {
            #[cfg(unix)]
            if let Some(style) = self.colours.setuid()
                && file.is_setuid()
            {
                return (style, R::Setuid);
            }
            #[cfg(unix)]
            if let Some(style) = self.colours.setgid()
                && file.is_setgid()
            {
                return (style, R::Setgid);
            }
            if let Some(custom) = self.colours.custom_file_style(file) {
                return (custom, R::FileStyle);
            }
            if self.colours.capability().is_some() && file.has_capabilities() {
                return (self.colours.capability().unwrap_or_default(), R::Capability);
            }
            if file.is_executable_file_with_pathext(self.options.pathext.as_ref()) {
                return (self.colours.executable_file(), R::Executable);
            }
            #[cfg(unix)]
            if self.colours.multi_hardlink().is_some() && file.links().multiple {
                return (
                    self.colours.multi_hardlink().unwrap_or_default(),
                    R::MultiHardlink,
                );
            }
            return (self.colours.colour_file(file), R::RegularFile);
        }

        #[cfg(unix)]
        if file.is_directory()
            && (self.colours.sticky_other_writable().is_some()
                || self.colours.other_writable().is_some()
                || self.colours.sticky().is_some())
        {
            let sticky = file.is_sticky();
            let other_writable = file.is_other_writable();
            if sticky
                && other_writable
                && let Some(style) = self.colours.sticky_other_writable()
            {
                return (style, R::StickyOtherWritable);
            }
            if other_writable && let Some(style) = self.colours.other_writable() {
                return (style, R::OtherWritable);
            }
            if sticky && let Some(style) = self.colours.sticky() {
                return (style, R::Sticky);
            }
        }

        #[rustfmt::skip]
        return match file {
            f if f.is_mount_point()      => (self.colours.mount_point(), R::MountPoint),
            f if f.is_btrfs_subvolume()  => (self.colours.btrfs_subvol(), R::BtrfsSubvolume),
            f if f.is_directory()        => (self.colours.directory(), R::Directory),
            f if f.is_link()             => match self.colours.symlink() {
                LinkColouring::AnsiStyle(style) => (style, R::Symlink),
                // ln=target borrows the colour of the file at the end of the
                // chain, keeping the symlink's own style attributes. The first
                // hop, already followed for the `->` column, is reused when it
                // ends the chain; otherwise `f` walks the rest itself.
                LinkColouring::Target(symlink_style) => {
                    let first_hop = std::ptr::eq(f, self.file)
                        .then_some(self.target.as_ref())
                        .flatten();
                    let end = match first_hop {
                        Some(FileTarget::Ok(target)) if !target.is_link() => Some(&**target),
                        Some(FileTarget::Broken(_) | FileTarget::Err(_)) => None,
                        _ => f.chain_end(),
                    };
                    end.map_or_else(
                        || (self.colours.broken_symlink(), R::BrokenLinkTarget),
                        |end| (Self::apply_link_style(self.resolve_file_style(end), &symlink_style), R::LinkTarget),
                    )
                }
            },
            #[cfg(unix)]
            f if f.is_pipe()             => (self.colours.pipe(), R::Pipe),
            #[cfg(unix)]
            f if f.is_block_device()     => (self.colours.block_device(), R::BlockDevice),
            #[cfg(unix)]
            f if f.is_char_device()      => (self.colours.char_device(), R::CharDevice),
            #[cfg(unix)]
            f if f.is_socket()           => (self.colours.socket(), R::Socket),
            _                            => (self.colours.special(), R::Special),
        };
    }

    /// Combines target file's style with explicit symlink styling attributes.
    fn apply_link_style(mut target_style: Style, symlink_style: &Style) -> Style {
        if symlink_style.is_bold {
            target_style.is_bold = true;
        }
        if symlink_style.is_dimmed {
            target_style.is_dimmed = true;
        }
        if symlink_style.is_italic {
            target_style.is_italic = true;
        }
        if symlink_style.is_underline {
            target_style.is_underline = true;
        }
        if symlink_style.is_blink {
            target_style.is_blink = true;
        }
        if symlink_style.is_reverse {
            target_style.is_reverse = true;
        }
        if symlink_style.is_hidden {
            target_style.is_hidden = true;
        }
        if symlink_style.is_strikethrough {
            target_style.is_strikethrough = true;
        }
        if symlink_style.prefix_with_reset {
            target_style.prefix_with_reset = true;
        }
        if let Some(bg) = symlink_style.background {
            target_style.background = Some(bg);
        }
        target_style
    }

    /// For grid's use, to cover the case of hyperlink escape sequences
    #[must_use]
    pub fn bare_utf8_width(&self) -> usize {
        if self.options.short_nix {
            let shortened: String = shorten_nix_segments(&self.file.name)
                .into_iter()
                .map(|segment| match segment {
                    NameSegment::Hash(s) | NameSegment::Text(s) => s,
                })
                .collect();
            UnicodeWidthStr::width(shortened.as_str())
        } else {
            UnicodeWidthStr::width(self.file.name.as_str())
        }
    }
}

/// The set of colours that are needed to paint a file name.
pub trait Colours: FiletypeColours {
    /// The style to paint the path of a symlink’s target, up to but not
    /// including the file’s name.
    fn symlink_path(&self) -> Style;

    /// The style to paint the arrow between a link and its target.
    fn normal_arrow(&self) -> Style;

    /// The style to paint the filenames of broken links in views that don’t
    /// show link targets, and the style to paint the *arrow* between the link
    /// and its target in views that *do* show link targets.
    fn broken_symlink(&self) -> Style;

    /// The style to paint the entire filename of a broken link.
    fn broken_filename(&self) -> Style;

    /// The style to paint a non-displayable control character in a filename.
    fn control_char(&self) -> Style;

    /// The style to paint an abbreviated Nix store hash with `--short-nix`.
    fn nix_hash(&self) -> Style;

    /// The style to paint a non-displayable control character in a filename,
    /// when the filename is being displayed as a broken link target.
    fn broken_control_char(&self) -> Style;

    /// The style to paint quotation marks around filenames with spaces or special characters.
    fn quote(&self) -> Style;

    /// The style to paint a file that has its executable bit set.
    fn executable_file(&self) -> Style;

    /// The style to paint a directory that has a filesystem mounted on it.
    fn mount_point(&self) -> Style;

    /// The style for a file carrying Linux capabilities, if one was asked for.
    /// `None` when it was not, which is the signal to skip looking: finding
    /// out costs a syscall per file.
    fn capability(&self) -> Option<Style>;

    /// Whether every style this can return is the default one, which is how
    /// a colours-off run is built.
    ///
    /// When nothing can differ, choosing between styles is wasted work — and
    /// it is not free work: deciding whether a file is executable needs its
    /// mode, which is a `stat` for every regular file in the listing. `ls`
    /// does not pay that for `ls -1 --color=never`, and neither should we.
    ///
    /// Defaults to `false`, so an implementation that has not thought about
    /// it keeps the slower, always-correct path.
    fn is_plain(&self) -> bool {
        false
    }

    /// The style for a regular file that has more than one hard link, if one
    /// was asked for. `None` when it was not — `ls` leaves `mh` unset by
    /// default, and so do we, because most people never want it.
    ///
    /// Declared on every platform even though only Unix consults it: the
    /// link count comes from `File::links`, which is Unix-only, so the call
    /// site is what carries the `cfg`, not this.
    fn multi_hardlink(&self) -> Option<Style>;

    fn setuid(&self) -> Option<Style> {
        None
    }

    fn setgid(&self) -> Option<Style> {
        None
    }

    fn sticky_other_writable(&self) -> Option<Style> {
        None
    }

    fn other_writable(&self) -> Option<Style> {
        None
    }

    fn sticky(&self) -> Option<Style> {
        None
    }

    /// The style to paint a directory representing a Btrfs subvolume.
    fn btrfs_subvol(&self) -> Style;

    /// The style to paint a file kind indicator.
    fn classify_char(&self) -> Style;

    fn custom_file_style(&self, _file: &File<'_>) -> Option<Style> {
        None
    }

    fn colour_file(&self, file: &File<'_>) -> Style;

    fn style_override(&self, file: &File<'_>) -> Option<FileNameStyle>;
}

#[cfg(test)]
mod test {
    use super::*;

    const HASH: &str = "vlkia5wk0svsikwv50554mh06iayg2m2";

    /// One separator between a parent and the name after it, and the root
    /// is that separator already.
    #[test]
    fn a_separator_follows_a_parent_that_does_not_end_in_one() {
        assert!(needs_separator(Path::new("usr")));
        assert!(needs_separator(Path::new("/usr/lib")));
        assert!(!needs_separator(Path::new("/")));
    }

    /// The root of a drive ends in its separator, as that of a share does,
    /// and a drive alone takes none: what follows it is relative to the
    /// drive's current directory.
    #[test]
    #[cfg(windows)]
    fn no_separator_follows_the_root_of_a_drive_or_a_drive_alone() {
        assert!(!needs_separator(Path::new(r"C:\")));
        assert!(!needs_separator(Path::new("C:")));
        assert!(!needs_separator(Path::new(r"\\server\share\")));
        assert!(needs_separator(Path::new(r"C:\Windows")));
        assert!(needs_separator(Path::new(r"\\server\share\dir")));
    }

    #[test]
    fn splits_a_store_file_name() {
        let name = format!("{HASH}-source.drv");
        assert_eq!(split_nix_hash(&name), Some((HASH, "-source.drv")));
    }

    #[test]
    fn rejects_wrong_length_and_alphabet() {
        // Too short, no dash, and a hash containing characters outside
        // Nix’s base32 set (it has no e, o, t, or u).
        assert_eq!(split_nix_hash("abc-source.drv"), None);
        assert_eq!(split_nix_hash(HASH), None);
        assert_eq!(
            split_nix_hash("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-source.drv"),
            None
        );
    }

    #[test]
    fn plain_names_pass_through_untouched() {
        assert_eq!(
            shorten_nix_segments("Cargo.toml"),
            vec![NameSegment::Text("Cargo.toml".into())]
        );
    }

    #[test]
    fn shortens_a_bare_store_name() {
        assert_eq!(
            shorten_nix_segments(&format!("{HASH}-source.drv")),
            vec![
                NameSegment::Hash("vlkia5wk…".into()),
                NameSegment::Text("-source.drv".into()),
            ]
        );
    }

    #[test]
    fn shortens_every_component_of_a_path() {
        let path = format!("/nix/store/{HASH}-foo/bin/{HASH}-bar");
        assert_eq!(
            shorten_nix_segments(&path),
            vec![
                NameSegment::Text("/nix/store/".into()),
                NameSegment::Hash("vlkia5wk…".into()),
                NameSegment::Text("-foo/bin/".into()),
                NameSegment::Hash("vlkia5wk…".into()),
                NameSegment::Text("-bar".into()),
            ]
        );
    }

    #[test]
    fn hash_mid_component_is_not_shortened() {
        let name = format!("prefix-{HASH}-source.drv");
        assert_eq!(
            shorten_nix_segments(&name),
            vec![NameSegment::Text(name.clone())]
        );
    }

    #[test]
    fn multibyte_names_are_split_safely() {
        // A name whose 32-char boundary would fall inside a multi-byte
        // character must not panic.
        assert_eq!(split_nix_hash("ααααααααααααααααα-x"), None);
    }

    struct TestColours;
    impl FiletypeColours for TestColours {
        fn normal(&self) -> Style {
            Style::default()
        }
        fn directory(&self) -> Style {
            Style::default()
        }
        fn pipe(&self) -> Style {
            Style::default()
        }
        fn symlink(&self) -> LinkColouring {
            LinkColouring::AnsiStyle(Style::default())
        }
        fn block_device(&self) -> Style {
            Style::default()
        }
        fn char_device(&self) -> Style {
            Style::default()
        }
        fn socket(&self) -> Style {
            Style::default()
        }
        fn special(&self) -> Style {
            Style::default()
        }
        fn tag(&self, _tag: &TagColor) -> Style {
            Style::default()
        }
    }
    impl Colours for TestColours {
        fn symlink_path(&self) -> Style {
            Style::default()
        }
        fn normal_arrow(&self) -> Style {
            Style::default()
        }
        fn broken_symlink(&self) -> Style {
            Style::default()
        }
        fn broken_filename(&self) -> Style {
            Style::default()
        }
        fn control_char(&self) -> Style {
            Style::default()
        }
        fn broken_control_char(&self) -> Style {
            Style::default()
        }
        fn quote(&self) -> Style {
            Style::default()
        }
        fn nix_hash(&self) -> Style {
            Style::default()
        }
        fn executable_file(&self) -> Style {
            Style::default()
        }
        fn capability(&self) -> Option<Style> {
            None
        }
        fn multi_hardlink(&self) -> Option<Style> {
            None
        }

        fn mount_point(&self) -> Style {
            Style::default()
        }
        fn btrfs_subvol(&self) -> Style {
            Style::default()
        }
        fn classify_char(&self) -> Style {
            nu_ansi_term::Color::Fixed(244).normal()
        }
        fn colour_file(&self, _file: &File<'_>) -> Style {
            Style::default()
        }
        fn style_override(&self, _file: &File<'_>) -> Option<FileNameStyle> {
            None
        }
    }

    #[test]
    #[cfg(unix)]
    fn hyperlink_wraps_full_explicit_path() {
        let colours = TestColours;
        let path = std::path::PathBuf::from("tests/itest/index.svg");
        let file = File::from_args(path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Always,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &file,
            colours: &colours,
            target: None,
            link_style: LinkStyle::FullLinkPaths,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let abs_path = std::fs::canonicalize("tests/itest/index.svg").unwrap();
        let abs_path_str = abs_path.to_str().unwrap();
        let expected_start = format!("\x1B]8;;file://{abs_path_str}\x1B\\");
        let expected_end = "\x1B]8;;\x1B\\";

        assert!(
            painted.starts_with(&expected_start),
            "Expected start tag '{expected_start}', got '{painted}'"
        );
        assert!(
            painted.ends_with(expected_end),
            "Expected closing tag '{expected_end}', got '{painted}'"
        );
        // The explicit parent path AND the filename must both be inside the hyperlink tags
        let inner = &painted[expected_start.len()..painted.len() - expected_end.len()];
        assert_eq!(inner, "tests/itest/index.svg");
    }

    #[test]
    fn hyperlink_with_icons_keeps_icon_outside_tags() {
        let colours = TestColours;
        let path = std::path::PathBuf::from("tests/itest/index.svg");
        let file = File::from_args(path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Always(1),
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Always,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &file,
            colours: &colours,
            target: None,
            link_style: LinkStyle::FullLinkPaths,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let hyperlink_tag_pos = painted
            .find("\x1B]8;;file://")
            .expect("hyperlink tag present");
        assert!(
            hyperlink_tag_pos > 0,
            "Icon must precede the hyperlink start tag"
        );
    }

    #[test]
    fn hyperlink_with_classifier_keeps_classifier_outside_tags() {
        let colours = TestColours;
        let path = std::path::PathBuf::from("tests/itest");
        let file = File::from_args(path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::AddFileIndicators,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Always,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &file,
            colours: &colours,
            target: None,
            link_style: LinkStyle::FullLinkPaths,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let closing_tag = "\x1B]8;;\x1B\\";
        let closing_pos = painted.rfind(closing_tag).expect("closing tag present");
        let after_closing = &painted[closing_pos + closing_tag.len()..];
        let styled_slash = format!("{}", nu_ansi_term::Color::Fixed(244).normal().paint("/"));
        assert_eq!(
            after_closing, styled_slash,
            "Classifier character must follow the hyperlink closing tag"
        );
    }

    #[test]
    fn classify_char_is_painted_with_the_classify_colour() {
        let colours = TestColours;
        let path = std::path::PathBuf::from("tests/itest");
        let file = File::from_args(path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::AddFileIndicators,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &file,
            colours: &colours,
            target: None,
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let styled_slash = format!("{}", nu_ansi_term::Color::Fixed(244).normal().paint("/"));
        assert!(
            painted.ends_with(&styled_slash),
            "classifier must use colours.classify_char(), got {painted:?}"
        );
    }

    #[test]
    fn hyperlink_with_symlink_target_keeps_target_outside_tags() {
        let colours = TestColours;
        let link_path = std::path::PathBuf::from("tests/itest/dir-symlink");
        let target_path = std::path::PathBuf::from("vagrant/debug");
        let link_file = File::from_args(link_path, None, None, false, false, false, None);
        let target_file = File::from_args(target_path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Always,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Ok(Box::new(target_file))),
            link_style: LinkStyle::FullLinkPaths,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let closing_tag = "\x1B]8;;\x1B\\";
        let closing_pos = painted.find(closing_tag).expect("closing tag present");
        let arrow_pos = painted.find("->").expect("symlink arrow present");
        assert!(
            closing_pos < arrow_pos,
            "Hyperlink must close before the symlink arrow and target"
        );
    }

    #[test]
    fn hyperlink_disabled_emits_no_osc8_sequences() {
        let colours = TestColours;
        let path = std::path::PathBuf::from("tests/itest/index.svg");
        let file = File::from_args(path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &file,
            colours: &colours,
            target: None,
            link_style: LinkStyle::FullLinkPaths,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        assert!(
            !painted.contains("\x1B]8;;"),
            "No OSC 8 hyperlink sequence when hyperlinks disabled"
        );
    }

    #[test]
    fn symlink_target_displayed_when_enabled() {
        let colours = TestColours;
        let link_path = std::path::PathBuf::from("tests/itest/dir-symlink");
        let target_path = std::path::PathBuf::from("vagrant/debug");
        let link_file = File::from_args(link_path, None, None, false, false, false, None);
        let target_file = File::from_args(target_path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Ok(Box::new(target_file))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        }
        .use_symlink_targets();

        let painted = format!("{}", file_name.paint().strings());
        assert!(painted.contains("->"), "Must contain arrow: {painted}");
        assert!(
            painted.contains("vagrant/debug") || painted.contains(r"vagrant\debug"),
            "Must contain target: {painted}"
        );
    }

    #[test]
    fn symlink_target_suppressed_when_disabled() {
        let colours = TestColours;
        let link_path = std::path::PathBuf::from("tests/itest/dir-symlink");
        let target_path = std::path::PathBuf::from("vagrant/debug");
        let link_file = File::from_args(link_path, None, None, false, false, false, None);
        let target_file = File::from_args(target_path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::NoSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Ok(Box::new(target_file))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        }
        .use_symlink_targets();

        let painted = format!("{}", file_name.paint().strings());
        assert!(!painted.contains("->"), "Must NOT contain arrow: {painted}");
        assert!(
            !painted.contains("vagrant/debug") && !painted.contains(r"vagrant\debug"),
            "Must NOT contain target: {painted}"
        );
        assert!(
            painted.contains("dir-symlink"),
            "Must contain link name: {painted}"
        );
    }

    #[test]
    fn symlink_with_classify_and_no_symlink_targets() {
        let colours = TestColours;
        let link_path = std::path::PathBuf::from("tests/itest/dir-symlink");
        let target_path = std::path::PathBuf::from("vagrant/debug");
        let link_file = File::from_args(link_path, None, None, false, false, false, None);
        let target_file = File::from_args(target_path, None, None, false, false, false, None);
        let options = Options {
            classify: Classify::AddFileIndicators,
            show_icons: ShowIcons::Never,
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::NoSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Ok(Box::new(target_file))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        }
        .use_symlink_targets();

        let painted = format!("{}", file_name.paint().strings());
        let styled_at = format!("{}", nu_ansi_term::Color::Fixed(244).normal().paint("@"));
        assert!(!painted.contains("->"), "Must NOT contain arrow: {painted}");
        assert!(
            painted.contains(&format!("dir-symlink{styled_at}")),
            "Must contain link name with @ indicator: {painted}"
        );
    }

    /// Colours where `ln=target` is active: links borrow the target's colour.
    struct TargetLinkColours;

    impl FiletypeColours for TargetLinkColours {
        fn normal(&self) -> Style {
            Style::default()
        }
        fn directory(&self) -> Style {
            nu_ansi_term::Color::Fixed(2).bold()
        }
        fn pipe(&self) -> Style {
            Style::default()
        }
        fn symlink(&self) -> LinkColouring {
            LinkColouring::Target(Style::default())
        }
        fn block_device(&self) -> Style {
            Style::default()
        }
        fn char_device(&self) -> Style {
            Style::default()
        }
        fn socket(&self) -> Style {
            Style::default()
        }
        fn special(&self) -> Style {
            Style::default()
        }
        fn tag(&self, _tag: &crate::fs::fields::TagColor) -> Style {
            Style::default()
        }
    }

    impl Colours for TargetLinkColours {
        fn symlink_path(&self) -> Style {
            Style::default()
        }
        fn normal_arrow(&self) -> Style {
            Style::default()
        }
        fn broken_symlink(&self) -> Style {
            nu_ansi_term::Color::Fixed(7).normal()
        }
        fn broken_filename(&self) -> Style {
            Style::default()
        }
        fn control_char(&self) -> Style {
            Style::default()
        }
        fn broken_control_char(&self) -> Style {
            Style::default()
        }
        fn quote(&self) -> Style {
            Style::default()
        }
        fn nix_hash(&self) -> Style {
            Style::default()
        }
        fn executable_file(&self) -> Style {
            Style::default()
        }
        fn capability(&self) -> Option<Style> {
            None
        }
        fn multi_hardlink(&self) -> Option<Style> {
            None
        }

        fn mount_point(&self) -> Style {
            Style::default()
        }
        fn btrfs_subvol(&self) -> Style {
            Style::default()
        }
        fn classify_char(&self) -> Style {
            Style::default()
        }
        fn colour_file(&self, _file: &File<'_>) -> Style {
            Style::default()
        }
        fn style_override(&self, _file: &File<'_>) -> Option<FileNameStyle> {
            None
        }
    }

    /// Colours where `ln=target` is active with explicit italic attribute.
    struct TargetItalicLinkColours;

    impl FiletypeColours for TargetItalicLinkColours {
        fn normal(&self) -> Style {
            Style::default()
        }
        fn directory(&self) -> Style {
            nu_ansi_term::Color::Fixed(2).bold()
        }
        fn pipe(&self) -> Style {
            Style::default()
        }
        fn symlink(&self) -> LinkColouring {
            LinkColouring::Target(Style::default().italic())
        }
        fn block_device(&self) -> Style {
            Style::default()
        }
        fn char_device(&self) -> Style {
            Style::default()
        }
        fn socket(&self) -> Style {
            Style::default()
        }
        fn special(&self) -> Style {
            Style::default()
        }
        fn tag(&self, _tag: &crate::fs::fields::TagColor) -> Style {
            Style::default()
        }
    }

    impl Colours for TargetItalicLinkColours {
        fn symlink_path(&self) -> Style {
            Style::default()
        }
        fn normal_arrow(&self) -> Style {
            Style::default()
        }
        fn broken_symlink(&self) -> Style {
            nu_ansi_term::Color::Fixed(7).normal()
        }
        fn broken_filename(&self) -> Style {
            Style::default()
        }
        fn control_char(&self) -> Style {
            Style::default()
        }
        fn broken_control_char(&self) -> Style {
            Style::default()
        }
        fn quote(&self) -> Style {
            Style::default()
        }
        fn nix_hash(&self) -> Style {
            Style::default()
        }
        fn executable_file(&self) -> Style {
            Style::default()
        }
        fn capability(&self) -> Option<Style> {
            None
        }
        fn multi_hardlink(&self) -> Option<Style> {
            None
        }
        fn mount_point(&self) -> Style {
            Style::default()
        }
        fn btrfs_subvol(&self) -> Style {
            Style::default()
        }
        fn classify_char(&self) -> Style {
            Style::default()
        }
        fn colour_file(&self, _file: &File<'_>) -> Style {
            Style::default()
        }
        fn style_override(&self, _file: &File<'_>) -> Option<FileNameStyle> {
            None
        }
    }

    #[test]
    fn ln_target_borrows_the_target_colour() {
        let colours = TargetLinkColours;
        let target_file = File::from_args(
            std::path::PathBuf::from("tests/itest"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert!(target_file.is_directory());
        let link_file = File::from_args(
            std::path::PathBuf::from("tests/itest/dir-symlink"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: crate::output::file_name::QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Ok(Box::new(target_file))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let expected = format!(
            "{}",
            nu_ansi_term::Color::Fixed(2).bold().paint("dir-symlink")
        );
        assert!(
            painted.contains(&expected),
            "ln=target must borrow the target directory colour: {painted:?}"
        );
    }

    #[test]
    fn ln_target_falls_back_to_broken_colour_for_orphans() {
        let colours = TargetLinkColours;
        let link_file = File::from_args(
            std::path::PathBuf::from("no-such-link-target"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: crate::output::file_name::QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Broken(std::path::PathBuf::from("/gone"))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        // A broken target resolves through the broken-path early return.
        let painted = format!("{}", file_name.paint().strings());
        assert!(
            painted.contains("no-such-link-target"),
            "orphan name still renders: {painted:?}"
        );
    }

    #[test]
    fn ln_target_with_style_attributes_borrows_target_color_and_preserves_attributes() {
        let colours = TargetItalicLinkColours;
        let target_file = File::from_args(
            std::path::PathBuf::from("tests/itest"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        assert!(target_file.is_directory());
        let link_file = File::from_args(
            std::path::PathBuf::from("tests/itest/dir-symlink"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: crate::output::file_name::QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Ok(Box::new(target_file))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let expected = format!(
            "{}",
            nu_ansi_term::Color::Fixed(2)
                .bold()
                .italic()
                .paint("dir-symlink")
        );
        assert!(
            painted.contains(&expected),
            "ln=target with italic must borrow target directory colour AND be italic: {painted:?}"
        );
    }

    #[test]
    fn ln_target_with_style_attributes_falls_back_to_broken_colour_for_orphans() {
        let colours = TargetItalicLinkColours;
        let link_file = File::from_args(
            std::path::PathBuf::from("no-such-link-target"),
            None,
            None,
            false,
            false,
            false,
            None,
        );
        let options = Options {
            classify: Classify::JustFilenames,
            show_icons: ShowIcons::Never,
            quote_style: crate::output::file_name::QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Never,
            absolute: Absolute::Off,
            short_nix: false,
            show_symlink_targets: ShowSymlinkTargets::ShowSymlinkTargets,
            is_a_tty: true,
            empty_dir_probe: EmptyDirProbe::Auto,
            wsl_distro: None,
            pathext: None,
        };
        let file_name = FileName {
            file: &link_file,
            colours: &colours,
            target: Some(FileTarget::Broken(std::path::PathBuf::from("/gone"))),
            link_style: LinkStyle::JustFilenames,
            options: &options,
            mount_style: MountStyle::JustDirectoryNames,
            tags: Tags::Off,
        };
        let painted = format!("{}", file_name.paint().strings());
        let expected = format!(
            "{}",
            nu_ansi_term::Color::Fixed(7)
                .normal()
                .paint("no-such-link-target")
        );
        assert!(
            painted.contains(&expected),
            "broken orphan link must retain or= broken style unaffected: {painted:?}"
        );
    }

    #[test]
    #[cfg(unix)]
    fn hyperlink_honors_injected_wsl_distro_without_env() {
        let colours = TestColours;
        let path = std::path::PathBuf::from("tests/itest/index.svg");
        let file = File::from_args(path, None, None, false, false, false, None);
        let options = Options {
            quote_style: QuoteStyle::Never,
            embed_hyperlinks: EmbedHyperlinks::Always,
            is_a_tty: true,
            wsl_distro: Some("Ubuntu".to_owned()),
            ..Options::default()
        };
        let painted = format!("{}", options.for_file(&file, &colours).paint().strings());
        assert!(
            painted.starts_with("\x1B]8;;file://wsl$/Ubuntu/"),
            "expected injected WSL distro hyperlink prefix, got {painted:?}"
        );
    }
}
