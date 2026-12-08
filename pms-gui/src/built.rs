//! When the daemon was built, for the settings' version: pmsd.exe's (beside this program) linker stamp (`pms::version::built_of`),
//! always UTC, and within the last week how long ago, roughly: "2 days, 1 hour ago", "2 minutes ago".

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use pms::lang::settings as s;

/// pmsd.exe's stamp, read once: it's the same file for as long as this program's open (an update closes it first).
fn stamp() -> Option<u64> {
    static STAMP: OnceLock<Option<u64>> = OnceLock::new();
    *STAMP.get_or_init(|| pms::version::built_of(&std::env::current_exe().ok()?.with_file_name("pmsd.exe")))
}

/// "Built 2026-12-05 03:38 UTC", and how long ago in brackets if it's within the week; None with no pmsd.exe beside this program.
pub(crate) fn line() -> Option<String> {
    let at = stamp()?;
    let date = pms::version::utc_text(at);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Some(match pms::version::ago(at, now) {
        Some(ago) => s::GENERAL_BUILT_AGO.with(&[("date", &date), ("ago", &fuzzy(ago))]),
        None => s::GENERAL_BUILT.with(&[("date", &date)]),
    })
}

/// Days and hours, hours and minutes, or minutes, ago (the bigger one alone if the smaller's none); just now, under a minute.
fn fuzzy((days, hours, minutes): (u64, u64, u64)) -> String {
    let day = |n: u64| if n == 1 { s::GENERAL_DAY_ONE.t().to_string() } else { s::GENERAL_DAYS.with(&[("n", &n)]) };
    let hour = |n: u64| if n == 1 { s::GENERAL_HOUR_ONE.t().to_string() } else { s::GENERAL_HOURS.with(&[("n", &n)]) };
    let minute = |n: u64| if n == 1 { s::GENERAL_MINUTE_ONE.t().to_string() } else { s::GENERAL_MINUTES.with(&[("n", &n)]) };
    let (bigger, smaller) = if days > 0 {
        (day(days), (hours > 0).then(|| hour(hours)))
    } else if hours > 0 {
        (hour(hours), (minutes > 0).then(|| minute(minutes)))
    } else if minutes > 0 {
        (minute(minutes), None)
    } else {
        return s::GENERAL_JUST_NOW.t().to_string();
    };
    let when = match smaller {
        Some(smaller) => s::GENERAL_AGO_TWO.with(&[("bigger", &bigger), ("smaller", &smaller)]),
        None => bigger,
    };
    s::GENERAL_AGO.with(&[("when", &when)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_ago_reads() {
        assert_eq!(fuzzy((2, 1, 30)), "2 days, 1 hour ago");
        assert_eq!(fuzzy((1, 0, 5)), "1 day ago");
        assert_eq!(fuzzy((0, 3, 1)), "3 hours, 1 minute ago");
        assert_eq!(fuzzy((0, 0, 2)), "2 minutes ago");
        assert_eq!(fuzzy((0, 0, 0)), "just now");
    }
}
