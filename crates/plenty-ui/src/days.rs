//! The days of the week as the `DayCircles` piece draws them (Clock handover §5.1 and §5.2): seven circles,
//! M T W T F S S, starting on the region's first day of the week (`Region::first_day`, 1 = Sunday .. 7 = Saturday),
//! each lit in the accent when it's on and spoken with its full name. Also the words a read-only row of them says.
//!
//! ```
//! use plenty_ui::days::{week, spoken};
//! // Australia starts the week on Monday (2); Monday to Friday are on
//! let days = week(2, |d| (2..=6).contains(&d));
//! assert_eq!(days.iter().map(|d| d.letter.as_str()).collect::<String>(), "MTWTFSS");
//! assert_eq!(spoken(&days), "Monday, Tuesday, Wednesday, Thursday and Friday");
//! ```

use crate::when::WEEKDAYS;
use crate::words::word;

/// One day's circle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// Which day: 1 = Sunday .. 7 = Saturday (as `Region::first_day`).
    pub day: i32,
    /// Its letter in the circle ("M").
    pub letter: String,
    /// Its full name, for screen readers ("Monday").
    pub name: String,
    /// On (lit in the accent).
    pub on: bool,
}

/// A day's full name: 1 = Sunday .. 7 = Saturday; "" for anything else.
pub fn name(day: i32) -> &'static str {
    usize::try_from(day - 1)
        .ok()
        .and_then(|i| WEEKDAYS.get(i))
        .copied()
        .unwrap_or("")
}

/// The seven days in the order the region shows them, starting on `first_day` (1 = Sunday .. 7 = Saturday; anything
/// else starts on Monday), each on when `on(day)` says so.
pub fn week(first_day: i32, on: impl Fn(i32) -> bool) -> Vec<Day> {
    let first = if (1..=7).contains(&first_day) {
        first_day
    } else {
        2
    };
    (0..7)
        .map(|i| {
            let day = (first - 1 + i) % 7 + 1;
            let name = name(day).to_string();
            Day {
                day,
                letter: name.chars().next().map(String::from).unwrap_or_default(),
                name,
                on: on(day),
            }
        })
        .collect()
}

/// A list in plain words: "a", "a and b", "a, b and c".
pub fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), word("plenty_share_and")),
    }
}

/// What a read-only row of circles says to a screen reader: the days that are on, in the week's order ("Monday,
/// Tuesday and Friday"), "Every day" when all are, or "" when none is.
pub fn spoken(days: &[Day]) -> String {
    let on: Vec<String> = days
        .iter()
        .filter(|d| d.on)
        .map(|d| d.name.clone())
        .collect();
    if on.len() == 7 {
        return word("plenty_backups_daily").to_string();
    }
    and_list(&on)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    fn letters(d: &[Day]) -> String {
        d.iter().map(|d| d.letter.as_str()).collect()
    }

    #[test]
    fn the_week_starts_on_the_regions_first_day() {
        assert_eq!(letters(&week(2, |_| false)), "MTWTFSS");
        assert_eq!(letters(&week(1, |_| false)), "SMTWTFS");
        assert_eq!(letters(&week(7, |_| false)), "SSMTWTF");
        let sat = week(7, |_| false);
        assert_eq!(sat[0].name, "Saturday");
        assert_eq!(sat[0].day, 7);
        assert_eq!(sat[1].day, 1);
        assert_eq!(sat[6].name, "Friday");
        // nonsense starts on Monday
        assert_eq!(letters(&week(0, |_| false)), "MTWTFSS");
        assert_eq!(letters(&week(9, |_| false)), "MTWTFSS");
        // every day once
        let mut seen: Vec<i32> = week(4, |_| false).iter().map(|d| d.day).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn days_on_and_their_words() {
        let weekend = week(2, |d| d == 1 || d == 7);
        assert!(weekend[5].on && weekend[6].on && !weekend[0].on);
        assert_eq!(spoken(&weekend), "Saturday and Sunday");
        assert_eq!(
            spoken(&week(1, |d| d == 1 || d == 7)),
            "Sunday and Saturday"
        );
        assert_eq!(spoken(&week(2, |_| true)), "Every day");
        assert_eq!(spoken(&week(2, |_| false)), "");
        assert_eq!(spoken(&week(2, |d| d == 4)), "Wednesday");
        assert_eq!(name(0), "");
        assert_eq!(name(3), "Tuesday");
    }
}
