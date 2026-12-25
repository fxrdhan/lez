// SPDX-FileCopyrightText: 2026 fxrdhan
// SPDX-License-Identifier: EUPL-1.2

//! OS-native time locale data for `default` and custom `--time-style=+FORMAT`
//! timestamp formatting.
//!
//! Avoids `locale::Time::load_user_locale()` because `locale 0.2.2`:
//! - returns `day_names` (abbreviated) from `long_day_name()`;
//! - reads `/usr/share/locale/<name>/LC_TIME` files on macOS with reversed
//!   `LC_TIME`/`LC_ALL` precedence, ignores `LC_ALL=C`, and panics on non-UTF-8
//!   files such as `fr_FR.ISO8859-1`;
//! - returns nothing on Windows and iOS.
//!
//! Instead, Unix targets query `newlocale(LC_TIME_MASK, ...)` + `nl_langinfo_l`
//! and Windows queries `GetLocaleInfoEx`. Any unknown locale, non-UTF-8 data,
//! or template using unsupported modifiers falls back cleanly to English/POSIX.

use std::borrow::Cow;

use crate::output::strftime;

/// POSIX `%c` template.
pub const DEFAULT_DATE_TIME_FMT: &str = "%a %b %e %H:%M:%S %Y";
/// POSIX `%x` / `%D` template.
pub const DEFAULT_DATE_FMT: &str = "%m/%d/%y";
/// POSIX `%X` / `%T` template.
pub const DEFAULT_TIME_FMT: &str = "%H:%M:%S";
/// POSIX `%r` template.
pub const DEFAULT_AMPM_TIME_FMT: &str = "%I:%M:%S %p";

/// Localized names and composite templates used when formatting timestamps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeLocale {
    pub short_months: [Cow<'static, str>; 12],
    pub long_months: [Cow<'static, str>; 12],
    /// Weekday names starting at Sunday (`0`) through Saturday (`6`).
    pub short_weekdays: [Cow<'static, str>; 7],
    /// Full weekday names starting at Sunday (`0`) through Saturday (`6`).
    pub long_weekdays: [Cow<'static, str>; 7],
    /// `[AM, PM]` designators.
    pub am_pm: [Cow<'static, str>; 2],
    pub date_time_fmt: Cow<'static, str>,
    pub date_fmt: Cow<'static, str>,
    pub time_fmt: Cow<'static, str>,
    pub ampm_time_fmt: Cow<'static, str>,
}

impl TimeLocale {
    /// Zero-allocation English / POSIX locale.
    pub const ENGLISH: Self = Self {
        short_months: [
            Cow::Borrowed("Jan"),
            Cow::Borrowed("Feb"),
            Cow::Borrowed("Mar"),
            Cow::Borrowed("Apr"),
            Cow::Borrowed("May"),
            Cow::Borrowed("Jun"),
            Cow::Borrowed("Jul"),
            Cow::Borrowed("Aug"),
            Cow::Borrowed("Sep"),
            Cow::Borrowed("Oct"),
            Cow::Borrowed("Nov"),
            Cow::Borrowed("Dec"),
        ],
        long_months: [
            Cow::Borrowed("January"),
            Cow::Borrowed("February"),
            Cow::Borrowed("March"),
            Cow::Borrowed("April"),
            Cow::Borrowed("May"),
            Cow::Borrowed("June"),
            Cow::Borrowed("July"),
            Cow::Borrowed("August"),
            Cow::Borrowed("September"),
            Cow::Borrowed("October"),
            Cow::Borrowed("November"),
            Cow::Borrowed("December"),
        ],
        short_weekdays: [
            Cow::Borrowed("Sun"),
            Cow::Borrowed("Mon"),
            Cow::Borrowed("Tue"),
            Cow::Borrowed("Wed"),
            Cow::Borrowed("Thu"),
            Cow::Borrowed("Fri"),
            Cow::Borrowed("Sat"),
        ],
        long_weekdays: [
            Cow::Borrowed("Sunday"),
            Cow::Borrowed("Monday"),
            Cow::Borrowed("Tuesday"),
            Cow::Borrowed("Wednesday"),
            Cow::Borrowed("Thursday"),
            Cow::Borrowed("Friday"),
            Cow::Borrowed("Saturday"),
        ],
        am_pm: [Cow::Borrowed("AM"), Cow::Borrowed("PM")],
        date_time_fmt: Cow::Borrowed(DEFAULT_DATE_TIME_FMT),
        date_fmt: Cow::Borrowed(DEFAULT_DATE_FMT),
        time_fmt: Cow::Borrowed(DEFAULT_TIME_FMT),
        ampm_time_fmt: Cow::Borrowed(DEFAULT_AMPM_TIME_FMT),
    };

    /// Owned copy of [`Self::ENGLISH`].
    #[must_use]
    pub const fn english() -> Self {
        Self::ENGLISH
    }

    /// Loads the time locale from the host OS, using `override_name` when
    /// supplied (the first non-empty entry of `LC_ALL`, `LC_TIME`, `LANG`).
    /// Falls back to [`Self::ENGLISH`] when the locale is unsupported or
    /// contains non-UTF-8 text.
    #[must_use]
    pub fn from_system(override_name: Option<&str>) -> Self {
        system_time_locale(override_name)
            .map(Self::sanitized)
            .unwrap_or_else(Self::english)
    }

    /// Abbreviated month name (`0` = January .. `11` = December).
    #[must_use]
    pub fn short_month_name(&self, months_from_january: usize) -> &str {
        self.short_months
            .get(months_from_january)
            .map_or("", Cow::as_ref)
    }

    /// Full month name (`0` = January .. `11` = December).
    #[must_use]
    pub fn long_month_name(&self, months_from_january: usize) -> &str {
        self.long_months
            .get(months_from_january)
            .map_or("", Cow::as_ref)
    }

    /// Abbreviated weekday name (`0` = Sunday .. `6` = Saturday).
    #[must_use]
    pub fn short_day_name(&self, days_from_sunday: usize) -> &str {
        self.short_weekdays
            .get(days_from_sunday)
            .map_or("", Cow::as_ref)
    }

    /// Full weekday name (`0` = Sunday .. `6` = Saturday).
    #[must_use]
    pub fn long_day_name(&self, days_from_sunday: usize) -> &str {
        self.long_weekdays
            .get(days_from_sunday)
            .map_or("", Cow::as_ref)
    }

    /// AM (`false`) or PM (`true`) designator.
    #[must_use]
    pub fn am_pm_name(&self, is_pm: bool) -> &str {
        if is_pm {
            &self.am_pm[1]
        } else {
            &self.am_pm[0]
        }
    }

    /// Resets any empty or unsupported composite template (`%x`, `%X`, `%r`,
    /// `%c`) to its POSIX default while keeping all localized names intact.
    #[must_use]
    fn sanitized(mut self) -> Self {
        let bad_date =
            self.date_fmt.is_empty() || strftime::validate_with_locale("%x", &self).is_err();
        let bad_time =
            self.time_fmt.is_empty() || strftime::validate_with_locale("%X", &self).is_err();
        if bad_date {
            self.date_fmt = Cow::Borrowed(DEFAULT_DATE_FMT);
        }
        if bad_time {
            self.time_fmt = Cow::Borrowed(DEFAULT_TIME_FMT);
        }
        if self.ampm_time_fmt.is_empty() || strftime::validate_with_locale("%r", &self).is_err() {
            self.ampm_time_fmt = Cow::Borrowed(DEFAULT_AMPM_TIME_FMT);
        }
        if self.date_time_fmt.is_empty() || strftime::validate_with_locale("%c", &self).is_err() {
            self.date_time_fmt = Cow::Borrowed(DEFAULT_DATE_TIME_FMT);
        }
        self
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd"
))]
fn system_time_locale(override_name: Option<&str>) -> Option<TimeLocale> {
    use std::ffi::{CStr, CString};

    // libc 0.2.192 omits `nl_langinfo_l` on Apple targets even though macOS
    // and iOS `<xlocale/_langinfo.h>` export it.
    #[cfg(target_vendor = "apple")]
    unsafe extern "C" {
        fn nl_langinfo_l(item: libc::nl_item, loc: libc::locale_t) -> *mut libc::c_char;
    }
    #[cfg(not(target_vendor = "apple"))]
    use libc::nl_langinfo_l;

    struct LocaleGuard(libc::locale_t);

    impl Drop for LocaleGuard {
        fn drop(&mut self) {
            // SAFETY: `self.0` was returned non-null by `newlocale` and is not
            // used after this guard drops.
            unsafe {
                libc::freelocale(self.0);
            }
        }
    }

    let query_text = |loc: libc::locale_t, item: libc::nl_item, allow_empty: bool| {
        // SAFETY: `loc` is a valid locale handle kept alive by `LocaleGuard`,
        // and `nl_langinfo_l` returns null or a NUL-terminated string valid
        // until `loc` is freed.
        let ptr = unsafe { nl_langinfo_l(item, loc) };
        if ptr.is_null() {
            return None;
        }
        // SAFETY: `ptr` is checked non-null above and points to a
        // NUL-terminated C string owned by `loc`.
        let text = unsafe { CStr::from_ptr(ptr) }.to_str().ok()?;
        if !allow_empty && text.is_empty() {
            return None;
        }
        Some(text.to_owned())
    };

    let c_name = match override_name {
        Some(name) => Some(CString::new(name).ok()?),
        None => None,
    };
    let name_ptr = c_name.as_deref().map_or(c"".as_ptr(), CStr::as_ptr);

    // SAFETY: `name_ptr` is a valid NUL-terminated string (either `""` for the
    // process environment or the caller's override), and a null base requests
    // a fresh locale object owned by `LocaleGuard`.
    let raw = unsafe { libc::newlocale(libc::LC_TIME_MASK, name_ptr, std::ptr::null_mut()) };
    if raw.is_null() {
        return None;
    }
    let guard = LocaleGuard(raw);

    let short_month_items = [
        libc::ABMON_1,
        libc::ABMON_2,
        libc::ABMON_3,
        libc::ABMON_4,
        libc::ABMON_5,
        libc::ABMON_6,
        libc::ABMON_7,
        libc::ABMON_8,
        libc::ABMON_9,
        libc::ABMON_10,
        libc::ABMON_11,
        libc::ABMON_12,
    ];
    let long_month_items = [
        libc::MON_1,
        libc::MON_2,
        libc::MON_3,
        libc::MON_4,
        libc::MON_5,
        libc::MON_6,
        libc::MON_7,
        libc::MON_8,
        libc::MON_9,
        libc::MON_10,
        libc::MON_11,
        libc::MON_12,
    ];
    let short_day_items = [
        libc::ABDAY_1,
        libc::ABDAY_2,
        libc::ABDAY_3,
        libc::ABDAY_4,
        libc::ABDAY_5,
        libc::ABDAY_6,
        libc::ABDAY_7,
    ];
    let long_day_items = [
        libc::DAY_1,
        libc::DAY_2,
        libc::DAY_3,
        libc::DAY_4,
        libc::DAY_5,
        libc::DAY_6,
        libc::DAY_7,
    ];

    let query_array = |items: &[libc::nl_item]| -> Option<Vec<Cow<'static, str>>> {
        items
            .iter()
            .map(|&item| query_text(guard.0, item, false).map(Cow::Owned))
            .collect()
    };

    let short_months: [Cow<'static, str>; 12] = query_array(&short_month_items)?.try_into().ok()?;
    let long_months: [Cow<'static, str>; 12] = query_array(&long_month_items)?.try_into().ok()?;
    let short_weekdays: [Cow<'static, str>; 7] = query_array(&short_day_items)?.try_into().ok()?;
    let long_weekdays: [Cow<'static, str>; 7] = query_array(&long_day_items)?.try_into().ok()?;

    // Empty AM/PM strings are valid in 24-hour locales such as glibc `de_DE.UTF-8`.
    let am = Cow::Owned(query_text(guard.0, libc::AM_STR, true)?);
    let pm = Cow::Owned(query_text(guard.0, libc::PM_STR, true)?);

    let template = |item: libc::nl_item, fallback: &'static str| -> Cow<'static, str> {
        query_text(guard.0, item, true).map_or(Cow::Borrowed(fallback), Cow::Owned)
    };

    Some(TimeLocale {
        short_months,
        long_months,
        short_weekdays,
        long_weekdays,
        am_pm: [am, pm],
        date_time_fmt: template(libc::D_T_FMT, DEFAULT_DATE_TIME_FMT),
        date_fmt: template(libc::D_FMT, DEFAULT_DATE_FMT),
        time_fmt: template(libc::T_FMT, DEFAULT_TIME_FMT),
        ampm_time_fmt: template(libc::T_FMT_AMPM, DEFAULT_AMPM_TIME_FMT),
    })
}

#[cfg(any(windows, test))]
fn is_posix_locale(name: &str) -> bool {
    matches!(name, "C" | "POSIX") || name.starts_with("C.") || name.starts_with("POSIX.")
}

#[cfg(any(windows, test))]
fn posix_to_windows_locale(name: &str) -> Option<String> {
    let without_encoding = name.split_once('.').map_or(name, |(prefix, _)| prefix);
    let base = without_encoding
        .split_once('@')
        .map_or(without_encoding, |(prefix, _)| prefix);
    if base.is_empty() || !base.is_ascii() {
        return None;
    }
    Some(base.replace('_', "-"))
}

#[cfg(windows)]
fn system_time_locale(override_name: Option<&str>) -> Option<TimeLocale> {
    use windows_sys::Win32::Globalization::{
        GetLocaleInfoEx, IsValidLocaleName, LOCALE_S1159, LOCALE_S2359, LOCALE_SABBREVDAYNAME1,
        LOCALE_SABBREVDAYNAME2, LOCALE_SABBREVDAYNAME3, LOCALE_SABBREVDAYNAME4,
        LOCALE_SABBREVDAYNAME5, LOCALE_SABBREVDAYNAME6, LOCALE_SABBREVDAYNAME7,
        LOCALE_SABBREVMONTHNAME1, LOCALE_SABBREVMONTHNAME2, LOCALE_SABBREVMONTHNAME3,
        LOCALE_SABBREVMONTHNAME4, LOCALE_SABBREVMONTHNAME5, LOCALE_SABBREVMONTHNAME6,
        LOCALE_SABBREVMONTHNAME7, LOCALE_SABBREVMONTHNAME8, LOCALE_SABBREVMONTHNAME9,
        LOCALE_SABBREVMONTHNAME10, LOCALE_SABBREVMONTHNAME11, LOCALE_SABBREVMONTHNAME12,
        LOCALE_SDAYNAME1, LOCALE_SDAYNAME2, LOCALE_SDAYNAME3, LOCALE_SDAYNAME4, LOCALE_SDAYNAME5,
        LOCALE_SDAYNAME6, LOCALE_SDAYNAME7, LOCALE_SMONTHNAME1, LOCALE_SMONTHNAME2,
        LOCALE_SMONTHNAME3, LOCALE_SMONTHNAME4, LOCALE_SMONTHNAME5, LOCALE_SMONTHNAME6,
        LOCALE_SMONTHNAME7, LOCALE_SMONTHNAME8, LOCALE_SMONTHNAME9, LOCALE_SMONTHNAME10,
        LOCALE_SMONTHNAME11, LOCALE_SMONTHNAME12,
    };

    let wide_name = match override_name {
        Some(name) if is_posix_locale(name) => return Some(TimeLocale::english()),
        Some(name) => {
            let tag = posix_to_windows_locale(name)?;
            let wide: Vec<u16> = tag.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is a valid NUL-terminated UTF-16 string alive
            // for this call and all `GetLocaleInfoEx` calls below.
            let valid = unsafe { IsValidLocaleName(wide.as_ptr()) };
            if valid == 0 {
                return None;
            }
            Some(wide)
        }
        None => None,
    };
    let locale_ptr = wide_name.as_ref().map_or(std::ptr::null(), Vec::as_ptr);

    let query = |kind: u32, allow_empty: bool| -> Option<String> {
        // SAFETY: passing null buffer with length 0 queries the required
        // UTF-16 length including the trailing NUL; `locale_ptr` is null
        // (user default) or points to a NUL-terminated UTF-16 string.
        let needed = unsafe { GetLocaleInfoEx(locale_ptr, kind, std::ptr::null_mut(), 0) };
        let needed = usize::try_from(needed).ok().filter(|&n| n > 0)?;
        let mut buffer = vec![0_u16; needed];
        // SAFETY: `buffer` holds `needed` UTF-16 code units matching `cchData`,
        // and `locale_ptr` stays valid throughout the call.
        let written = unsafe {
            GetLocaleInfoEx(
                locale_ptr,
                kind,
                buffer.as_mut_ptr(),
                i32::try_from(needed).ok()?,
            )
        };
        let written = usize::try_from(written).ok().filter(|&n| n > 0)?;
        let text = String::from_utf16(buffer.get(..written - 1)?).ok()?;
        if !allow_empty && text.is_empty() {
            return None;
        }
        Some(text)
    };

    let short_month_items = [
        LOCALE_SABBREVMONTHNAME1,
        LOCALE_SABBREVMONTHNAME2,
        LOCALE_SABBREVMONTHNAME3,
        LOCALE_SABBREVMONTHNAME4,
        LOCALE_SABBREVMONTHNAME5,
        LOCALE_SABBREVMONTHNAME6,
        LOCALE_SABBREVMONTHNAME7,
        LOCALE_SABBREVMONTHNAME8,
        LOCALE_SABBREVMONTHNAME9,
        LOCALE_SABBREVMONTHNAME10,
        LOCALE_SABBREVMONTHNAME11,
        LOCALE_SABBREVMONTHNAME12,
    ];
    let long_month_items = [
        LOCALE_SMONTHNAME1,
        LOCALE_SMONTHNAME2,
        LOCALE_SMONTHNAME3,
        LOCALE_SMONTHNAME4,
        LOCALE_SMONTHNAME5,
        LOCALE_SMONTHNAME6,
        LOCALE_SMONTHNAME7,
        LOCALE_SMONTHNAME8,
        LOCALE_SMONTHNAME9,
        LOCALE_SMONTHNAME10,
        LOCALE_SMONTHNAME11,
        LOCALE_SMONTHNAME12,
    ];
    // Windows numbers Monday as `1` through Sunday as `7`; `TimeLocale`
    // indexes Sunday as `0` through Saturday as `6`.
    let short_day_items = [
        LOCALE_SABBREVDAYNAME7,
        LOCALE_SABBREVDAYNAME1,
        LOCALE_SABBREVDAYNAME2,
        LOCALE_SABBREVDAYNAME3,
        LOCALE_SABBREVDAYNAME4,
        LOCALE_SABBREVDAYNAME5,
        LOCALE_SABBREVDAYNAME6,
    ];
    let long_day_items = [
        LOCALE_SDAYNAME7,
        LOCALE_SDAYNAME1,
        LOCALE_SDAYNAME2,
        LOCALE_SDAYNAME3,
        LOCALE_SDAYNAME4,
        LOCALE_SDAYNAME5,
        LOCALE_SDAYNAME6,
    ];

    let query_array = |items: &[u32]| -> Option<Vec<Cow<'static, str>>> {
        items
            .iter()
            .map(|&item| query(item, false).map(Cow::Owned))
            .collect()
    };

    let short_months: [Cow<'static, str>; 12] = query_array(&short_month_items)?.try_into().ok()?;
    let long_months: [Cow<'static, str>; 12] = query_array(&long_month_items)?.try_into().ok()?;
    let short_weekdays: [Cow<'static, str>; 7] = query_array(&short_day_items)?.try_into().ok()?;
    let long_weekdays: [Cow<'static, str>; 7] = query_array(&long_day_items)?.try_into().ok()?;
    let am = Cow::Owned(query(LOCALE_S1159, true)?);
    let pm = Cow::Owned(query(LOCALE_S2359, true)?);

    // Keep POSIX templates on Windows so `%c`, `%v`, and `%r` pick up the
    // localized day, month, and AM/PM names.
    Some(TimeLocale {
        short_months,
        long_months,
        short_weekdays,
        long_weekdays,
        am_pm: [am, pm],
        date_time_fmt: Cow::Borrowed(DEFAULT_DATE_TIME_FMT),
        date_fmt: Cow::Borrowed(DEFAULT_DATE_FMT),
        time_fmt: Cow::Borrowed(DEFAULT_TIME_FMT),
        ampm_time_fmt: Cow::Borrowed(DEFAULT_AMPM_TIME_FMT),
    })
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd"
)))]
fn system_time_locale(_override_name: Option<&str>) -> Option<TimeLocale> {
    None
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn posix_locale_detection() {
        assert!(is_posix_locale("C"));
        assert!(is_posix_locale("POSIX"));
        assert!(is_posix_locale("C.UTF-8"));
        assert!(is_posix_locale("POSIX.UTF-8"));
        assert!(!is_posix_locale("en_US.UTF-8"));
        assert!(!is_posix_locale("fr_FR.UTF-8"));
        assert!(!is_posix_locale("Catalan"));
    }

    #[test]
    fn posix_to_windows_locale_conversion() {
        assert_eq!(
            posix_to_windows_locale("fr_FR.UTF-8").as_deref(),
            Some("fr-FR")
        );
        assert_eq!(
            posix_to_windows_locale("sr_RS.UTF-8@latin").as_deref(),
            Some("sr-RS")
        );
        assert_eq!(
            posix_to_windows_locale("sr_RS@latin").as_deref(),
            Some("sr-RS")
        );
        assert_eq!(posix_to_windows_locale("de_DE").as_deref(), Some("de-DE"));
        assert_eq!(posix_to_windows_locale(""), None);
        assert_eq!(posix_to_windows_locale(".UTF-8"), None);
        assert_eq!(posix_to_windows_locale("@latin"), None);
        assert_eq!(posix_to_windows_locale("fr_FR\u{00e9}"), None);
    }

    #[test]
    fn sanitized_resets_only_unsupported_or_empty_templates() {
        let mut locale = TimeLocale::english();
        locale.short_weekdays[1] = Cow::Borrowed("lun.");
        locale.date_fmt = Cow::Borrowed("%Oy/%Om/%Oe");
        locale.time_fmt = Cow::Borrowed("%H:%M:%S");
        locale.ampm_time_fmt = Cow::Borrowed("");
        locale.date_time_fmt = Cow::Borrowed("%Ey %Y");

        let clean = locale.sanitized();
        assert_eq!(clean.short_day_name(1), "lun.");
        assert_eq!(clean.date_fmt, DEFAULT_DATE_FMT);
        assert_eq!(clean.time_fmt, "%H:%M:%S");
        assert_eq!(clean.ampm_time_fmt, DEFAULT_AMPM_TIME_FMT);
        assert_eq!(clean.date_time_fmt, DEFAULT_DATE_TIME_FMT);
    }

    #[test]
    fn sanitized_breaks_direct_and_mutual_template_cycles() {
        let mut direct = TimeLocale::english();
        direct.date_time_fmt = Cow::Borrowed("%c");
        assert_eq!(direct.sanitized().date_time_fmt, DEFAULT_DATE_TIME_FMT);

        let mut mutual = TimeLocale::english();
        mutual.date_fmt = Cow::Borrowed("%X");
        mutual.time_fmt = Cow::Borrowed("%x");
        let clean = mutual.sanitized();
        assert_eq!(clean.date_fmt, DEFAULT_DATE_FMT);
        assert_eq!(clean.time_fmt, DEFAULT_TIME_FMT);
    }
}
