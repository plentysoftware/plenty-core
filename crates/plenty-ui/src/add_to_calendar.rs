//! Add to calendar (Plenty Core 0.34.0, plan 2.10; WAL-06, WAR-03): one piece for Wallet's passes and Warranty's
//! warranties and claims (Plants can use it too). The calendar app is chosen once (kept with
//! `plenty_shell::apps`' Open with choices: here, in the phone's calendars, or another app's own new-event screen,
//! Plenty Calendar first); here, the person ticks one or more of the phone's calendars or makes a new one, and is
//! reminded 1, 2 or 4 weeks before, on a date they pick, or not at all. The sheet is `AddToCalendarSheet` in
//! plenty.slint; `plenty_shell::calstore::add` writes it.
//!
//! The dates are plain Rust, tested on the computer:
//!
//! ```
//! use plenty_ui::add_to_calendar::{remind_minutes, Remind};
//! // an all-day event on 20 March; reminded at 9 am a week before
//! assert_eq!(remind_minutes((2027, 3, 20), Remind::WeeksBefore(1)), Ok(Some(7 * 24 * 60 - 9 * 60)));
//! assert_eq!(remind_minutes((2027, 3, 20), Remind::OnDate((2027, 3, 18))), Ok(Some(2 * 24 * 60 - 9 * 60)));
//! assert!(remind_minutes((2027, 3, 20), Remind::OnDate((2027, 3, 21))).is_err());
//! assert_eq!(remind_minutes((2027, 3, 20), Remind::None), Ok(None));
//! ```

use crate::words::{fill, word};

/// A day: year, month (1 to 12), day.
pub type Date = (i32, u32, u32);

/// What to add: an all-day event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarDraft {
    /// Its title ("Warranty ends: Dishwasher").
    pub title: String,
    /// Words under it.
    pub notes: String,
    /// The day.
    pub date: Date,
}

/// When to be reminded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remind {
    /// Not at all.
    None,
    /// This many weeks before (the sheet offers 1, 2 and 4), at 9 am.
    WeeksBefore(u32),
    /// On this day, at 9 am (on the day itself: as the day starts).
    OnDate(Date),
}

/// The weeks the sheet offers.
pub const WEEKS: [u32; 3] = [1, 2, 4];

/// The time of day a reminder comes, in minutes after midnight (9 am).
pub const REMIND_AT: i64 = 9 * 60;

/// The day's number since 1 January 1970 (Howard Hinnant's days-from-civil); None for a day that doesn't exist.
///
/// ```
/// use plenty_ui::add_to_calendar::day_number;
/// assert_eq!(day_number((1970, 1, 1)), Some(0));
/// assert_eq!(day_number((2000, 3, 1)), Some(11017));
/// assert_eq!(day_number((2027, 2, 29)), None);
/// ```
pub fn day_number((y, m, d): Date) -> Option<i64> {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days_in).contains(&d) {
        return None;
    }
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The day for a day number (the other way).
///
/// ```
/// use plenty_ui::add_to_calendar::{date_of, day_number};
/// assert_eq!(date_of(0), (1970, 1, 1));
/// assert_eq!(date_of(day_number((2028, 2, 29)).unwrap()), (2028, 2, 29));
/// ```
pub fn date_of(day: i64) -> Date {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        i32::try_from(y).unwrap_or(1970),
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

/// The all-day event's start in Android's store: midnight UTC on the day, in milliseconds (an all-day event is
/// kept in UTC and shown on that day wherever the phone is).
pub fn start_ms(date: Date) -> Option<i64> {
    day_number(date).map(|d| d * 86_400_000)
}

/// The reminder's minutes before the all-day event's start, as Android's store keeps them (9 am on the day chosen;
/// 0 for the day itself); None for no reminder. An error, in words, for a reminder after the day or a day that
/// doesn't exist.
pub fn remind_minutes(event: Date, remind: Remind) -> Result<Option<i64>, String> {
    let bad_day = || word("plenty_core_cal_bad_day").to_string();
    let event_day = day_number(event).ok_or_else(bad_day)?;
    let days = match remind {
        Remind::None => return Ok(None),
        Remind::WeeksBefore(w) => i64::from(w.clamp(1, 52)) * 7,
        Remind::OnDate(d) => event_day - day_number(d).ok_or_else(bad_day)?,
    };
    match days {
        d if d < 0 => Err(word("plenty_core_cal_remind_after").to_string()),
        0 => Ok(Some(0)),
        d => Ok(Some(d * 24 * 60 - REMIND_AT)),
    }
}

/// The day a reminder comes.
///
/// ```
/// use plenty_ui::add_to_calendar::{remind_day, Remind};
/// assert_eq!(remind_day((2027, 3, 3), Remind::WeeksBefore(1)), Some((2027, 2, 24)));
/// assert_eq!(remind_day((2027, 3, 3), Remind::None), None);
/// ```
pub fn remind_day(event: Date, remind: Remind) -> Option<Date> {
    match remind {
        Remind::None => None,
        Remind::WeeksBefore(w) => {
            day_number(event).map(|d| date_of(d - i64::from(w.clamp(1, 52)) * 7))
        }
        Remind::OnDate(d) => Some(d),
    }
}

/// The reminder choices' words, in the sheet's order: "1 week before", "2 weeks before", "4 weeks before",
/// "On a date…", "No reminder". Tap number `i` is [`remind_choice`]`(i, …)`.
pub fn remind_labels() -> Vec<String> {
    let mut out: Vec<String> = WEEKS
        .iter()
        .map(|w| match w {
            1 => word("plenty_core_cal_week_before").to_string(),
            n => fill("plenty_core_cal_weeks_before", &[&n.to_string()]),
        })
        .collect();
    out.push(word("plenty_core_cal_on_date").to_string());
    out.push(word("plenty_core_cal_no_reminder").to_string());
    out
}

/// The reminder for the sheet's choice number `i` ([`remind_labels`]); "On a date…" takes the day picked (the
/// app opens Android's date picker for it), else the day before the event.
pub fn remind_choice(i: usize, event: Date, picked: Option<Date>) -> Remind {
    match WEEKS.get(i) {
        Some(w) => Remind::WeeksBefore(*w),
        None if i == WEEKS.len() => Remind::OnDate(
            picked.unwrap_or_else(|| day_number(event).map(|d| date_of(d - 1)).unwrap_or(event)),
        ),
        None => Remind::None,
    }
}

/// One of the phone's calendars on the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarRow {
    /// Android's id for it.
    pub id: i64,
    /// Its name.
    pub name: String,
    /// The account it's in (shown under the name: "DAVx⁵ · me@example.com", "On this phone").
    pub account: String,
    /// Ticked.
    pub ticked: bool,
}

/// The sheet: the calendars (the last one used ticked to start with), a new calendar's name, and the reminder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// The phone's calendars events can be added to.
    pub calendars: Vec<CalendarRow>,
    /// A new calendar to make and add to ("" for none).
    pub new_name: String,
    /// The reminder.
    pub remind: Remind,
}

impl Sheet {
    /// A sheet for these calendars, `last` ticked when it's among them (else the first), reminded 2 weeks before.
    pub fn new(calendars: Vec<(i64, String, String)>, last: &[i64]) -> Sheet {
        let any_last = calendars.iter().any(|(id, _, _)| last.contains(id));
        let calendars = calendars
            .into_iter()
            .enumerate()
            .map(|(i, (id, name, account))| CalendarRow {
                ticked: if any_last { last.contains(&id) } else { i == 0 },
                id,
                name,
                account,
            })
            .collect();
        Sheet {
            calendars,
            new_name: String::new(),
            remind: Remind::WeeksBefore(2),
        }
    }

    /// Ticks or unticks calendar `i`.
    pub fn toggle(&mut self, i: usize) {
        if let Some(c) = self.calendars.get_mut(i) {
            c.ticked = !c.ticked;
        }
    }

    /// The calendars ticked.
    pub fn chosen(&self) -> Vec<i64> {
        self.calendars
            .iter()
            .filter(|c| c.ticked)
            .map(|c| c.id)
            .collect()
    }

    /// Ready to add, or what's missing, in words.
    ///
    /// ```
    /// use plenty_ui::add_to_calendar::{Remind, Sheet};
    /// let mut s = Sheet::new(vec![(4, "Home".into(), "On this phone".into())], &[]);
    /// assert_eq!(s.chosen(), vec![4]);
    /// assert!(s.ready((2027, 3, 20)).is_ok());
    /// s.toggle(0);
    /// assert!(s.ready((2027, 3, 20)).is_err(), "nothing to add to");
    /// s.new_name = "Warranties".into();
    /// assert!(s.ready((2027, 3, 20)).is_ok());
    /// s.remind = Remind::OnDate((2027, 4, 1));
    /// assert!(s.ready((2027, 3, 20)).is_err(), "reminded after the day");
    /// ```
    pub fn ready(&self, event: Date) -> Result<(), String> {
        if self.chosen().is_empty() && self.new_name.trim().is_empty() {
            return Err(word("plenty_core_cal_pick_one").to_string());
        }
        remind_minutes(event, self.remind).map(|_| ())
    }
}

/// What was done, in words: "Added to Home", "Added to 3 calendars".
pub fn added_words(names: &[String]) -> String {
    match names {
        [one] => fill("plenty_core_cal_added", &[one]),
        many => fill("plenty_core_cal_added_many", &[&many.len().to_string()]),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn every_day_goes_there_and_back() {
        let mut d = day_number((1999, 12, 25)).unwrap();
        let end = day_number((2031, 1, 7)).unwrap();
        while d < end {
            let date = date_of(d);
            assert_eq!(day_number(date), Some(d), "{date:?}");
            d += 1;
        }
        assert_eq!(start_ms((1970, 1, 2)), Some(86_400_000));
    }

    #[test]
    fn reminders_on_every_choice() {
        let event = (2027, 1, 10);
        let labels = remind_labels();
        assert_eq!(labels.len(), WEEKS.len() + 2);
        for l in &labels {
            assert!(!l.starts_with("plenty_core_"), "{l}");
        }
        assert_eq!(remind_choice(0, event, None), Remind::WeeksBefore(1));
        assert_eq!(remind_choice(2, event, None), Remind::WeeksBefore(4));
        assert_eq!(
            remind_choice(3, event, None),
            Remind::OnDate((2027, 1, 9)),
            "the day before when nothing's picked"
        );
        assert_eq!(remind_choice(4, event, None), Remind::None);
        // 4 weeks before 10 January is 13 December of the year before
        assert_eq!(
            remind_day(event, Remind::WeeksBefore(4)),
            Some((2026, 12, 13))
        );
        assert_eq!(remind_minutes(event, Remind::OnDate(event)), Ok(Some(0)));
        assert!(remind_minutes((2027, 2, 30), Remind::None).is_err());
        assert_eq!(added_words(&["Home".into()]), "Added to Home");
        assert!(added_words(&["a".into(), "b".into()]).contains('2'));
    }

    #[test]
    fn the_last_calendar_is_ticked_again() {
        let cals = vec![
            (1, "Work".to_string(), "DAVx⁵".to_string()),
            (2, "Home".to_string(), "On this phone".to_string()),
        ];
        assert_eq!(Sheet::new(cals.clone(), &[2]).chosen(), vec![2]);
        assert_eq!(Sheet::new(cals, &[9]).chosen(), vec![1]);
        assert!(Sheet::new(vec![], &[]).ready((2027, 1, 1)).is_err());
    }
}
