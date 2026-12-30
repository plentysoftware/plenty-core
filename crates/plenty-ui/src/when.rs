//! Times and days in lists (Plenty Core 0.10.0; Calculator's History first): which group a moment falls in (Today,
//! Yesterday, Earlier this week, then by month), and how its time and day read. Moments are milliseconds since 1970;
//! `offset` is the phone's offset from UTC at that moment in milliseconds (`plenty_shell::zone`).
//!
//! ```
//! use plenty_ui::when::{group, label, time, day};
//! let now = 1_796_938_200_000; // Thursday 10 December 2026, 9:30 pm in UTC
//! assert_eq!(label(&group(now - 3_600_000, now, 0)), "Today");
//! assert_eq!(time(now, 0, false), "9:30 pm");
//! assert_eq!(time(now, 0, true), "21:30");
//! assert_eq!(day(now, now, 0), "Thursday 10 December");
//! ```

use crate::words::word;

pub(crate) const MONTHS: [&str; 12] = [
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
];
pub(crate) const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Which group of a list a moment falls in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Today.
    Today,
    /// Yesterday.
    Yesterday,
    /// Two to six days ago.
    ThisWeek,
    /// Earlier: its month and year.
    Month(i64, u32),
}

const DAY: i64 = 86_400_000;

fn local_day(ms: i64, offset: i64) -> i64 {
    (ms + offset).div_euclid(DAY)
}

/// Days since 1970 as (year, month, day): Howard Hinnant's civil-from-days.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The group `at` falls in, seen from `now`.
pub fn group(at: i64, now: i64, offset: i64) -> Group {
    let (a, n) = (local_day(at, offset), local_day(now, offset));
    match n - a {
        i64::MIN..=0 => Group::Today,
        1 => Group::Yesterday,
        2..=6 => Group::ThisWeek,
        _ => {
            let (y, m, _) = civil(a);
            Group::Month(y, m)
        }
    }
}

/// A group's label: "Today", "Yesterday", "Earlier this week", "November 2026".
pub fn label(g: &Group) -> String {
    match g {
        Group::Today => word("plenty_core_today").to_string(),
        Group::Yesterday => word("plenty_core_yesterday").to_string(),
        Group::ThisWeek => word("plenty_core_this_week").to_string(),
        Group::Month(y, m) => format!(
            "{} {y}",
            MONTHS
                .get((*m as usize).saturating_sub(1))
                .copied()
                .unwrap_or("")
        ),
    }
}

/// The time of day: "6:50 pm", or "18:50" in 24-hour time.
pub fn time(at: i64, offset: i64, h24: bool) -> String {
    let mins = (at + offset).rem_euclid(DAY) / 60_000;
    let (h, m) = (mins / 60, mins % 60);
    crate::pick::time_words(
        u32::try_from(h).unwrap_or(0),
        u32::try_from(m).unwrap_or(0),
        h24,
    )
}

/// The day short, for a chart's labels (Plenty Core 0.35.2, the statistics' week strip): "30 Nov".
///
/// ```
/// assert_eq!(plenty_ui::when::short_day(1_796_938_200_000, 0), "10 Dec");
/// ```
pub fn short_day(at: i64, offset: i64) -> String {
    let (_, m, d) = civil(local_day(at, offset));
    let month: String = MONTHS
        .get((m as usize).saturating_sub(1))
        .copied()
        .unwrap_or("")
        .chars()
        .take(3)
        .collect();
    format!("{d} {month}")
}

/// The day: "Thursday 10 December", with the year when it isn't this year's.
pub fn day(at: i64, now: i64, offset: i64) -> String {
    let d = local_day(at, offset);
    let (y, m, dd) = civil(d);
    let this_year = civil(local_day(now, offset)).0;
    let weekday = WEEKDAYS
        .get(((d + 4).rem_euclid(7)) as usize)
        .copied()
        .unwrap_or("");
    let month = MONTHS
        .get((m as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    if y == this_year {
        format!("{weekday} {dd} {month}")
    } else {
        format!("{weekday} {dd} {month} {y}")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn days_and_groups() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_797), (2026, 12, 10));
        assert_eq!(civil(-1), (1969, 12, 31));
        let now = 1_796_938_200_000;
        assert_eq!(group(now - DAY, now, 0), Group::Yesterday);
        assert_eq!(group(now - 3 * DAY, now, 0), Group::ThisWeek);
        assert_eq!(group(now - 40 * DAY, now, 0), Group::Month(2026, 10));
        assert_eq!(label(&Group::Month(2026, 10)), "October 2026");
        // Sydney in summer (UTC+11): 9:30 pm UTC on the 10th is 8:30 am on the 11th
        let syd = 11 * 3_600_000;
        assert_eq!(time(now, syd, false), "8:30 am");
        assert_eq!(day(now, now, syd), "Friday 11 December");
        assert_eq!(day(now - 400 * DAY, now, 0), "Wednesday 5 November 2025");
        assert_eq!(time(now - 21 * 3_600_000, 0, false), "12:30 am");
    }
}
