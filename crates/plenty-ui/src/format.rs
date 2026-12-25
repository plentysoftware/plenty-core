//! Numbers, times and dates for people (Plenty Core 0.34.8; the redesign's pages 14, 18 and 29, the look audit's rows
//! 24, 39, 59 and 60): durations as "2 h 18 min" and "4 min 5 s" (and in full words for a screen reader), dates
//! without the year ("29 August"), the time in 12 or 24 hours, counts with marks ("2,500") and plurals that agree
//! ("1 person", "2,500 people"). Every app shows these, never a raw value: [`looks_raw`] is the check an app's tests
//! run on what it shows (seconds, ISO dates, a long number without its marks).
//!
//! ```
//! use plenty_ui::format::{count, day_month, duration, plural, time};
//! assert_eq!(duration(8_280), "2 h 18 min");
//! assert_eq!(duration(245), "4 min 5 s");
//! assert_eq!(day_month(8, 29), "29 August");
//! assert_eq!(time(15, 32, false), "3:32 pm");
//! assert_eq!(count(2_500), "2,500");
//! assert_eq!(plural(1, "person", "people"), "1 person");
//! assert_eq!(plural(2_500, "contact", "contacts"), "2,500 contacts");
//! ```

use crate::when::MONTHS;

/// How long, short, for a list ("2 h 18 min", "12 min", "4 min 5 s", "38 s"): seconds only under an hour, and only
/// when they aren't 0; under a minute, the seconds alone.
pub fn duration(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3_600, (seconds % 3_600) / 60, seconds % 60);
    match (h, m, s) {
        (0, 0, s) => format!("{s} s"),
        (0, m, 0) => format!("{m} min"),
        (0, m, s) => format!("{m} min {s} s"),
        (h, 0, _) => format!("{h} h"),
        (h, m, _) => format!("{h} h {m} min"),
    }
}

/// How long, in full words for a screen reader ("2 hours 18 minutes", "4 minutes 5 seconds", "1 second").
pub fn duration_spoken(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3_600, (seconds % 3_600) / 60, seconds % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(plural(h, "hour", "hours"));
    }
    if m > 0 {
        parts.push(plural(m, "minute", "minutes"));
    }
    if h == 0 && (s > 0 || m == 0) {
        parts.push(plural(s, "second", "seconds"));
    }
    parts.join(" ")
}

/// A date without its year ("29 August"): birthdays, anniversaries and this year's dates. `month` 1 to 12; anything
/// else gives the day alone.
pub fn day_month(month: u32, day: u32) -> String {
    match MONTHS.get((month as usize).wrapping_sub(1)) {
        Some(name) => format!("{day} {name}"),
        None => day.to_string(),
    }
}

/// A date with its year ("29 August 1990"), or without it when `with_year` is false (it's this year, or the year
/// isn't known: a birthday saved with No year).
pub fn date(year: i32, month: u32, day: u32, with_year: bool) -> String {
    if with_year {
        format!("{} {year}", day_month(month, day))
    } else {
        day_month(month, day)
    }
}

/// The time of day: "3:32 pm", or "15:32" in 24-hour time (the person's choice, or the phone's: Format).
pub fn time(hour: u32, minute: u32, h24: bool) -> String {
    crate::pick::time_words(hour, minute, h24)
}

/// A count with marks between the thousands ("2,500", "1,240", "12"), as every count a person reads.
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A count and its noun, agreeing ("1 person", "0 people", "2,500 contacts").
pub fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

/// Whether words a person would see hold a raw value (the check an app's tests run on its rows and lines): a time
/// in seconds ("8280s", "8280 sec"), an ISO date or time ("2026-08-29", "T15:32:00"), or a number of five or more
/// digits without its marks ("12500"; a phone number's groups and a year are fine).
///
/// ```
/// use plenty_ui::format::looks_raw;
/// assert!(looks_raw("Lasted 8280s"));
/// assert!(looks_raw("Birthday 2026-08-29"));
/// assert!(looks_raw("12500 contacts"));
/// assert!(!looks_raw("2 h 18 min · 29 August · 2,500 contacts · 0400 222 333 · 1990"));
/// ```
pub fn looks_raw(text: &str) -> bool {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == '·')
        .collect();
    for (i, w) in words.iter().enumerate() {
        let w = w.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '(' | ')'));
        let digits = w.chars().take_while(char::is_ascii_digit).count();
        let rest = w.get(digits..).unwrap_or("");
        // seconds glued on, or a number followed by "sec" ("4 minutes 5 seconds" is in words, and fine)
        if digits > 0 && matches!(rest, "s" | "sec" | "secs" | "ms") {
            return true;
        }
        if digits > 0
            && rest.is_empty()
            && words
                .get(i + 1)
                .is_some_and(|n| matches!(*n, "sec" | "secs"))
        {
            return true;
        }
        // an ISO date or time
        let iso = w.len() >= 10
            && w.chars().take(4).all(|c| c.is_ascii_digit())
            && w.get(4..5) == Some("-")
            && w.get(7..8) == Some("-");
        if iso || (w.starts_with('T') && w.get(3..4) == Some(":")) {
            return true;
        }
        // five or more digits with no marks
        if digits >= 5 && rest.is_empty() && w.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_as_people_say_them() {
        assert_eq!(duration(0), "0 s");
        assert_eq!(duration(38), "38 s");
        assert_eq!(duration(60), "1 min");
        assert_eq!(duration(720), "12 min");
        assert_eq!(duration(245), "4 min 5 s");
        assert_eq!(duration(3_600), "1 h");
        assert_eq!(duration(8_280), "2 h 18 min");
        assert_eq!(duration(8_299), "2 h 18 min", "no seconds over an hour");
        assert_eq!(duration_spoken(8_280), "2 hours 18 minutes");
        assert_eq!(duration_spoken(245), "4 minutes 5 seconds");
        assert_eq!(duration_spoken(1), "1 second");
        assert_eq!(duration_spoken(0), "0 seconds");
        assert_eq!(duration_spoken(3_600), "1 hour");
    }

    #[test]
    fn dates_and_times() {
        assert_eq!(day_month(12, 25), "25 December");
        assert_eq!(day_month(0, 3), "3");
        assert_eq!(day_month(13, 3), "3");
        assert_eq!(date(1990, 8, 29, true), "29 August 1990");
        assert_eq!(date(1990, 8, 29, false), "29 August");
        assert_eq!(time(0, 5, false), "12:05 am");
        assert_eq!(time(18, 50, true), "18:50");
    }

    #[test]
    fn counts_have_their_marks_and_plurals_agree() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(count(1_234_567), "1,234,567");
        assert_eq!(plural(0, "person", "people"), "0 people");
        assert_eq!(plural(1, "person", "people"), "1 person");
        assert_eq!(plural(1_240, "contact", "contacts"), "1,240 contacts");
    }

    #[test]
    fn raw_values_are_found() {
        for raw in [
            "8280s",
            "45 sec",
            "2026-12-25",
            "at T09:30:00",
            "deleted 12500",
            "1500ms",
        ] {
            assert!(looks_raw(raw), "{raw}");
        }
        for fine in [
            "4 min 5 s",
            "4 minutes 5 seconds",
            "25 December",
            "3:32 pm",
            "12,500 deleted",
            "+61 2 5550 0100",
            "Since 1990",
            "",
        ] {
            assert!(!looks_raw(fine), "{fine}");
        }
    }
}
