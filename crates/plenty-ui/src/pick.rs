//! The time picker and the date picker (Clock handover §12 item 6: "a time picker and a date picker in `plenty-ui`"),
//! drawn by the `TimePicker` and `DatePicker` dialogs. The dialog says which part moved and which way
//! (`stepped(part, by)`); these work out the new time or date and the words to show, so every app's pickers behave
//! the same. The 12 or 24-hour clock comes from the caller (`Region::use_24_hour`).
//!
//! ```
//! use plenty_ui::pick::{Time, Date};
//! let mut t = Time::new(23, 59);
//! t.step(Time::MINUTE, 1);
//! assert_eq!(t.shown(false).words, "11:00 pm", "minutes go round without moving the hour");
//! t.step(Time::HOUR, 1);
//! assert_eq!(t.shown(true).words, "00:00");
//! let mut d = Date::new(2027, 1, 31);
//! d.step(Date::MONTH, 1);
//! assert_eq!(d.shown().words, "Sunday 28 February 2027");
//! ```

use crate::when::{MONTHS, WEEKDAYS};
use crate::words::word;

/// The time of day in words: "6:05 am", or "06:05" in 24-hour time (the Standard §7). Out-of-range parts are taken
/// round the clock.
pub fn time_words(hour: u32, minute: u32, h24: bool) -> String {
    let (h, m) = (hour % 24, minute % 60);
    if h24 {
        format!("{h:02}:{m:02}")
    } else {
        format!("{}:{m:02} {}", twelve(h), half_word(h >= 12))
    }
}

/// The hour on a 12-hour clock: 0 and 12 are 12.
fn twelve(h: u32) -> u32 {
    if h.is_multiple_of(12) {
        12
    } else {
        h % 12
    }
}

fn half_word(pm: bool) -> &'static str {
    word(if pm {
        "plenty_core_pm"
    } else {
        "plenty_core_am"
    })
}

/// What the `TimePicker` shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeShown {
    /// The hour: "6" on a 12-hour clock, "06" in 24-hour time.
    pub hour: String,
    /// The minutes: "05".
    pub minute: String,
    /// After midday (the pm choice is chosen).
    pub pm: bool,
    /// The whole time in words, as spoken and shown elsewhere: "6:05 am" or "06:05".
    pub words: String,
}

/// A time being picked: hour 0 to 23, minute 0 to 59.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Time {
    /// 0 to 23.
    pub hour: u32,
    /// 0 to 59.
    pub minute: u32,
}

impl Time {
    /// The hour part, for `stepped(part, by)`.
    pub const HOUR: i32 = 0;
    /// The minute part.
    pub const MINUTE: i32 = 1;

    /// A time, taken round the clock if out of range.
    pub fn new(hour: u32, minute: u32) -> Time {
        Time {
            hour: hour % 24,
            minute: minute % 60,
        }
    }

    /// Moves one part by `by` (the dialog's arrows and keys give 1 or -1). Each part goes round on its own, as
    /// Android's pickers do: 59 minutes and one more is 00 of the same hour.
    pub fn step(&mut self, part: i32, by: i32) {
        match part {
            Time::HOUR => self.hour = wrap(self.hour, by, 24),
            Time::MINUTE => self.minute = wrap(self.minute, by, 60),
            _ => {}
        }
    }

    /// The am or pm choice on a 12-hour clock: keeps the hour on the clock face and moves it to that half.
    pub fn set_pm(&mut self, pm: bool) {
        let h = self.hour % 12;
        self.hour = if pm { h + 12 } else { h };
    }

    /// What the dialog shows.
    pub fn shown(&self, h24: bool) -> TimeShown {
        TimeShown {
            hour: if h24 {
                format!("{:02}", self.hour)
            } else {
                twelve(self.hour).to_string()
            },
            minute: format!("{:02}", self.minute),
            pm: self.hour >= 12,
            words: time_words(self.hour, self.minute, h24),
        }
    }
}

fn wrap(v: u32, by: i32, n: u32) -> u32 {
    let n = i64::from(n);
    u32::try_from((i64::from(v) + i64::from(by)).rem_euclid(n)).unwrap_or(0)
}

/// Whether a year is a leap year.
pub fn leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// How many days a month has (month 1 to 12; 0 for anything else).
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// The day of the week: 1 = Sunday .. 7 = Saturday (as `Region::first_day`).
pub fn weekday(y: i32, m: u32, d: u32) -> i32 {
    // days since 1 January 1970 (a Thursday), by Howard Hinnant's days_from_civil
    let y = i64::from(if m <= 2 { y - 1 } else { y });
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    i32::try_from((days + 4).rem_euclid(7)).unwrap_or(0) + 1
}

/// What the `DatePicker` shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateShown {
    /// The day of the month: "15".
    pub day: String,
    /// The month's name: "December".
    pub month: String,
    /// The year: "2026".
    pub year: String,
    /// The whole date in words: "Tuesday 15 December 2026".
    pub words: String,
}

/// A date being picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    /// The year (1900 to 9999).
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    /// 1 to the month's last day.
    pub day: u32,
}

impl Date {
    /// The day part, for `stepped(part, by)`.
    pub const DAY: i32 = 0;
    /// The month part.
    pub const MONTH: i32 = 1;
    /// The year part.
    pub const YEAR: i32 = 2;

    /// A date, brought into range (the year 1900 to 9999, the month 1 to 12, the day within the month).
    pub fn new(year: i32, month: u32, day: u32) -> Date {
        let year = year.clamp(1900, 9999);
        let month = month.clamp(1, 12);
        Date {
            year,
            month,
            day: day.clamp(1, days_in_month(year, month)),
        }
    }

    /// Moves one part by `by`. The day and the month go round on their own (31 and one more is 1 of the same
    /// month); a month or year without that day keeps the month's last day (31 January, a month on: 28 February).
    pub fn step(&mut self, part: i32, by: i32) {
        match part {
            Date::DAY => {
                self.day = wrap(self.day - 1, by, days_in_month(self.year, self.month)) + 1;
            }
            Date::MONTH => {
                self.month = wrap(self.month - 1, by, 12) + 1;
            }
            Date::YEAR => {
                self.year = self.year.saturating_add(by).clamp(1900, 9999);
            }
            _ => {}
        }
        self.day = self.day.clamp(1, days_in_month(self.year, self.month));
    }

    /// What the dialog shows.
    pub fn shown(&self) -> DateShown {
        let month = usize::try_from(self.month)
            .ok()
            .and_then(|m| MONTHS.get(m.wrapping_sub(1)))
            .copied()
            .unwrap_or("");
        let weekday = usize::try_from(weekday(self.year, self.month, self.day) - 1)
            .ok()
            .and_then(|i| WEEKDAYS.get(i))
            .copied()
            .unwrap_or("");
        DateShown {
            day: self.day.to_string(),
            month: month.to_string(),
            year: self.year.to_string(),
            words: format!("{weekday} {} {month} {}", self.day, self.year),
        }
    }
}

/// The order of the date picker's parts for a date format from Format (`Region::date_format`): day, month, year
/// for "dd/MM/yyyy"; month first for "MM/dd/yyyy"; year first for "yyyy-MM-dd". Each is [`Date::DAY`],
/// [`Date::MONTH`] or [`Date::YEAR`].
pub fn date_order(format: &str) -> [i32; 3] {
    match format.chars().find(|c| matches!(c, 'y' | 'M' | 'd')) {
        Some('y') => [Date::YEAR, Date::MONTH, Date::DAY],
        Some('M') => [Date::MONTH, Date::DAY, Date::YEAR],
        _ => [Date::DAY, Date::MONTH, Date::YEAR],
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn twelve_and_24_hour_words() {
        assert_eq!(time_words(0, 0, false), "12:00 am");
        assert_eq!(time_words(0, 0, true), "00:00");
        assert_eq!(time_words(12, 5, false), "12:05 pm");
        assert_eq!(time_words(6, 0, false), "6:00 am");
        assert_eq!(time_words(18, 30, false), "6:30 pm");
        assert_eq!(time_words(18, 30, true), "18:30");
        assert_eq!(time_words(23, 59, true), "23:59");
        assert_eq!(time_words(25, 61, true), "01:01");
        let s = Time::new(6, 5).shown(false);
        assert_eq!(
            (s.hour.as_str(), s.minute.as_str(), s.pm),
            ("6", "05", false)
        );
        let s = Time::new(6, 5).shown(true);
        assert_eq!((s.hour.as_str(), s.words.as_str()), ("06", "06:05"));
        let s = Time::new(0, 0).shown(false);
        assert_eq!((s.hour.as_str(), s.pm), ("12", false));
        assert!(Time::new(12, 0).shown(false).pm);
    }

    #[test]
    fn stepping_a_time() {
        let mut t = Time::new(0, 0);
        t.step(Time::HOUR, -1);
        assert_eq!(t, Time::new(23, 0));
        t.step(Time::MINUTE, -1);
        assert_eq!(t, Time::new(23, 59));
        t.step(Time::MINUTE, 1);
        assert_eq!(t, Time::new(23, 0));
        t.step(Time::HOUR, 1);
        assert_eq!(t, Time::new(0, 0));
        t.step(7, 1);
        assert_eq!(t, Time::new(0, 0));
        t.set_pm(true);
        assert_eq!(t.hour, 12);
        t.set_pm(true);
        assert_eq!(t.hour, 12);
        t.set_pm(false);
        assert_eq!(t.hour, 0);
        let mut t = Time::new(18, 15);
        t.set_pm(false);
        assert_eq!(t.hour, 6);
    }

    #[test]
    fn days_of_the_week_and_months() {
        assert_eq!(weekday(1970, 1, 1), 5, "a Thursday");
        assert_eq!(weekday(2026, 12, 15), 3, "a Tuesday");
        assert_eq!(weekday(2000, 2, 29), 3);
        assert_eq!(weekday(2027, 1, 3), 1, "a Sunday");
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2026, 13), 0);
        assert_eq!(
            Date::new(2026, 12, 15).shown().words,
            "Tuesday 15 December 2026"
        );
    }

    #[test]
    fn stepping_a_date() {
        let mut d = Date::new(2026, 12, 31);
        d.step(Date::DAY, 1);
        assert_eq!(d, Date::new(2026, 12, 1), "the day goes round in its month");
        d.step(Date::DAY, -1);
        assert_eq!(d.day, 31);
        d.step(Date::MONTH, 1);
        assert_eq!(
            (d.year, d.month),
            (2026, 1),
            "the month goes round in its year"
        );
        d.step(Date::MONTH, 1);
        assert_eq!((d.month, d.day), (2, 28));
        let mut leap = Date::new(2024, 2, 29);
        leap.step(Date::YEAR, 1);
        assert_eq!((leap.year, leap.day), (2025, 28));
        let mut low = Date::new(1900, 1, 1);
        low.step(Date::YEAR, -1);
        assert_eq!(low.year, 1900);
        assert_eq!(Date::new(3, 40, 99), Date::new(1900, 12, 31));
        assert_eq!(Date::new(2026, 0, 0), Date::new(2026, 1, 1));
    }

    #[test]
    fn date_parts_follow_the_format() {
        assert_eq!(
            date_order("dd/MM/yyyy"),
            [Date::DAY, Date::MONTH, Date::YEAR]
        );
        assert_eq!(
            date_order("MM/dd/yyyy"),
            [Date::MONTH, Date::DAY, Date::YEAR]
        );
        assert_eq!(
            date_order("yyyy-MM-dd"),
            [Date::YEAR, Date::MONTH, Date::DAY]
        );
        assert_eq!(date_order(""), [Date::DAY, Date::MONTH, Date::YEAR]);
    }
}
