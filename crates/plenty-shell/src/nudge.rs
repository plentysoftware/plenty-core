//! "Remind me every N, restarting on activity" (Plenty Core 0.34.7, from Talk 0.24.7's "It's been a while"): how
//! often to be nudged about something (a person to check in on, a plant to water, a to-do that keeps coming back),
//! and when the next nudge is due. Plain rules, tested on the computer; the app keeps each [`Nudge`] in its own
//! records (Talk: its family extras, so every phone agrees) and sets the reminders through
//! [`crate::remind::Plan::with_kind`], so its nudges never wipe its other reminders.
//!
//! - **How often** ([`Every`]): every so many days (weekly, fortnightly, or a custom number) or months (monthly,
//!   every 3 months), by an id that travels (`d7`, `d14`, `m1`, `m3`, `d10`…).
//! - **The clock restarts** on activity: the next nudge is due one period after the newest of when it was set, the
//!   last activity (a call or text either way, a watering) and the last nudge ([`Nudge::reminded`] restarts it), at
//!   the hour the app chooses on that day (never in the night).
//! - **Later** ([`Nudge::later`]) moves it by the wait alone: it's due when the wait is over, unless there's been
//!   activity since Later was pressed, which restarts the clock as ever (a weekly nudge reminded on 8 Jan and put
//!   off a day is due on 9 Jan, not 15 Jan: the Pixel 3a, Talk 0.24.7).
//! - **Checked again when it shows** ([`Nudge::is_due`]): activity since the reminder was set means it isn't due,
//!   and the app takes the notice away and plans again.
//! - **One phone reminds:** the app keeps which install set it, and plans only its own.
//!
//! ```
//! use plenty_shell::nudge::{moment, parts, Every, Nudge};
//! let utc = |_: i64| 0_i64;
//! let set = moment((2026, 12, 24), (21, 0), &utc);
//! let n = Nudge::new(Every::Days(7), set);
//! assert_eq!(parts(n.due(0, 10, &utc), 0), ((2026, 12, 31), (10, 0)));
//! ```

use std::collections::BTreeMap;

/// A day, in ms.
pub const DAY: i64 = 86_400_000;

/// How often.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    /// Every so many days (7 a week, 14 a fortnight), 1 to 3650.
    Days(u32),
    /// Every so many months (on the same day of the month, or the month's last), 1 to 120.
    Months(u32),
}

impl Every {
    /// The usual choices, in order: weekly, fortnightly, monthly, every 3 months (the app adds its custom one).
    pub const CHOICES: [Every; 4] = [
        Every::Days(7),
        Every::Days(14),
        Every::Months(1),
        Every::Months(3),
    ];

    /// From its id (`d7`, `m1`…); None for anything else.
    pub fn parse(id: &str) -> Option<Every> {
        let n = |s: &str| s.parse::<u32>().ok().filter(|n| (1..=3650).contains(n));
        if let Some(d) = id.strip_prefix('d') {
            return n(d).map(Every::Days);
        }
        if let Some(m) = id.strip_prefix('m') {
            return n(m).filter(|m| *m <= 120).map(Every::Months);
        }
        None
    }

    /// Its id, as it travels.
    pub fn id(self) -> String {
        match self {
            Every::Days(d) => format!("d{d}"),
            Every::Months(m) => format!("m{m}"),
        }
    }

    /// The usual choice's name (`weekly`, `fortnightly`, `monthly`, `quarterly`), for the app's words; None for a
    /// custom one ("Every 10 days": the app's words with [`Every::count`]).
    pub fn name(self) -> Option<&'static str> {
        match self {
            Every::Days(7) => Some("weekly"),
            Every::Days(14) => Some("fortnightly"),
            Every::Months(1) => Some("monthly"),
            Every::Months(3) => Some("quarterly"),
            _ => None,
        }
    }

    /// How many days or months.
    pub fn count(self) -> u32 {
        match self {
            Every::Days(n) | Every::Months(n) => n,
        }
    }

    /// The moment one period after `from`, on the phone's clock (`offset` gives its offset from UTC at a moment).
    pub fn after(self, from: i64, offset: &dyn Fn(i64) -> i64) -> i64 {
        match self {
            Every::Days(d) => from + i64::from(d) * DAY,
            Every::Months(m) => {
                let ((y, mo, d), time) = parts(from, offset(from));
                let total = i64::from(y) * 12 + i64::from(mo) - 1 + i64::from(m);
                let ny = i32::try_from(total.div_euclid(12)).unwrap_or(y);
                let nm = u32::try_from(total.rem_euclid(12) + 1).unwrap_or(mo);
                moment((ny, nm, d.min(days_in(ny, nm))), time, offset)
            }
        }
    }
}

fn days_in(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// One nudge's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nudge {
    /// How often.
    pub every: Every,
    /// When it was set, changed or last reminded (ms).
    pub since: i64,
    /// Later: due at this, unless there's been activity since Later was pressed (ms; 0 none).
    pub snooze: i64,
    /// When Later was pressed (ms; 0 none).
    pub later_at: i64,
}

impl Nudge {
    /// A nudge set now.
    pub fn new(every: Every, now: i64) -> Nudge {
        Nudge {
            every,
            since: now,
            snooze: 0,
            later_at: 0,
        }
    }

    /// When it's next due: after a Later with no activity since it was pressed, when the wait is over; otherwise
    /// the period after the newest of `since` and `last_touch` (the newest activity; 0 for none), at `hour` o'clock
    /// that day on the phone's clock.
    pub fn due(&self, last_touch: i64, hour: u32, offset: &dyn Fn(i64) -> i64) -> i64 {
        if self.snooze > 0 && last_touch <= self.later_at {
            return self.snooze;
        }
        let from = self.since.max(last_touch);
        let at = self.every.after(from, offset);
        let (day, _) = parts(at, offset(at));
        moment(day, (hour, 0), offset).max(from)
    }

    /// Whether it's due at `now` (within a minute), checked again as its reminder shows: activity since it was
    /// planned means it isn't.
    pub fn is_due(
        &self,
        last_touch: i64,
        now: i64,
        hour: u32,
        offset: &dyn Fn(i64) -> i64,
    ) -> bool {
        self.due(last_touch, hour, offset) <= now + 60_000
    }

    /// Its reminder came: the clock starts again from now (once a period, never every day).
    pub fn reminded(&mut self, now: i64) {
        self.since = now;
        self.snooze = 0;
        self.later_at = 0;
    }

    /// Later: again `wait` from now (Talk: a day), whatever the period, unless there's activity before then.
    pub fn later(&mut self, now: i64, wait: i64) {
        self.snooze = now + wait;
        self.later_at = now;
    }
}

/// The newest activity for each key, from (key, when) pairs (empty keys left out).
pub fn last_touches(seen: impl IntoIterator<Item = (String, i64)>) -> BTreeMap<String, i64> {
    let mut out: BTreeMap<String, i64> = BTreeMap::new();
    for (key, at) in seen {
        if key.is_empty() {
            continue;
        }
        let e = out.entry(key).or_insert(at);
        *e = (*e).max(at);
    }
    out
}

/// The moment of a date and time on the phone's clock (`offset` gives its offset from UTC at a moment, in ms).
pub fn moment(date: (i32, u32, u32), time: (u32, u32), offset: &dyn Fn(i64) -> i64) -> i64 {
    let (y, m, d) = date;
    let (y, m, d) = (i64::from(y), i64::from(m), i64::from(d));
    // Howard Hinnant's days-from-civil
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let local = days * DAY + i64::from(time.0) * 3_600_000 + i64::from(time.1) * 60_000;
    let first = local - offset(local);
    local - offset(first)
}

/// The phone's date and time at a moment, given its offset then: ((year, month, day), (hour, minute)).
pub fn parts(at: i64, offset: i64) -> ((i32, u32, u32), (u32, u32)) {
    let local = at + offset;
    let days = local.div_euclid(DAY);
    // Howard Hinnant's civil-from-days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let m = u32::try_from(month).unwrap_or(1);
    let year = yoe + era * 400 + i64::from(m <= 2);
    let y = i32::try_from(year).unwrap_or(1970);
    let in_day = local.rem_euclid(DAY);
    let hour = u32::try_from(in_day / 3_600_000).unwrap_or(0);
    let minute = u32::try_from((in_day / 60_000) % 60).unwrap_or(0);
    ((y, m, d), (hour, minute))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    fn aest(_: i64) -> i64 {
        10 * 3_600_000
    }

    fn at(date: (i32, u32, u32), time: (u32, u32)) -> i64 {
        moment(date, time, &aest)
    }

    fn local(when: i64) -> ((i32, u32, u32), (u32, u32)) {
        parts(when, aest(when))
    }

    #[test]
    fn the_choices_read_and_write_back() {
        for every in Every::CHOICES {
            assert_eq!(Every::parse(&every.id()), Some(every));
            assert!(every.name().is_some());
        }
        assert_eq!(Every::parse("d10"), Some(Every::Days(10)));
        assert_eq!(Every::parse("m121"), None);
        assert_eq!(Every::parse("d0"), None);
        assert_eq!(Every::parse("x"), None);
        assert_eq!(Every::Days(10).name(), None);
        assert_eq!(Every::Days(10).count(), 10);
        assert_eq!(Every::Months(3).name(), Some("quarterly"));
    }

    #[test]
    fn its_due_a_period_after_the_last_touch_at_the_hour() {
        let mut n = Nudge::new(Every::Days(7), at((2026, 12, 24), (21, 0)));
        // never in touch since: a week after it was set, at 10 am
        assert_eq!(local(n.due(0, 10, &aest)), ((2026, 12, 31), (10, 0)));
        // a call on the 28th restarts the clock
        let call = at((2026, 12, 28), (18, 30));
        assert_eq!(local(n.due(call, 10, &aest)), ((2027, 1, 4), (10, 0)));
        // Later: not before a day from then
        n.later(at((2027, 1, 4), (10, 0)), DAY);
        assert_eq!(local(n.due(call, 10, &aest)), ((2027, 1, 5), (10, 0)));
    }

    #[test]
    fn later_moves_it_by_the_wait_not_by_a_period() {
        // weekly, reminded on 8 Jan at 10, Later a day: 9 Jan at 10 (the Pixel 3a had 15 Jan)
        let mut n = Nudge::new(Every::Days(7), at((2027, 1, 1), (10, 0)));
        let shown = at((2027, 1, 8), (10, 0));
        assert_eq!(n.due(0, 10, &aest), shown);
        n.reminded(shown);
        n.later(shown, DAY);
        assert_eq!(local(n.due(0, 10, &aest)), ((2027, 1, 9), (10, 0)));
        assert!(!n.is_due(0, at((2027, 1, 8), (18, 0)), 10, &aest));
        assert!(n.is_due(0, at((2027, 1, 9), (10, 0)), 10, &aest));
        // a call before Later doesn't undo it
        let before = at((2027, 1, 7), (12, 0));
        assert_eq!(local(n.due(before, 10, &aest)), ((2027, 1, 9), (10, 0)));
    }

    #[test]
    fn activity_after_later_restarts_the_clock() {
        let mut n = Nudge::new(Every::Days(7), at((2027, 1, 1), (10, 0)));
        let shown = at((2027, 1, 8), (10, 0));
        n.reminded(shown);
        n.later(shown, DAY);
        // texted that afternoon: a week from the text, not the Later
        let texted = at((2027, 1, 8), (15, 0));
        assert_eq!(local(n.due(texted, 10, &aest)), ((2027, 1, 15), (10, 0)));
        assert!(!n.is_due(texted, at((2027, 1, 9), (10, 0)), 10, &aest));
    }

    #[test]
    fn daily_and_weekly_periods() {
        let mut daily = Nudge::new(Every::Days(1), at((2027, 1, 1), (8, 0)));
        assert_eq!(local(daily.due(0, 10, &aest)), ((2027, 1, 2), (10, 0)));
        let shown = at((2027, 1, 2), (10, 0));
        daily.reminded(shown);
        assert_eq!(local(daily.due(0, 10, &aest)), ((2027, 1, 3), (10, 0)));
        // Later an hour on a daily nudge: 11 the same day
        daily.later(shown, 3_600_000);
        assert_eq!(local(daily.due(0, 10, &aest)), ((2027, 1, 2), (11, 0)));
        let weekly = Nudge::new(Every::Days(7), at((2027, 1, 1), (8, 0)));
        assert_eq!(local(weekly.due(0, 10, &aest)), ((2027, 1, 8), (10, 0)));
        let watered = at((2027, 1, 5), (19, 0));
        let due = weekly.due(watered, 10, &aest);
        assert_eq!(local(due), ((2027, 1, 12), (10, 0)));
    }

    #[test]
    fn months_land_on_the_same_day_or_the_months_last() {
        let jan31 = at((2027, 1, 31), (9, 0));
        let feb = Every::Months(1).after(jan31, &aest);
        assert_eq!(local(feb), ((2027, 2, 28), (9, 0)));
        let nov = at((2026, 11, 15), (9, 0));
        let feb = Every::Months(3).after(nov, &aest);
        assert_eq!(local(feb), ((2027, 2, 15), (9, 0)));
        let leap = Every::Months(1).after(at((2028, 1, 30), (9, 0)), &aest);
        assert_eq!(local(leap).0, (2028, 2, 29));
    }

    #[test]
    fn a_reminder_restarts_the_clock_and_a_touch_since_means_not_due() {
        let mut n = Nudge::new(Every::Days(7), at((2026, 12, 24), (9, 0)));
        let shown = at((2026, 12, 31), (10, 0));
        assert!(n.is_due(0, shown, 10, &aest));
        // texted on the 30th: not due on the 31st
        let texted = at((2026, 12, 30), (12, 0));
        assert!(!n.is_due(texted, shown, 10, &aest));
        n.later(shown, DAY);
        n.reminded(shown);
        assert_eq!(n.snooze, 0);
        assert_eq!(local(n.due(0, 10, &aest)), ((2027, 1, 7), (10, 0)));
    }

    #[test]
    fn the_last_touch_is_the_newest_either_way() {
        let t = last_touches(vec![
            ("412345678".to_string(), 5),
            ("412345678".to_string(), 9),
            (String::new(), 99),
            ("400000001".to_string(), 1),
        ]);
        assert_eq!(t.get("412345678"), Some(&9));
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn dates_and_moments_agree() {
        let utc = |_: i64| 0_i64;
        assert_eq!(parts(0, 0), ((1970, 1, 1), (0, 0)));
        assert_eq!(moment((1970, 1, 1), (0, 0), &utc), 0);
        let m = moment((2026, 12, 25), (23, 59), &aest);
        assert_eq!(local(m), ((2026, 12, 25), (23, 59)));
        assert_eq!(parts(-1, 0), ((1969, 12, 31), (23, 59)));
    }
}
