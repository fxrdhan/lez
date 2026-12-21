// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-FileCopyrightText: 2014 Benjamin Sago
// SPDX-License-Identifier: MIT
use super::{PermissionsColours as Colours, PermissionsPlusRender};
use crate::fs::fields as f;
use crate::output::cell::{DisplayWidth, TextCell};
use crate::output::render::FiletypeColours;

use nu_ansi_term::{AnsiString as ANSIString, Style};

impl PermissionsPlusRender for Option<f::PermissionsPlus> {
    fn render<C: Colours + FiletypeColours>(&self, colours: &C) -> TextCell {
        if let Some(p) = self {
            let mut parts: [(Style, &'static str); 12] = [(Style::default(), ""); 12];
            let mut len = 0usize;

            let ft = p.file_type.render(colours, p.mount);
            parts[len] = (*ft.style_ref(), p.file_type.render_json(p.mount));
            len += 1;

            let perm = p.permissions;
            let is_reg = p.file_type.is_regular_file();
            let dash = colours.dash();
            let bit = |set: bool, ch: &'static str, style: Style| {
                if set { (style, ch) } else { (dash, "-") }
            };
            parts[len] = bit(perm.user_read, "r", colours.user_read());
            len += 1;
            parts[len] = bit(perm.user_write, "w", colours.user_write());
            len += 1;
            parts[len] = perm.user_execute_part(colours, is_reg);
            len += 1;
            parts[len] = bit(perm.group_read, "r", colours.group_read());
            len += 1;
            parts[len] = bit(perm.group_write, "w", colours.group_write());
            len += 1;
            parts[len] = perm.group_execute_part(colours);
            len += 1;
            parts[len] = bit(perm.other_read, "r", colours.other_read());
            len += 1;
            parts[len] = bit(perm.other_write, "w", colours.other_write());
            len += 1;
            parts[len] = perm.other_execute_part(colours);
            len += 1;

            if p.xattrs {
                parts[len] = (colours.attribute(), "@");
                len += 1;
            }
            if p.acl {
                parts[len] = (colours.attribute(), "+");
                len += 1;
            }

            // Coalesce adjacent characters sharing the same style so plain or
            // non-coloured listings hold a single String instead of 10-12.
            let mut spans: Vec<ANSIString<'static>> = Vec::with_capacity(len);
            let mut i = 0;
            while i < len {
                let style = parts[i].0;
                let mut end = i + 1;
                while end < len && parts[end].0 == style {
                    end += 1;
                }
                if end == i + 1 {
                    spans.push(style.paint(parts[i].1));
                } else {
                    let mut buf = String::with_capacity(end - i);
                    for part in &parts[i..end] {
                        buf.push_str(part.1);
                    }
                    spans.push(style.paint(buf));
                }
                i = end;
            }

            // As these are all ASCII characters, we can guarantee that they’re
            // all going to be one character wide, and don’t need to compute the
            // cell’s display width.
            TextCell {
                width: DisplayWidth::from(len),
                contents: spans.into(),
            }
        } else {
            TextCell {
                width: DisplayWidth::from(10),
                contents: vec![colours.dash().paint("----------")].into(),
            }
        }
    }

    fn render_json(&self) -> Option<String> {
        self.map(|p| {
            let mut chars = vec![p.file_type.render_json(p.mount)];
            let permissions = p.permissions;
            chars.extend(Some(permissions).render_json(p.file_type.is_regular_file()));

            if p.xattrs {
                chars.push("@");
            }
            if p.acl {
                chars.push("+");
            }

            chars.join("")
        })
    }
}

pub trait RenderPermissions {
    #[cfg(test)]
    fn render<C: Colours>(&self, colours: &C, is_regular_file: bool) -> Vec<ANSIString<'static>>;
    fn render_json(&self, is_regular_file: bool) -> Vec<&'static str>;
}

impl RenderPermissions for Option<f::Permissions> {
    #[cfg(test)]
    fn render<C: Colours>(&self, colours: &C, is_regular_file: bool) -> Vec<ANSIString<'static>> {
        match self {
            Some(p) => {
                let bit = |bit, chr: &'static str, style: Style| {
                    if bit {
                        style.paint(chr)
                    } else {
                        colours.dash().paint("-")
                    }
                };

                vec![
                    bit(p.user_read, "r", colours.user_read()),
                    bit(p.user_write, "w", colours.user_write()),
                    p.user_execute_bit(colours, is_regular_file),
                    bit(p.group_read, "r", colours.group_read()),
                    bit(p.group_write, "w", colours.group_write()),
                    p.group_execute_bit(colours),
                    bit(p.other_read, "r", colours.other_read()),
                    bit(p.other_write, "w", colours.other_write()),
                    p.other_execute_bit(colours),
                ]
            }
            None => std::iter::repeat_n(colours.dash().paint("-"), 9).collect(),
        }
    }

    fn render_json(&self, is_regular_file: bool) -> Vec<&'static str> {
        let bit = |bit, chr: &'static str| {
            if bit { chr } else { "-" }
        };

        match self {
            Some(p) => {
                let user_exec = match (p.user_execute, p.setuid, is_regular_file) {
                    (false, false, _) => "-",
                    (true, false, _) => "x",
                    (false, true, _) => "S",
                    (true, true, _) => "s",
                };

                let group_exec = match (p.group_execute, p.setgid) {
                    (false, false) => "-",
                    (true, false) => "x",
                    (false, true) => "S",
                    (true, true) => "s",
                };

                let other_exec = match (p.other_execute, p.sticky) {
                    (false, false) => "-",
                    (true, false) => "x",
                    (false, true) => "T",
                    (true, true) => "t",
                };

                vec![
                    bit(p.user_read, "r"),
                    bit(p.user_write, "w"),
                    user_exec,
                    bit(p.group_read, "r"),
                    bit(p.group_write, "w"),
                    group_exec,
                    bit(p.other_read, "r"),
                    bit(p.other_write, "w"),
                    other_exec,
                ]
            }
            None => std::iter::repeat_n("-", 9).collect::<Vec<&'static str>>(),
        }
    }
}

impl f::Permissions {
    fn user_execute_part<C: Colours>(
        &self,
        colours: &C,
        is_regular_file: bool,
    ) -> (Style, &'static str) {
        #[rustfmt::skip]
        return match (self.user_execute, self.setuid, is_regular_file) {
            (false, false, _)      => (colours.dash(), "-"),
            (true,  false, false)  => (colours.user_execute_other(), "x"),
            (true,  false, true)   => (colours.user_execute_file(), "x"),
            (false, true,  _)      => (colours.special_other(), "S"),
            (true,  true,  false)  => (colours.special_other(), "s"),
            (true,  true,  true)   => (colours.special_user_file(), "s"),
        };
    }

    fn group_execute_part<C: Colours>(&self, colours: &C) -> (Style, &'static str) {
        #[rustfmt::skip]
        return match (self.group_execute, self.setgid) {
            (false, false)  => (colours.dash(), "-"),
            (true,  false)  => (colours.group_execute(), "x"),
            (false, true)   => (colours.special_other(), "S"),
            (true,  true)   => (colours.special_other(), "s"),
        };
    }

    fn other_execute_part<C: Colours>(&self, colours: &C) -> (Style, &'static str) {
        #[rustfmt::skip]
        return match (self.other_execute, self.sticky) {
            (false, false)  => (colours.dash(), "-"),
            (true,  false)  => (colours.other_execute(), "x"),
            (false, true)   => (colours.special_other(), "T"),
            (true,  true)   => (colours.special_other(), "t"),
        };
    }

    #[cfg(test)]
    fn user_execute_bit<C: Colours>(
        &self,
        colours: &C,
        is_regular_file: bool,
    ) -> ANSIString<'static> {
        let (style, ch) = self.user_execute_part(colours, is_regular_file);
        style.paint(ch)
    }

    #[cfg(test)]
    fn group_execute_bit<C: Colours>(&self, colours: &C) -> ANSIString<'static> {
        let (style, ch) = self.group_execute_part(colours);
        style.paint(ch)
    }

    #[cfg(test)]
    fn other_execute_bit<C: Colours>(&self, colours: &C) -> ANSIString<'static> {
        let (style, ch) = self.other_execute_part(colours);
        style.paint(ch)
    }
}

#[cfg(test)]
#[allow(unused_results)]
pub mod test {
    use nu_ansi_term::Color::*;
    use nu_ansi_term::Style;

    use super::*;
    use crate::output::cell::TextCellContents;

    struct TestColours;

    #[rustfmt::skip]
    impl Colours for TestColours {
        fn dash(&self)                -> Style { Fixed(11).normal() }
        fn user_read(&self)           -> Style { Fixed(101).normal() }
        fn user_write(&self)          -> Style { Fixed(102).normal() }
        fn user_execute_file(&self)   -> Style { Fixed(103).normal() }
        fn user_execute_other(&self)  -> Style { Fixed(113).normal() }
        fn group_read(&self)          -> Style { Fixed(104).normal() }
        fn group_write(&self)         -> Style { Fixed(105).normal() }
        fn group_execute(&self)       -> Style { Fixed(106).normal() }
        fn other_read(&self)          -> Style { Fixed(107).normal() }
        fn other_write(&self)         -> Style { Fixed(108).normal() }
        fn other_execute(&self)       -> Style { Fixed(109).normal() }
        fn special_user_file(&self)   -> Style { Fixed(110).normal() }
        fn special_other(&self)       -> Style { Fixed(111).normal() }
        fn attribute(&self)           -> Style { Fixed(112).normal() }
    }

    #[rustfmt::skip]
    impl FiletypeColours for TestColours {
        fn normal(&self)       -> Style { Fixed(1).normal() }
        fn directory(&self)    -> Style { Fixed(2).bold() }
        fn pipe(&self)         -> Style { Fixed(3).normal() }
        fn symlink(&self) -> crate::theme::LinkStyle {
            crate::theme::LinkStyle::AnsiStyle(Fixed(4).normal())
        }
        fn block_device(&self) -> Style { Fixed(5).normal() }
        fn char_device(&self)  -> Style { Fixed(6).normal() }
        fn socket(&self)       -> Style { Fixed(7).normal() }
        fn special(&self)      -> Style { Fixed(8).normal() }
        fn tag(&self, _tag: &f::TagColor) -> Style { Fixed(9).normal() }
    }

    #[test]
    #[cfg(unix)]
    fn negate() {
        let bits = Some(f::Permissions {
            user_read: false,
            user_write: false,
            user_execute: false,
            setuid: false,
            group_read: false,
            group_write: false,
            group_execute: false,
            setgid: false,
            other_read: false,
            other_write: false,
            other_execute: false,
            sticky: false,
        });

        let expected = TextCellContents::from(vec![
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
        ]);

        assert_eq!(expected, bits.render(&TestColours, false).into());
    }

    #[test]
    #[cfg(unix)]
    fn affirm() {
        let bits = Some(f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: true,
            setuid: false,
            group_read: true,
            group_write: true,
            group_execute: true,
            setgid: false,
            other_read: true,
            other_write: true,
            other_execute: true,
            sticky: false,
        });

        let expected = TextCellContents::from(vec![
            Fixed(101).paint("r"),
            Fixed(102).paint("w"),
            Fixed(103).paint("x"),
            Fixed(104).paint("r"),
            Fixed(105).paint("w"),
            Fixed(106).paint("x"),
            Fixed(107).paint("r"),
            Fixed(108).paint("w"),
            Fixed(109).paint("x"),
        ]);

        assert_eq!(expected, bits.render(&TestColours, true).into());
    }

    #[test]
    fn specials() {
        let bits = Some(f::Permissions {
            user_read: false,
            user_write: false,
            user_execute: true,
            setuid: true,
            group_read: false,
            group_write: false,
            group_execute: true,
            setgid: true,
            other_read: false,
            other_write: false,
            other_execute: true,
            sticky: true,
        });

        let expected = TextCellContents::from(vec![
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(110).paint("s"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(111).paint("s"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(111).paint("t"),
        ]);

        assert_eq!(expected, bits.render(&TestColours, true).into());
    }

    #[test]
    fn extra_specials() {
        let bits = Some(f::Permissions {
            user_read: false,
            user_write: false,
            user_execute: false,
            setuid: true,
            group_read: false,
            group_write: false,
            group_execute: false,
            setgid: true,
            other_read: false,
            other_write: false,
            other_execute: false,
            sticky: true,
        });

        let expected = TextCellContents::from(vec![
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(111).paint("S"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(111).paint("S"),
            Fixed(11).paint("-"),
            Fixed(11).paint("-"),
            Fixed(111).paint("T"),
        ]);

        assert_eq!(expected, bits.render(&TestColours, true).into());
    }

    #[test]
    #[cfg(unix)]
    fn negate_json() {
        let bits = Some(f::Permissions {
            user_read: false,
            user_write: false,
            user_execute: false,
            setuid: false,
            group_read: false,
            group_write: false,
            group_execute: false,
            setgid: false,
            other_read: false,
            other_write: false,
            other_execute: false,
            sticky: false,
        });

        let expected = vec!["-", "-", "-", "-", "-", "-", "-", "-", "-"];

        assert_eq!(expected, bits.render_json(false));
    }

    #[test]
    #[cfg(unix)]
    fn affirm_json() {
        let bits = Some(f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: true,
            setuid: false,
            group_read: true,
            group_write: true,
            group_execute: true,
            setgid: false,
            other_read: true,
            other_write: true,
            other_execute: true,
            sticky: false,
        });

        let expected = vec!["r", "w", "x", "r", "w", "x", "r", "w", "x"];

        assert_eq!(expected, bits.render_json(true));
    }

    #[test]
    fn specials_json() {
        let bits = Some(f::Permissions {
            user_read: false,
            user_write: false,
            user_execute: true,
            setuid: true,
            group_read: false,
            group_write: false,
            group_execute: true,
            setgid: true,
            other_read: false,
            other_write: false,
            other_execute: true,
            sticky: true,
        });

        let expected = vec!["-", "-", "s", "-", "-", "s", "-", "-", "t"];

        assert_eq!(expected, bits.render_json(true));
    }

    #[test]
    fn extra_specials_json() {
        let bits = Some(f::Permissions {
            user_read: false,
            user_write: false,
            user_execute: false,
            setuid: true,
            group_read: false,
            group_write: false,
            group_execute: false,
            setgid: true,
            other_read: false,
            other_write: false,
            other_execute: false,
            sticky: true,
        });

        let expected = vec!["-", "-", "S", "-", "-", "S", "-", "-", "T"];

        assert_eq!(expected, bits.render_json(true));
    }

    #[test]
    #[cfg(unix)]
    fn permissions_plus_regular_dir() {
        let perm = f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: true,
            setuid: false,
            group_read: true,
            group_write: false,
            group_execute: true,
            setgid: false,
            other_read: true,
            other_write: false,
            other_execute: true,
            sticky: false,
        };
        let p = Some(f::PermissionsPlus {
            file_type: f::Type::Directory,
            permissions: perm,
            xattrs: false,
            acl: false,
            mount: false,
        });

        let rendered = p.render(&TestColours);
        assert_eq!(*rendered.width, 10);
        let s = format!("{:?}", rendered.contents);
        // The first character should be 'd'
        assert!(s.contains("\"d\""));
        assert!(!s.contains("\"D\""));
    }

    #[test]
    #[cfg(unix)]
    fn permissions_plus_mount_point_dir() {
        let perm = f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: true,
            setuid: false,
            group_read: true,
            group_write: false,
            group_execute: true,
            setgid: false,
            other_read: true,
            other_write: false,
            other_execute: true,
            sticky: false,
        };
        let p = Some(f::PermissionsPlus {
            file_type: f::Type::Directory,
            permissions: perm,
            xattrs: false,
            acl: false,
            mount: true,
        });

        let rendered = p.render(&TestColours);
        assert_eq!(*rendered.width, 10);
        let s = format!("{:?}", rendered.contents);
        // The first character should be 'D'
        assert!(s.contains("\"D\""));
    }

    #[test]
    #[cfg(unix)]
    fn permissions_plus_mount_point_with_xattrs() {
        let perm = f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: true,
            setuid: false,
            group_read: true,
            group_write: false,
            group_execute: true,
            setgid: false,
            other_read: true,
            other_write: false,
            other_execute: true,
            sticky: false,
        };
        let p = Some(f::PermissionsPlus {
            file_type: f::Type::Directory,
            permissions: perm,
            xattrs: true,
            acl: false,
            mount: true,
        });

        let rendered = p.render(&TestColours);
        assert_eq!(*rendered.width, 11);
        let s = format!("{:?}", rendered.contents);
        assert!(s.contains("\"D\""));
        assert!(s.contains("\"@\""));
    }

    #[test]
    #[cfg(unix)]
    fn permissions_plus_with_acl_and_xattrs() {
        let perm = f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: false,
            setuid: false,
            group_read: false,
            group_write: false,
            group_execute: false,
            setgid: false,
            other_read: false,
            other_write: false,
            other_execute: false,
            sticky: false,
        };
        let acl_only = Some(f::PermissionsPlus {
            file_type: f::Type::File,
            permissions: perm,
            xattrs: false,
            acl: true,
            mount: false,
        });
        assert_eq!(*acl_only.render(&TestColours).width, 11);
        assert_eq!(acl_only.render_json(), Some(".rw-------+".to_string()));

        let both = Some(f::PermissionsPlus {
            file_type: f::Type::File,
            permissions: perm,
            xattrs: true,
            acl: true,
            mount: false,
        });
        assert_eq!(*both.render(&TestColours).width, 12);
        assert_eq!(both.render_json(), Some(".rw-------@+".to_string()));
    }

    #[test]
    #[cfg(unix)]
    fn permissions_plus_json_schema_compatibility() {
        let perm = f::Permissions {
            user_read: true,
            user_write: true,
            user_execute: true,
            setuid: false,
            group_read: true,
            group_write: false,
            group_execute: true,
            setgid: false,
            other_read: true,
            other_write: false,
            other_execute: true,
            sticky: false,
        };
        let regular_p = Some(f::PermissionsPlus {
            file_type: f::Type::Directory,
            permissions: perm,
            xattrs: false,
            acl: false,
            mount: false,
        });
        let mount_p = Some(f::PermissionsPlus {
            file_type: f::Type::Directory,
            permissions: perm,
            xattrs: false,
            acl: false,
            mount: true,
        });

        // JSON format must reflect 'D' for mount point directories
        assert_eq!(regular_p.render_json(), Some("drwxr-xr-x".to_string()));
        assert_eq!(mount_p.render_json(), Some("Drwxr-xr-x".to_string()));
    }
}
