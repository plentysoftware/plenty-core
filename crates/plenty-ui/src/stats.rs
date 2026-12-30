//! Statistics counted on the phone (Plenty Core 0.35.2; T26, the redesign's page 81): big numbers across the top,
//! a week strip of bars, and bar rows for the top few. Talk counts its calls and texts with it; any app can count
//! anything by day. Nothing here leaves the phone: the counts are worked out from what's already kept, each time the
//! page opens.
//!
//! ```
//! use plenty_ui::stats::{duration_words, weeks, Moment};
//! assert_eq!(duration_words(14 * 3600 + 20 * 60), "14 h 20 min");
//! let now = 1_798_329_600_000; // Sunday 27 December 2026, midnight UTC
//! let calls = [Moment { at: now - 3_600_000, amount: 600.0, who: "Ava".into() }];
//! let strip = weeks(&calls, now, 0, 4);
//! assert_eq!(strip.len(), 4);
//! assert_eq!(strip[3].amount, 600.0);
//! assert_eq!(strip[3].height, 1.0);
//! ```

use std::collections::BTreeMap;

use crate::words::{fill, word};

const DAY: i64 = 86_400_000;
const WEEK: i64 = 7 * DAY;

/// One thing counted: when, how much (a call's seconds, or 1 for a text), and whose.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    /// Milliseconds since 1970.
    pub at: i64,
    /// How much it counts for.
    pub amount: f64,
    /// Whose it was (a person's name or id), for the top few.
    pub who: String,
}

/// The period the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Period {
    /// The last 7 days.
    #[default]
    Week,
    /// The last 30 days.
    Month,
    /// The last 365 days.
    Year,
}

impl Period {
    /// Every period, in the order the switcher shows them.
    pub const ALL: [Period; 3] = [Period::Week, Period::Month, Period::Year];

    /// How long it is, in milliseconds.
    pub fn length(self) -> i64 {
        match self {
            Period::Week => WEEK,
            Period::Month => 30 * DAY,
            Period::Year => 365 * DAY,
        }
    }

    /// Its name on the switcher.
    pub fn name(self) -> String {
        word(match self {
            Period::Week => "plenty_core_stats_week",
            Period::Month => "plenty_core_stats_month",
            Period::Year => "plenty_core_stats_year",
        })
        .to_string()
    }
}

/// The total of what falls in the `period` before `now`.
pub fn total(moments: &[Moment], period: Period, now: i64) -> f64 {
    let from = now - period.length();
    moments
        .iter()
        .filter(|m| m.at > from && m.at <= now)
        .map(|m| m.amount)
        .sum()
}

/// One bar of the week strip.
#[derive(Debug, Clone, PartialEq)]
pub struct WeekBar {
    /// When its week starts (milliseconds since 1970).
    pub from: i64,
    /// Its label: the first day of its week ("30 Nov").
    pub label: String,
    /// What it counted.
    pub amount: f64,
    /// Its height, 0 to 1 of the tallest (a week of nothing is a thin line, never a gap).
    pub height: f32,
}

/// The last `count` weeks before `now`, oldest first, each 7 days ending at `now` and the ones before it; `offset`
/// is the phone's offset from UTC (for the labels).
pub fn weeks(moments: &[Moment], now: i64, offset: i64, count: usize) -> Vec<WeekBar> {
    let n = i64::try_from(count).unwrap_or(0);
    let mut out: Vec<WeekBar> = (0..n)
        .map(|i| {
            let from = now - (n - i) * WEEK;
            let amount = moments
                .iter()
                .filter(|m| m.at > from && m.at <= from + WEEK)
                .map(|m| m.amount)
                .sum();
            WeekBar {
                from,
                label: crate::when::short_day(from + 1, offset),
                amount,
                height: 0.0,
            }
        })
        .collect();
    let most = out.iter().map(|b| b.amount).fold(0.0_f64, f64::max);
    for b in &mut out {
        b.height = crate::chart::meter(b.amount, most).max(0.04);
    }
    out
}

/// The week strip in words, for a screen reader ("Time on calls, by week: 30 Nov 2 h, 7 Dec 3 h 10 min, …"):
/// `title` and each bar's label with `say` of its amount.
pub fn weeks_spoken(title: &str, bars: &[WeekBar], say: impl Fn(f64) -> String) -> String {
    let parts: Vec<String> = bars
        .iter()
        .map(|b| format!("{} {}", b.label, say(b.amount)))
        .collect();
    format!("{title}: {}.", parts.join(", "))
}

/// One row of the top few: whose, the amount in words, and its bar's length (0 to 1 of the first).
#[derive(Debug, Clone, PartialEq)]
pub struct TopRow {
    /// Whose.
    pub who: String,
    /// What they counted.
    pub amount: f64,
    /// Its bar, 0 to 1 of the biggest.
    pub fraction: f32,
}

/// The `most` biggest in the `period` before `now`, biggest first (equal ones by name).
pub fn top(moments: &[Moment], period: Period, now: i64, most: usize) -> Vec<TopRow> {
    let from = now - period.length();
    let mut by: BTreeMap<&str, f64> = BTreeMap::new();
    for m in moments.iter().filter(|m| m.at > from && m.at <= now) {
        *by.entry(m.who.as_str()).or_insert(0.0) += m.amount;
    }
    let mut rows: Vec<(&str, f64)> = by.into_iter().filter(|(_, a)| *a > 0.0).collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    rows.truncate(most);
    let biggest = rows.first().map_or(0.0, |r| r.1);
    rows.into_iter()
        .map(|(who, amount)| TopRow {
            who: who.to_string(),
            amount,
            fraction: crate::chart::meter(amount, biggest),
        })
        .collect()
}

/// A length of time as the page says it: "14 h 20 min", "5 h", "40 min", "under a minute" (`secs` seconds).
pub fn duration_words(secs: u64) -> String {
    let mins = secs / 60;
    let (h, m) = (mins / 60, mins % 60);
    match (h, m) {
        (0, 0) if secs == 0 => fill("plenty_core_stats_minutes", &["0"]),
        (0, 0) => word("plenty_core_stats_under_a_minute").to_string(),
        (0, m) => fill("plenty_core_stats_minutes", &[&m.to_string()]),
        (h, 0) => fill("plenty_core_stats_hours", &[&h.to_string()]),
        (h, m) => fill(
            "plenty_core_stats_hours_minutes",
            &[&h.to_string(), &m.to_string()],
        ),
    }
}

/// A count as the page says it: "1,240".
pub fn count_words(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One of the big numbers across the top: the number and what it counts ("14 h 20 min", "on calls").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigNumber {
    /// The number, in words.
    pub value: String,
    /// What it counts.
    pub label: String,
}

/// The big numbers in words, for a screen reader: "14 h 20 min on calls, 1,240 texts, 9 missed".
pub fn big_spoken(numbers: &[BigNumber]) -> String {
    numbers
        .iter()
        .map(|n| format!("{} {}", n.value, n.label))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_329_600_000; // Sunday 27 December 2026, 00:00 UTC

    fn m(days_ago: f64, amount: f64, who: &str) -> Moment {
        Moment {
            at: NOW - (days_ago * DAY as f64) as i64,
            amount,
            who: who.into(),
        }
    }

    #[test]
    fn totals_by_period() {
        let all = [
            m(1.0, 60.0, "Ava"),
            m(6.5, 60.0, "Ava"),
            m(8.0, 120.0, "Sam"),
            m(40.0, 300.0, "Rose"),
            m(400.0, 999.0, "Rose"),
        ];
        assert_eq!(total(&all, Period::Week, NOW), 120.0);
        assert_eq!(total(&all, Period::Month, NOW), 240.0);
        assert_eq!(total(&all, Period::Year, NOW), 540.0);
        let names: Vec<String> = Period::ALL.iter().map(|p| p.name()).collect();
        assert_eq!(names, ["Week", "Month", "Year"]);
    }

    #[test]
    fn the_week_strip() {
        let all = [m(1.0, 600.0, "Ava"), m(9.0, 300.0, "Sam")];
        let w = weeks(&all, NOW, 0, 4);
        assert_eq!(w.len(), 4);
        assert_eq!(
            w.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(),
            ["29 Nov", "6 Dec", "13 Dec", "20 Dec"]
        );
        assert_eq!(w[3].amount, 600.0);
        assert_eq!(w[2].amount, 300.0);
        assert_eq!(w[3].height, 1.0);
        assert_eq!(w[2].height, 0.5);
        assert_eq!(w[0].height, 0.04, "a week of nothing is a thin line");
        assert_eq!(
            weeks_spoken("Time on calls, by week", &w[2..], |s| duration_words(
                s as u64
            )),
            "Time on calls, by week: 13 Dec 5 min, 20 Dec 10 min."
        );
        assert!(weeks(&all, NOW, 0, 0).is_empty());
        assert!(weeks(&[], NOW, 0, 2).iter().all(|b| b.height == 0.04));
    }

    #[test]
    fn the_top_few() {
        let all = [
            m(1.0, 60.0, "Sam"),
            m(2.0, 300.0, "Ava"),
            m(3.0, 60.0, "Rose"),
            m(3.0, 60.0, "Sam"),
            m(50.0, 9999.0, "Old"),
        ];
        let t = top(&all, Period::Month, NOW, 2);
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].who.as_str(), t[0].amount), ("Ava", 300.0));
        assert_eq!((t[1].who.as_str(), t[1].fraction), ("Sam", 0.4));
        assert!(top(&[], Period::Week, NOW, 3).is_empty());
    }

    #[test]
    fn words() {
        assert_eq!(duration_words(0), "0 min");
        assert_eq!(duration_words(45), "under a minute");
        assert_eq!(duration_words(40 * 60), "40 min");
        assert_eq!(duration_words(5 * 3600), "5 h");
        assert_eq!(duration_words(5 * 3600 + 2 * 60 + 9), "5 h 2 min");
        assert_eq!(count_words(9), "9");
        assert_eq!(count_words(1240), "1,240");
        assert_eq!(count_words(1_234_567), "1,234,567");
        let big = [
            BigNumber {
                value: duration_words(14 * 3600 + 20 * 60),
                label: "on calls".into(),
            },
            BigNumber {
                value: count_words(1240),
                label: "texts".into(),
            },
        ];
        assert_eq!(big_spoken(&big), "14 h 20 min on calls, 1,240 texts");
    }
}
