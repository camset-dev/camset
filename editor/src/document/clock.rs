//! Time in words: the stamps the camera writes into a file's header and the editor writes into its own files'
//! names (YYYYMMDD_HHMMSS), and spans of time as the window and the web page say them.


/// A span of time in words: "5 seconds", "a minute", "three minutes".
pub(crate) fn duration_words(secs: u32) -> String {
    match (secs, secs % 60, secs / 60) {
        (1, _, _) => "1 second".into(),
        (s, _, 0) => format!("{s} seconds"),
        (_, 0, 1) => "a minute".into(),
        (_, 0, 2) => "two minutes".into(),
        (_, 0, 3) => "three minutes".into(),
        (_, 0, m) => format!("{m} minutes"),
        (s, _, _) => format!("{s} seconds"),
    }
}

/// Local time as YYYYMMDD_HHMMSS, the same form the camera writes into the file header.
pub(crate) fn local_stamp() -> String {
    stamp_of(std::time::SystemTime::now())
}

/// A moment as a local YYYYMMDD_HHMMSS stamp, as the camera's own is (UTC where local time is not available).
/// Caches the formatted stamp within the same wall-clock second to avoid repeated OS timezone syscalls per frame.
pub(crate) fn stamp_of(when: std::time::SystemTime) -> String {
    let secs = when.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    std::thread_local! {
        static STAMP_CACHE: std::cell::RefCell<Option<(u64, String)>> = const { std::cell::RefCell::new(None) };
    }
    STAMP_CACHE.with(|cache| {
        if let Some((cached_secs, ref cached_str)) = *cache.borrow() {
            if cached_secs == secs {
                return cached_str.clone();
            }
        }
        let formatted = {
            #[cfg(unix)]
            {
                let t = secs as libc::time_t;
                let mut tm: libc::tm = unsafe { std::mem::zeroed() };
                unsafe { libc::localtime_r(&t, &mut tm) };
                format!("{:04}{:02}{:02}_{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
            }
            #[cfg(not(unix))]
            {
                #[cfg(windows)]
                if let Some((y, mo, d, h, mi, s)) = windows_local(secs) {
                    format!("{y:04}{mo:02}{d:02}_{h:02}{mi:02}{s:02}")
                } else {
                    utc_stamp(secs)
                }
                #[cfg(not(windows))]
                {
                    utc_stamp(secs)
                }
            }
        };
        *cache.borrow_mut() = Some((secs, formatted.clone()));
        formatted
    })
}

/// Windows' date and time fields (its SYSTEMTIME).
#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct WinSystemTime { year: u16, month: u16, day_of_week: u16, day: u16, hour: u16, minute: u16, second: u16, milliseconds: u16 }

/// Seconds since 1970 as this computer's local date and time on Windows (year, month, day, hour, minute, second),
/// with the daylight saving of that day; None where Windows cannot say. By Windows' own time zone setting, not the C
/// library's `localtime`, which a TZ variable holding a zone's name (an "Area/City" one, as some shells set) turns to UTC.
#[cfg(windows)]
fn windows_local(secs: u64) -> Option<(u16, u16, u16, u16, u16, u16)> {
    // kernel32's two calls, declared here: no crate for them
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToSystemTime(file_time: *const u64, system_time: *mut WinSystemTime) -> i32;
        fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, universal: *const WinSystemTime, local: *mut WinSystemTime) -> i32;
    }
    // a FILETIME: 100 ns steps since 1601, its two 32-bit halves low first, which a u64 is on every Windows there is
    let ticks = secs.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let (mut utc, mut local) = (WinSystemTime::default(), WinSystemTime::default());
    // SAFETY: each pointer is to a value of the size and layout the call reads or fills, alive for the call; a null
    // zone means the computer's own
    let ok = unsafe { FileTimeToSystemTime(&ticks, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0 };
    let _ = (local.day_of_week, local.milliseconds);
    ok.then_some((local.year, local.month, local.day, local.hour, local.minute, local.second))
}

/// A YYYYMMDD_HHMMSS stamp (a file's header, or this computer's local time) in words, the one way a time is shown:
/// "17:44" on the day `now` (a local stamp) names, else "1 Jan 2026 at 00:00". Anything that is not such a stamp is
/// given as it is.
pub(crate) fn when_words_at(stamp: &str, now: &str) -> String {
    // by `get`, not by slicing: a hand-edited stamp with a non-ASCII character is shown as it is, never a crash
    let num = |a: usize, b: usize| stamp.get(a..b).filter(|t| t.bytes().all(|c| c.is_ascii_digit())).and_then(|t| t.parse::<usize>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi)) = (num(0, 4), num(4, 6), num(6, 8), num(9, 11), num(11, 13)) else { return stamp.to_string() };
    if stamp.get(8..9) != Some("_") || !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 {
        return stamp.to_string();
    }
    if stamp.get(0..8) == now.get(0..8) {
        return format!("{h:02}:{mi:02}");
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d} {} {y} at {h:02}:{mi:02}", MONTHS[mo - 1])
}

/// `when_words`, with the stamp itself after it when `raw` (Expert mode): "1 Jan 2026 at 00:00 (20260101_000000)".
pub(crate) fn stamp_in_words(stamp: &str, raw: bool) -> String {
    let w = when_words(stamp);
    if raw && w != stamp { format!("{w} ({stamp})") } else { w }
}

/// `when_words_at` against this computer's clock now.
pub(crate) fn when_words(stamp: &str) -> String {
    when_words_at(stamp, &local_stamp())
}

/// This computer's local time for the names of the files the editor keeps: "2026-11-05_17-44-05".
pub(crate) fn file_stamp() -> String {
    let s = local_stamp();
    match (s.get(0..4), s.get(4..6), s.get(6..8), s.get(9..11), s.get(11..13), s.get(13..15)) {
        (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) => format!("{y}-{mo}-{d}_{h}-{mi}-{se}"),
        _ => s,
    }
}

/// A span of minutes in words: "35 minutes", "12 hours", "2 days and 3 hours".
pub(crate) fn minutes_words(m: i64) -> String {
    let (days, hours, mins) = (m / 1440, (m % 1440) / 60, m % 60);
    let unit = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match (days, hours, mins) {
        (0, 0, mi) => unit(mi, "minute"),
        (0, h, 0) => unit(h, "hour"),
        (0, h, mi) => format!("{} and {}", unit(h, "hour"), unit(mi, "minute")),
        (d, 0, _) => unit(d, "day"),
        (d, h, _) => format!("{} and {}", unit(d, "day"), unit(h, "hour")),
    }
}

/// Minutes represented by a YYYYMMDD_HHMMSS stamp (for comparing two stamps); None for a text that is not one.
pub(crate) fn stamp_minutes(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 15 || b[8] != b'_' { return None; }
    let n = |a: usize, l: usize| s.get(a..a + l)?.parse::<i64>().ok();
    let (y, mo, d, h, mi) = (n(0, 4)?, n(4, 2)?, n(6, 2)?, n(9, 2)?, n(11, 2)?);
    // days from civil (Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400); let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12; let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 1440 + h * 60 + mi)
}

/// A moment as a UTC YYYYMMDD_HHMMSS stamp, where local time is not available.
#[cfg(any(not(unix), test))]
fn utc_stamp(secs: u64) -> String {
    // civil date from days since the epoch (Howard Hinnant's algorithm)
    let days = (secs / 86400) as i64; let (h, m, s) = ((secs % 86400) / 3600, (secs % 3600) / 60, secs % 60);
    let z = days + 719468; let era = z.div_euclid(146097); let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1; let mo = if mp < 10 { mp + 3 } else { mp - 9 }; let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}{mo:02}{d:02}_{h:02}{m:02}{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamp_handles_epoch_leap_day_and_non_leap_century() {
        assert_eq!(utc_stamp(0), "19700101_000000");
        // 2024-02-29 12:34:56 UTC
        assert_eq!(utc_stamp(1709210096), "20240229_123456");
        // 2100 is not a leap year: 2100-03-01 00:00:00 UTC
        assert_eq!(utc_stamp(4107542400), "21000301_000000");
        // 2026-11-25 18:05:09 UTC
        assert_eq!(utc_stamp(1795629909), "20261125_180509");
    }

    #[test]
    fn words_and_minutes_format_and_reject_malformed_stamps() {
        assert_eq!(when_words_at("20261125_174400", "20261125_090000"), "17:44");
        assert_eq!(when_words_at("20261124_080500", "20261125_090000"), "24 Nov 2026 at 08:05");
        assert_eq!(when_words_at("bad-stamp", "20261125_090000"), "bad-stamp");
        assert_eq!(duration_words(1), "1 second");
        assert_eq!(duration_words(120), "two minutes");
        assert_eq!(minutes_words(1505), "1 day and 1 hour");
        assert_eq!(stamp_minutes("20261125_000000"), stamp_minutes("20261124_000000").map(|m| m + 1440));
        assert_eq!(stamp_minutes("short"), None);
    }
}
