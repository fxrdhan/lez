// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! Custom `--time-style=+FORMAT` (and `TIME_STYLE=+FORMAT`) timestamps follow
//! the time locale (`LC_ALL`, `LC_TIME`, `LANG` on Unix; Windows regional
//! format when unset), while `C`/`POSIX`, unknown or non-UTF-8 locales, and OS
//! templates with unsupported modifiers fall back cleanly to English/POSIX.

use std::fs::File;
use std::time::{Duration, UNIX_EPOCH};

#[cfg(unix)]
use jiff::Timestamp;
#[cfg(unix)]
use jiff::civil::date;
#[cfg(unix)]
use jiff::tz::TimeZone;

use crate::common::{TempTestDir, lez_in};

/// 2025-07-14 12:34:00 UTC (Monday, July 14, 2025).
const SAMPLE_SECS: u64 = 1_752_496_440;

fn set_mtime(path: &std::path::Path, secs: u64) {
    File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_secs(secs)))
        .expect("set mtime");
}

#[cfg(unix)]
fn current_year_july_14_secs() -> (i16, u64) {
    let year = Timestamp::now().to_zoned_datetime(TimeZone::UTC).year();
    let ts = date(year, 7, 14)
        .at(12, 34, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .expect("valid July 14 in current UTC year")
        .timestamp();
    (year, u64::try_from(ts.as_second()).expect("positive epoch"))
}

fn run_lez(dir: &TempTestDir, envs: &[(&str, &str)], args: &[&str]) -> std::process::Output {
    let mut cmd = lez_in(dir.path());
    cmd.env("TZ", "UTC");
    for (key, value) in envs {
        cmd.env(key, value);
    }
    if let Some(path) = std::env::var_os("LOCPATH") {
        cmd.env("LOCPATH", path);
    }
    cmd.args(args).output().expect("run lez")
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::process::Command;

    #[derive(Debug, Clone)]
    struct LocaleInfo {
        abday: Vec<String>,
        day: Vec<String>,
        abmon: Vec<String>,
        mon: Vec<String>,
        am_pm: Vec<String>,
        d_t_fmt: String,
        d_fmt: String,
        t_fmt: String,
        t_fmt_ampm: String,
    }

    impl LocaleInfo {
        fn english() -> Self {
            Self {
                abday: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                day: [
                    "Sunday",
                    "Monday",
                    "Tuesday",
                    "Wednesday",
                    "Thursday",
                    "Friday",
                    "Saturday",
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                abmon: [
                    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
                    "Dec",
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                mon: [
                    "January",
                    "February",
                    "March",
                    "April",
                    "May",
                    "June",
                    "July",
                    "August",
                    "September",
                    "October",
                    "November",
                    "December",
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                am_pm: vec!["AM".to_owned(), "PM".to_owned()],
                d_t_fmt: "%a %b %e %H:%M:%S %Y".to_owned(),
                d_fmt: "%m/%d/%y".to_owned(),
                t_fmt: "%H:%M:%S".to_owned(),
                t_fmt_ampm: "%I:%M:%S %p".to_owned(),
            }
        }

        /// Expands OS template strings for 2025-07-14 12:34:00 UTC (Monday).
        fn render_sample(&self, template: &str) -> Option<String> {
            self.render_sample_inner(template, 0)
        }

        fn render_sample_inner(&self, template: &str, depth: u8) -> Option<String> {
            if depth >= 8 || template.is_empty() {
                return None;
            }
            let mut out = String::new();
            let mut chars = template.chars().peekable();
            while let Some(ch) = chars.next() {
                if ch != '%' {
                    out.push(ch);
                    continue;
                }
                let mut letter = chars.next()?;
                let pad = match letter {
                    '-' | '0' | '_' => {
                        let p = letter;
                        letter = chars.next()?;
                        Some(p)
                    }
                    _ => None,
                };
                match letter {
                    'a' if pad.is_none() => out.push_str(&self.abday[1]),
                    'A' if pad.is_none() => out.push_str(&self.day[1]),
                    'b' | 'h' if pad.is_none() => out.push_str(&self.abmon[6]),
                    'B' if pad.is_none() => out.push_str(&self.mon[6]),
                    'p' if pad.is_none() => out.push_str(&self.am_pm[1]),
                    'P' if pad.is_none() => {
                        for c in self.am_pm[1].chars() {
                            out.extend(c.to_lowercase());
                        }
                    }
                    'Y' => out.push_str("2025"),
                    'y' => out.push_str("25"),
                    'm' => out.push_str(match pad {
                        Some('-') => "7",
                        Some('_') => " 7",
                        _ => "07",
                    }),
                    'd' => out.push_str("14"),
                    'e' => out.push_str("14"),
                    'H' => out.push_str("12"),
                    'I' => out.push_str("12"),
                    'M' => out.push_str("34"),
                    'S' => out.push_str("00"),
                    'R' if pad.is_none() => out.push_str("12:34"),
                    'T' if pad.is_none() => out.push_str("12:34:00"),
                    'D' if pad.is_none() => out.push_str("07/14/25"),
                    'x' if pad.is_none() => {
                        out.push_str(&self.render_sample_inner(&self.d_fmt, depth + 1)?);
                    }
                    'X' if pad.is_none() => {
                        out.push_str(&self.render_sample_inner(&self.t_fmt, depth + 1)?);
                    }
                    'r' if pad.is_none() => {
                        out.push_str(&self.render_sample_inner(&self.t_fmt_ampm, depth + 1)?);
                    }
                    'c' if pad.is_none() => {
                        out.push_str(&self.render_sample_inner(&self.d_t_fmt, depth + 1)?);
                    }
                    '%' if pad.is_none() => out.push('%'),
                    _ => return None,
                }
            }
            Some(out)
        }
    }

    fn parse_locale_list(raw: &str) -> Option<Vec<String>> {
        let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
        let parts = if inner.contains("\";\"") {
            inner.split("\";\"").map(str::to_owned).collect()
        } else {
            inner.split(';').map(str::to_owned).collect()
        };
        Some(parts)
    }

    fn parse_locale_scalar(raw: &str) -> Option<String> {
        Some(raw.strip_prefix('"')?.strip_suffix('"')?.to_owned())
    }

    /// musl intentionally leaves `LC_TIME` unlocalized, matching
    /// `tests/output_formatting/number_locale.rs`.
    #[cfg(target_env = "musl")]
    #[allow(clippy::unnecessary_wraps)]
    fn probe_locale(_locale: &str) -> Option<LocaleInfo> {
        Some(LocaleInfo::english())
    }

    #[cfg(not(target_env = "musl"))]
    fn probe_locale(locale: &str) -> Option<LocaleInfo> {
        let mut cmd = Command::new("locale");
        cmd.env_clear().env("LC_ALL", locale).args([
            "-k",
            "abday",
            "day",
            "abmon",
            "mon",
            "am_pm",
            "d_t_fmt",
            "d_fmt",
            "t_fmt",
            "t_fmt_ampm",
        ]);
        if let Some(path) = std::env::var_os("LOCPATH") {
            cmd.env("LOCPATH", path);
        }
        let search = match std::env::var_os("PATH") {
            Some(mut path) => {
                path.push(":/usr/bin:/bin");
                path
            }
            None => "/usr/bin:/bin".into(),
        };
        cmd.env("PATH", search);
        let output = cmd.output().expect("run locale");
        if !output.status.success() || !output.stderr.is_empty() {
            return None;
        }
        let text = String::from_utf8(output.stdout).ok()?;
        let find = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        };
        let abday = parse_locale_list(find("abday")?)?;
        let day = parse_locale_list(find("day")?)?;
        let abmon = parse_locale_list(find("abmon")?)?;
        let mon = parse_locale_list(find("mon")?)?;
        let am_pm = parse_locale_list(find("am_pm")?)?;
        if abday.len() != 7
            || day.len() != 7
            || abmon.len() != 12
            || mon.len() != 12
            || am_pm.len() != 2
        {
            return None;
        }
        Some(LocaleInfo {
            abday,
            day,
            abmon,
            mon,
            am_pm,
            d_t_fmt: parse_locale_scalar(find("d_t_fmt")?)?,
            d_fmt: parse_locale_scalar(find("d_fmt")?)?,
            t_fmt: parse_locale_scalar(find("t_fmt")?)?,
            t_fmt_ampm: parse_locale_scalar(find("t_fmt_ampm")?)?,
        })
    }

    fn locale_installed(locale: &str) -> bool {
        let output = Command::new("locale")
            .arg("-a")
            .output()
            .expect("run locale -a");
        if !output.status.success() {
            return false;
        }
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.trim() == locale)
    }

    #[test]
    fn custom_time_style_respects_time_locale_across_specifiers_and_views() {
        let dir = TempTestDir::new("time_locale_specifiers");
        let file = dir.create_file("f.txt", b"x");
        set_mtime(&file, SAMPLE_SECS);

        let locales = [
            "C",
            "POSIX",
            "en_US.UTF-8",
            "fr_FR.UTF-8",
            "de_DE.UTF-8",
            "ja_JP.UTF-8",
            "ko_KR.UTF-8",
        ];

        for locale in locales {
            let Some(info) = probe_locale(locale) else {
                #[cfg(target_os = "macos")]
                assert!(
                    !matches!(locale, "fr_FR.UTF-8" | "de_DE.UTF-8"),
                    "expected {locale} to be installed on macOS"
                );
                eprintln!("skipped {locale}: not installed or non-UTF-8");
                continue;
            };

            let out = run_lez(
                &dir,
                &[("LC_ALL", locale)],
                &[
                    "-l",
                    "--no-extended",
                    "--no-permissions",
                    "--no-filesize",
                    "--no-user",
                    "--time-style=+%a|%A|%b|%h|%B|%p|%P|%v|%D|%T",
                    "f.txt",
                ],
            );
            assert_eq!(out.status.code(), Some(0), "{locale}: {:?}", out.stderr);
            let expected_pm_lower: String =
                info.am_pm[1].chars().flat_map(char::to_lowercase).collect();
            let expected_line = format!(
                "{}|{}|{}|{}|{}|{}|{}|14-{}-2025|07/14/25|12:34:00 f.txt\n",
                info.abday[1],
                info.day[1],
                info.abmon[6],
                info.abmon[6],
                info.mon[6],
                info.am_pm[1],
                expected_pm_lower,
                info.abmon[6],
            );
            assert_eq!(
                String::from_utf8(out.stdout).expect("UTF-8"),
                expected_line,
                "{locale}"
            );

            // Check composite locale templates (%x, %X, %c, %r) where supported.
            for (spec, template) in [
                ("%x", &info.d_fmt),
                ("%X", &info.t_fmt),
                ("%c", &info.d_t_fmt),
                ("%r", &info.t_fmt_ampm),
            ] {
                let Some(expected) = info.render_sample(template) else {
                    continue;
                };
                let style = format!("--time-style=+{spec}");
                let out = run_lez(
                    &dir,
                    &[("LC_ALL", locale)],
                    &[
                        "-l",
                        "--no-extended",
                        "--no-permissions",
                        "--no-filesize",
                        "--no-user",
                        &style,
                        "f.txt",
                    ],
                );
                assert_eq!(out.status.code(), Some(0), "{locale} {spec}");
                assert_eq!(
                    String::from_utf8(out.stdout).expect("UTF-8"),
                    format!("{expected} f.txt\n"),
                    "{locale} {spec}"
                );
            }

            // TIME_STYLE environment variable, --json, -lG, and -lT.
            let out = run_lez(
                &dir,
                &[("LC_ALL", locale), ("TIME_STYLE", "+%a %d %b %Y")],
                &[
                    "-l",
                    "--no-extended",
                    "--no-permissions",
                    "--no-filesize",
                    "--no-user",
                    "f.txt",
                ],
            );
            assert_eq!(out.status.code(), Some(0), "TIME_STYLE {locale}");
            assert_eq!(
                String::from_utf8(out.stdout).expect("UTF-8"),
                format!("{} 14 {} 2025 f.txt\n", info.abday[1], info.abmon[6]),
                "TIME_STYLE {locale}"
            );

            let want_long = format!("{} {}", info.day[1], info.mon[6]);
            let json_out = run_lez(
                &dir,
                &[("LC_ALL", locale)],
                &[
                    "--json",
                    "-l",
                    "--no-extended",
                    "--no-permissions",
                    "--no-filesize",
                    "--no-user",
                    "--time-style=+%A %B",
                    "f.txt",
                ],
            );
            assert_eq!(json_out.status.code(), Some(0), "json {locale}");
            assert_eq!(
                String::from_utf8(json_out.stdout).expect("UTF-8"),
                format!("{{\"f.txt\":{{\"Date Modified\":\"{want_long}\"}}}}\n"),
                "json {locale}"
            );

            let grid_out = run_lez(
                &dir,
                &[("LC_ALL", locale)],
                &[
                    "-lG",
                    "--width=120",
                    "--no-extended",
                    "--no-permissions",
                    "--no-filesize",
                    "--no-user",
                    "--time-style=+%A %B",
                    "f.txt",
                ],
            );
            assert_eq!(grid_out.status.code(), Some(0), "grid {locale}");
            assert_eq!(
                String::from_utf8(grid_out.stdout).expect("UTF-8"),
                format!("{want_long} f.txt\n"),
                "grid {locale}"
            );

            let tree_out = run_lez(
                &dir,
                &[("LC_ALL", locale)],
                &[
                    "-lT",
                    "--no-extended",
                    "--no-permissions",
                    "--no-filesize",
                    "--no-user",
                    "--time-style=+%A %B",
                    "f.txt",
                ],
            );
            assert_eq!(tree_out.status.code(), Some(0), "tree {locale}");
            assert_eq!(
                String::from_utf8(tree_out.stdout).expect("UTF-8"),
                format!("{want_long} f.txt\n"),
                "tree {locale}"
            );
        }
    }

    #[test]
    fn two_line_custom_time_style_localizes_both_lines() {
        let Some(fr) = probe_locale("fr_FR.UTF-8") else {
            #[cfg(target_os = "macos")]
            panic!("expected fr_FR.UTF-8 to be installed on macOS");
            #[cfg(not(target_os = "macos"))]
            return;
        };

        let dir = TempTestDir::new("time_locale_two_line");
        let old = dir.create_file("old.txt", b"x");
        let recent = dir.create_file("recent.txt", b"x");
        let (year, recent_secs) = current_year_july_14_secs();
        let old_year = year - 1;
        let old_secs = u64::try_from(
            date(old_year, 7, 14)
                .at(12, 34, 0, 0)
                .to_zoned_datetime(TimeZone::UTC)
                .expect("valid July 14 in previous UTC year")
                .timestamp()
                .as_second(),
        )
        .expect("positive epoch");
        set_mtime(&old, old_secs);
        set_mtime(&recent, recent_secs);
        let old_weekday = usize::from(
            date(old_year, 7, 14)
                .weekday()
                .to_sunday_zero_offset()
                .unsigned_abs(),
        );
        let recent_weekday = usize::from(
            date(year, 7, 14)
                .weekday()
                .to_sunday_zero_offset()
                .unsigned_abs(),
        );

        let out = run_lez(
            &dir,
            &[("LC_ALL", "fr_FR.UTF-8")],
            &[
                "-l",
                "--no-extended",
                "--no-permissions",
                "--no-filesize",
                "--no-user",
                "--time-style=+%a %d %B %Y\n%a %d %b %R",
                "old.txt",
                "recent.txt",
            ],
        );
        assert_eq!(out.status.code(), Some(0));
        let old_stamp = format!("{} 14 {} {old_year}", fr.abday[old_weekday], fr.mon[6]);
        let recent_stamp = format!("{} 14 {} 12:34", fr.abday[recent_weekday], fr.abmon[6]);
        let width = unicode_width::UnicodeWidthStr::width(old_stamp.as_str())
            .max(unicode_width::UnicodeWidthStr::width(recent_stamp.as_str()));
        let pad = |s: &str| " ".repeat(width - unicode_width::UnicodeWidthStr::width(s));
        assert_eq!(
            String::from_utf8(out.stdout).expect("UTF-8"),
            format!(
                "{old_stamp}{} old.txt\n{recent_stamp}{} recent.txt\n",
                pad(&old_stamp),
                pad(&recent_stamp)
            )
        );
    }

    #[test]
    fn time_locale_env_precedence_applies_to_default_and_custom_formats() {
        let (Some(fr), Some(de)) = (probe_locale("fr_FR.UTF-8"), probe_locale("de_DE.UTF-8"))
        else {
            #[cfg(target_os = "macos")]
            panic!("expected fr_FR.UTF-8 and de_DE.UTF-8 to be installed on macOS");
            #[cfg(not(target_os = "macos"))]
            return;
        };

        let dir = TempTestDir::new("time_locale_precedence");
        let file = dir.create_file("f.txt", b"x");
        set_mtime(&file, SAMPLE_SECS);

        let base = [
            "-l",
            "--no-extended",
            "--no-permissions",
            "--no-filesize",
            "--no-user",
        ];

        // LC_ALL=C overrides LC_TIME=fr_FR.UTF-8 and LANG=fr_FR.UTF-8 for BOTH
        // default and custom formats.
        let out_default_c = run_lez(
            &dir,
            &[
                ("LC_ALL", "C"),
                ("LC_TIME", "fr_FR.UTF-8"),
                ("LANG", "fr_FR.UTF-8"),
            ],
            &[base.as_slice(), &["f.txt"]].concat(),
        );
        assert_eq!(out_default_c.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_default_c.stdout).expect("UTF-8"),
            "14 Jul  2025 f.txt\n"
        );

        let out_custom_c = run_lez(
            &dir,
            &[
                ("LC_ALL", "C"),
                ("LC_TIME", "fr_FR.UTF-8"),
                ("LANG", "fr_FR.UTF-8"),
            ],
            &[base.as_slice(), &["--time-style=+%a %A %b %B", "f.txt"]].concat(),
        );
        assert_eq!(out_custom_c.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_custom_c.stdout).expect("UTF-8"),
            "Mon Monday Jul July f.txt\n"
        );

        // Empty LC_ALL falls through to LC_TIME, which outranks LANG.
        let out_lc_time = run_lez(
            &dir,
            &[
                ("LC_ALL", ""),
                ("LC_TIME", "de_DE.UTF-8"),
                ("LANG", "fr_FR.UTF-8"),
            ],
            &[base.as_slice(), &["--time-style=+%A %B", "f.txt"]].concat(),
        );
        assert_eq!(out_lc_time.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_lc_time.stdout).expect("UTF-8"),
            format!("{} {} f.txt\n", de.day[1], de.mon[6])
        );

        // LC_ALL outranks LC_TIME and LANG.
        let out_lc_all = run_lez(
            &dir,
            &[
                ("LC_ALL", "fr_FR.UTF-8"),
                ("LC_TIME", "de_DE.UTF-8"),
                ("LANG", "de_DE.UTF-8"),
            ],
            &[base.as_slice(), &["--time-style=+%A %B", "f.txt"]].concat(),
        );
        assert_eq!(out_lc_all.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_lc_all.stdout).expect("UTF-8"),
            format!("{} {} f.txt\n", fr.day[1], fr.mon[6])
        );
    }

    #[test]
    fn unknown_non_utf8_and_unsupported_template_locales_fall_back_gracefully() {
        let dir = TempTestDir::new("time_locale_fallback");
        let file = dir.create_file("f.txt", b"x");
        set_mtime(&file, SAMPLE_SECS);

        let base = [
            "-l",
            "--no-extended",
            "--no-permissions",
            "--no-filesize",
            "--no-user",
        ];

        // Unknown locale -> exit 0, English fallback.
        let out_unknown = run_lez(
            &dir,
            &[("LC_ALL", "nonexistent_LOCALE")],
            &[base.as_slice(), &["--time-style=+%a %A %b %B", "f.txt"]].concat(),
        );
        assert_eq!(out_unknown.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_unknown.stdout).expect("UTF-8"),
            "Mon Monday Jul July f.txt\n"
        );

        // Non-UTF-8 locale (fr_FR.ISO8859-1) used to panic with exit 101 in locale-0.2.2 on macOS.
        if locale_installed("fr_FR.ISO8859-1") {
            let out_latin1 = run_lez(
                &dir,
                &[("LC_ALL", "fr_FR.ISO8859-1")],
                &[base.as_slice(), &["--time-style=+%a %A %b %B", "f.txt"]].concat(),
            );
            assert_eq!(
                out_latin1.status.code(),
                Some(0),
                "stderr: {}",
                String::from_utf8_lossy(&out_latin1.stderr)
            );
            assert_eq!(
                String::from_utf8(out_latin1.stdout).expect("UTF-8"),
                "Mon Monday Jul July f.txt\n"
            );

            let out_latin1_default = run_lez(
                &dir,
                &[("LC_ALL", "fr_FR.ISO8859-1")],
                &[base.as_slice(), &["f.txt"]].concat(),
            );
            assert_eq!(
                out_latin1_default.status.code(),
                Some(0),
                "stderr: {}",
                String::from_utf8_lossy(&out_latin1_default.stderr)
            );
            assert_eq!(
                String::from_utf8(out_latin1_default.stdout).expect("UTF-8"),
                "14 Jul  2025 f.txt\n"
            );
        }

        // Persian locale templates use %O modifiers on macOS; names stay
        // localized while unsupported %c/%x/%X/%r templates fall back cleanly.
        if let Some(fa) = probe_locale("fa_IR.UTF-8") {
            let out_fa = run_lez(
                &dir,
                &[("LC_ALL", "fa_IR.UTF-8")],
                &[
                    base.as_slice(),
                    &["--time-style=+%a|%B|%c|%x|%X|%r", "f.txt"],
                ]
                .concat(),
            );
            assert_eq!(out_fa.status.code(), Some(0));
            let stdout = String::from_utf8(out_fa.stdout).expect("UTF-8");
            let value = stdout.strip_suffix(" f.txt\n").expect("row suffix");
            let parts: Vec<&str> = value.split('|').collect();
            assert_eq!(parts.len(), 6, "{value:?}");
            assert_eq!(parts[0], fa.abday[1]);
            assert_eq!(parts[1], fa.mon[6]);
            assert!(!parts[2].is_empty(), "%c must not be empty");
            assert!(!parts[3].is_empty(), "%x must not be empty");
            assert!(!parts[4].is_empty(), "%X must not be empty");
            assert!(!parts[5].is_empty(), "%r must not be empty");
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    #[test]
    fn custom_time_style_respects_locale_env_and_falls_back_on_windows() {
        let dir = TempTestDir::new("time_locale_win");
        let file = dir.create_file("f.txt", b"x");
        set_mtime(&file, SAMPLE_SECS);

        let base = [
            "-l",
            "--no-extended",
            "--no-permissions",
            "--no-filesize",
            "--no-user",
        ];

        for (envs, expected) in [
            (&[("LANG", "C")][..], "Mon Monday Jul July f.txt\n"),
            (
                &[("LC_ALL", "C"), ("LC_TIME", "fr_FR.UTF-8")],
                "Mon Monday Jul July f.txt\n",
            ),
            (
                &[("LC_ALL", "not_a_real_locale_zz")],
                "Mon Monday Jul July f.txt\n",
            ),
        ] {
            let out = run_lez(
                &dir,
                envs,
                &[base.as_slice(), &["--time-style=+%a %A %b %B", "f.txt"]].concat(),
            );
            assert_eq!(out.status.code(), Some(0), "{envs:?}");
            assert_eq!(
                String::from_utf8(out.stdout).expect("UTF-8"),
                expected,
                "{envs:?}"
            );
        }

        let out_fr = run_lez(
            &dir,
            &[("LC_ALL", "fr_FR.UTF-8")],
            &[base.as_slice(), &["--time-style=+%A %B", "f.txt"]].concat(),
        );
        assert_eq!(out_fr.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_fr.stdout).expect("UTF-8"),
            "lundi juillet f.txt\n"
        );

        let out_de = run_lez(
            &dir,
            &[("LC_TIME", "de_DE.UTF-8"), ("LANG", "fr_FR.UTF-8")],
            &[base.as_slice(), &["--time-style=+%A %B", "f.txt"]].concat(),
        );
        assert_eq!(out_de.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_de.stdout).expect("UTF-8"),
            "Montag Juli f.txt\n"
        );

        let out_empty_all = run_lez(
            &dir,
            &[("LC_ALL", ""), ("LC_TIME", "fr_FR.UTF-8")],
            &[base.as_slice(), &["--time-style=+%A %B", "f.txt"]].concat(),
        );
        assert_eq!(out_empty_all.status.code(), Some(0));
        assert_eq!(
            String::from_utf8(out_empty_all.stdout).expect("UTF-8"),
            "lundi juillet f.txt\n"
        );
    }
}
