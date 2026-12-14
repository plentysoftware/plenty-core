//! Reading the phone's calendars (docs/SHELL.md "Calendar reading"): Android's calendar store (where Plenty Calendar
//! and other calendar apps keep their events), read-only, only with the person's permission (`READ_CALENDAR`, which
//! the app declares and asks for). Nothing read is kept or sent: Clock's next event, its holidays calendar's days and
//! the read-out's events for today. Plenty Calendar's rewrite reads through the same.
//!
//! Event titles are personal: never log them (rule 7). Ids and counts only.
//!
//! **Adding an event through Android's chooser** ([`add_with_chooser`], branch `wallet-core`): Android's usual "add
//! an event" (`ACTION_INSERT`), offered to every calendar app on the phone, filled in from a [`NewEvent`]. This is
//! where an app goes when Plenty Connect's calendar (`plenty_sync::calendar_bridge::add`, which carries the time zone
//! and the all-day day and answers false when it can't) didn't take the event. It needs no permission.

use serde::Deserialize;

const DAY_MS: i64 = 86_400_000;

/// One of the phone's calendars.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Calendar {
    /// Android's id for it.
    pub id: i64,
    /// Its name as shown.
    #[serde(default)]
    pub name: String,
    /// The account it belongs to.
    #[serde(default)]
    pub account: String,
    /// Its colour, `0xRRGGBB`.
    #[serde(default)]
    pub colour: u32,
    /// Shown in calendar apps (hidden ones are left out of [`pick_next`] and [`todays`]).
    #[serde(default)]
    pub visible: bool,
}

/// One event, or one time a repeating event happens.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Event {
    /// Android's id for the event.
    pub id: i64,
    /// The calendar it's in.
    #[serde(default)]
    pub calendar: i64,
    /// Its title (personal: never log it).
    #[serde(default)]
    pub title: String,
    /// When it starts, ms since 1970. An all-day event starts at midnight UTC on its day, as Android keeps it.
    pub begin: i64,
    /// When it ends (an all-day event: midnight UTC after its last day).
    pub end: i64,
    /// It lasts all day.
    #[serde(default)]
    pub all_day: bool,
}

/// A day on the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    /// The year.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u32,
    /// The day of the month, 1 to 31.
    pub day: u32,
}

impl Day {
    /// The day `year`-`month`-`day`.
    pub fn new(year: i32, month: u32, day: u32) -> Day {
        Day { year, month, day }
    }

    /// Days since 1 January 1970 (negative before).
    pub fn number(self) -> i64 {
        // Howard Hinnant's days_from_civil
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The day `n` days after 1 January 1970.
    pub fn from_number(n: i64) -> Day {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        Day {
            year: i32::try_from(year).unwrap_or(1970),
            month: u32::try_from(month).unwrap_or(1),
            day: u32::try_from(day).unwrap_or(1),
        }
    }

    /// The local day at `at` (ms), given the zone's offset from UTC at that moment (ms).
    pub fn local(at: i64, offset_ms: i64) -> Day {
        Day::from_number((at + offset_ms).div_euclid(DAY_MS))
    }
}

/// An event to offer to the phone's calendar apps through Android's "add an event" ([`add_with_chooser`]). Nothing
/// private goes in it: never a card's number or barcode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewEvent {
    /// Its title.
    pub title: String,
    /// When it starts, ms since 1970. All day: midnight UTC on the first day ([`NewEvent::on_day`]).
    pub start: i64,
    /// When it ends. All day: midnight UTC after the last day.
    pub end: i64,
    /// It lasts all day.
    pub all_day: bool,
    /// Where, or "".
    pub location: String,
    /// Its notes, or "".
    pub notes: String,
    /// Shown as busy (a pass's event) or free (a card running out).
    pub busy: bool,
}

impl NewEvent {
    /// An all-day event on `day`, as Android's calendar keeps one: midnight UTC that day to midnight UTC the next,
    /// whatever the phone's zone (Wallet 0.20.4's `allDayStart`).
    ///
    /// ```
    /// use plenty_shell::calendar::{Day, NewEvent};
    /// let e = NewEvent::on_day("FreshMart Rewards runs out", Day::new(2027, 6, 30));
    /// assert_eq!((e.start, e.end - e.start, e.all_day, e.busy), (1_814_313_600_000, 86_400_000, true, false));
    /// ```
    pub fn on_day(title: &str, day: Day) -> NewEvent {
        let start = day.number() * DAY_MS;
        NewEvent {
            title: title.to_string(),
            start,
            end: start + DAY_MS,
            all_day: true,
            ..NewEvent::default()
        }
    }

    /// The event with its end never before its start, and an all-day one on whole days.
    pub fn checked(&self) -> NewEvent {
        let mut e = self.clone();
        if e.all_day {
            e.start = e.start.div_euclid(DAY_MS) * DAY_MS;
            let last = e.end.max(e.start + 1) - 1;
            e.end = (last.div_euclid(DAY_MS) + 1) * DAY_MS;
        } else {
            e.end = e.end.max(e.start);
        }
        e
    }
}

/// The calendars from what the shell's Java hands over (a JSON list); anything unreadable is left out.
pub fn parse_calendars(json: &str) -> Vec<Calendar> {
    parse_list(json)
}

/// The events from what the shell's Java hands over (a JSON list), soonest first; anything unreadable is left out.
pub fn parse_events(json: &str) -> Vec<Event> {
    let mut e: Vec<Event> = parse_list(json);
    e.retain(|e| e.end >= e.begin);
    e.sort_by_key(|e| (e.begin, e.id));
    e
}

fn parse_list<T: for<'de> Deserialize<'de>>(json: &str) -> Vec<T> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    list.into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// The days an event covers: an all-day event its UTC days (as Android keeps them), a timed one its local days
/// (`offset` gives the zone's offset from UTC at a moment, in ms).
pub fn days_of(e: &Event, offset: &dyn Fn(i64) -> i64) -> Vec<Day> {
    let (first, last) = if e.all_day {
        let first = e.begin.div_euclid(DAY_MS);
        // the end is midnight after the last day
        (first, ((e.end - 1).div_euclid(DAY_MS)).max(first))
    } else {
        let first = (e.begin + offset(e.begin)).div_euclid(DAY_MS);
        let end = if e.end > e.begin { e.end - 1 } else { e.begin };
        (first, (end + offset(end)).div_euclid(DAY_MS).max(first))
    };
    // at most a year of days from one event
    (first..=last.min(first + 366))
        .map(Day::from_number)
        .collect()
}

/// The days between `from` and `to` (both included) with at least one of these events, in order, once each (Clock:
/// a holidays calendar's days, to skip).
pub fn event_days(events: &[Event], from: Day, to: Day, offset: &dyn Fn(i64) -> i64) -> Vec<Day> {
    let mut days: Vec<Day> = events
        .iter()
        .flat_map(|e| days_of(e, offset))
        .filter(|d| *d >= from && *d <= to)
        .collect();
    days.sort();
    days.dedup();
    days
}

/// The next event (as the Kotlin Clock's `NextEvent.pick`): the soonest timed one that hasn't started yet, else, with
/// none, the soonest all-day one from today on.
pub fn pick_next<'a>(
    events: &'a [Event],
    now: i64,
    offset: &dyn Fn(i64) -> i64,
) -> Option<&'a Event> {
    let today = Day::local(now, offset(now));
    events
        .iter()
        .filter(|e| !e.all_day && e.begin >= now)
        .min_by_key(|e| e.begin)
        .or_else(|| {
            events
                .iter()
                .filter(|e| e.all_day && Day::from_number(e.begin.div_euclid(DAY_MS)) >= today)
                .min_by_key(|e| e.begin)
        })
}

/// Today's events (any part of them on today's local date; all-day ones on today), all-day ones first, then by start.
pub fn todays<'a>(events: &'a [Event], now: i64, offset: &dyn Fn(i64) -> i64) -> Vec<&'a Event> {
    let day = Day::local(now, offset(now));
    let mut out: Vec<&Event> = events
        .iter()
        .filter(|e| days_of(e, offset).contains(&day))
        .collect();
    out.sort_by_key(|e| (!e.all_day, e.begin));
    out
}

/// The times to ask Android for to cover `from` to `to` (both included) in local time, with a day's margin each side
/// (all-day events sit at UTC midnight), in ms.
pub fn span(from: Day, to: Day) -> (i64, i64) {
    ((from.number() - 1) * DAY_MS, (to.number() + 2) * DAY_MS)
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};
    use plenty_sync::calendar_bridge::Zone;

    use super::{parse_calendars, parse_events, span, Calendar, Day, Event};
    use crate::phone::{class, Phone};
    use crate::zone::PhoneZone;

    /// The permission to read the calendars.
    pub const PERMISSION: &str = "android.permission.READ_CALENDAR";

    const CAL: &str = "org.plentysoftware.shell.PlentyCalendar";

    /// How far ahead [`next`] looks (two weeks, as the Kotlin Clock).
    pub const AHEAD_MS: i64 = 14 * 86_400_000;

    /// Whether the person lets this app read the calendars.
    pub fn allowed(phone: &Phone) -> bool {
        crate::permission::has(phone, PERMISSION)
    }

    /// Asks the person to let the app read the calendars (Android's own question). Needs the app open.
    pub fn ask(phone: &Phone) -> Result<(), String> {
        crate::permission::ask(phone, &[PERMISSION])
    }

    fn call(phone: &Phone, method: &str, sig: &str, longs: &[i64]) -> String {
        phone
            .with("the calendar couldn't be read", |env, c| {
                let cls = class(env, c, CAL)?;
                let mut all: Vec<JValue<'_, '_>> = vec![JValue::Object(c)];
                all.extend(longs.iter().map(|n| JValue::Long(*n)));
                let s = env.call_static_method(&cls, method, sig, &all)?.l()?;
                if s.is_null() {
                    return Ok(String::new());
                }
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(s)
            })
            .unwrap_or_default()
    }

    /// The phone's calendars (empty without permission).
    pub fn calendars(phone: &Phone) -> Vec<Calendar> {
        if !allowed(phone) {
            return Vec::new();
        }
        parse_calendars(&call(
            phone,
            "calendars",
            "(Landroid/content/Context;)Ljava/lang/String;",
            &[],
        ))
    }

    /// The events between `from` and `to` (ms), in one calendar or in every shown one, leaving out those the
    /// person declined (empty without permission). Up to 2,000.
    pub fn events(phone: &Phone, from: i64, to: i64, calendar: Option<i64>) -> Vec<Event> {
        if !allowed(phone) || to <= from {
            return Vec::new();
        }
        parse_events(&call(
            phone,
            "events",
            "(Landroid/content/Context;JJJ)Ljava/lang/String;",
            &[from, to, calendar.unwrap_or(-1)],
        ))
    }

    fn offset(phone: &Phone) -> impl Fn(i64) -> i64 + '_ {
        let zone = PhoneZone::new(phone);
        move |at| zone.offset(at)
    }

    /// The next event in the shown calendars within two weeks ([`super::pick_next`]).
    pub fn next(phone: &Phone, now: i64) -> Option<Event> {
        let list = events(phone, now - 86_400_000, now + AHEAD_MS, None);
        let off = offset(phone);
        super::pick_next(&list, now, &off).cloned()
    }

    /// The days from `from` to `to` (both included) with an event in `calendar` (Clock's holidays calendar).
    pub fn days_with_events(phone: &Phone, calendar: i64, from: Day, to: Day) -> Vec<Day> {
        let (a, b) = span(from, to);
        let list = events(phone, a, b, Some(calendar));
        let off = offset(phone);
        super::event_days(&list, from, to, &off)
    }

    /// Today's events in the shown calendars ([`super::todays`]).
    pub fn today(phone: &Phone, now: i64) -> Vec<Event> {
        let off = offset(phone);
        let day = Day::local(now, off(now));
        let (a, b) = span(day, day);
        let list = events(phone, a, b, None);
        super::todays(&list, now, &off)
            .into_iter()
            .cloned()
            .collect()
    }
}

#[cfg(target_os = "android")]
mod insert {
    use jni::objects::JValue;

    use super::NewEvent;
    use crate::phone::Phone;

    /// Offers `event` to the phone's calendar apps through Android's "add an event", in a chooser titled
    /// `chooser_title` ("Add to calendar"). An error when no app on the phone takes events (say so in plain words).
    /// Needs the app open.
    pub fn add_with_chooser(
        phone: &Phone,
        event: &NewEvent,
        chooser_title: &str,
    ) -> Result<(), String> {
        let e = event.checked();
        phone.with_screen("no calendar app could take the event", |env, a| {
            let action = env.new_string("android.intent.action.INSERT")?;
            let i = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&action)],
            )?;
            let events = env
                .get_static_field(
                    "android/provider/CalendarContract$Events",
                    "CONTENT_URI",
                    "Landroid/net/Uri;",
                )?
                .l()?;
            env.call_method(
                &i,
                "setData",
                "(Landroid/net/Uri;)Landroid/content/Intent;",
                &[JValue::Object(&events)],
            )?;
            let put_s = |env: &mut jni::JNIEnv<'_>, k: &str, v: &str| -> jni::errors::Result<()> {
                let (k, v) = (env.new_string(k)?, env.new_string(v)?);
                env.call_method(
                    &i,
                    "putExtra",
                    "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                    &[JValue::Object(&k), JValue::Object(&v)],
                )?;
                Ok(())
            };
            put_s(env, "title", &e.title)?;
            if !e.location.trim().is_empty() {
                put_s(env, "eventLocation", &e.location)?;
            }
            if !e.notes.is_empty() {
                put_s(env, "description", &e.notes)?;
            }
            for (k, v) in [("beginTime", e.start), ("endTime", e.end)] {
                let k = env.new_string(k)?;
                env.call_method(
                    &i,
                    "putExtra",
                    "(Ljava/lang/String;J)Landroid/content/Intent;",
                    &[JValue::Object(&k), JValue::Long(v)],
                )?;
            }
            let k = env.new_string("allDay")?;
            env.call_method(
                &i,
                "putExtra",
                "(Ljava/lang/String;Z)Landroid/content/Intent;",
                &[JValue::Object(&k), JValue::Bool(u8::from(e.all_day))],
            )?;
            // CalendarContract.Events.AVAILABILITY_BUSY 0, AVAILABILITY_FREE 1
            let k = env.new_string("availability")?;
            env.call_method(
                &i,
                "putExtra",
                "(Ljava/lang/String;I)Landroid/content/Intent;",
                &[JValue::Object(&k), JValue::Int(if e.busy { 0 } else { 1 })],
            )?;
            let pm = env
                .call_method(
                    a,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )?
                .l()?;
            let found = env
                .call_method(
                    &i,
                    "resolveActivity",
                    "(Landroid/content/pm/PackageManager;)Landroid/content/ComponentName;",
                    &[JValue::Object(&pm)],
                )?
                .l()?;
            if found.is_null() {
                return Err(jni::errors::Error::NullPtr("no calendar app"));
            }
            let t = env.new_string(chooser_title)?;
            let chooser = env
                .call_static_method(
                    "android/content/Intent",
                    "createChooser",
                    "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                    &[JValue::Object(&i), JValue::Object(&t)],
                )?
                .l()?;
            env.call_method(
                a,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&chooser)],
            )?;
            Ok(())
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{
    allowed, ask, calendars, days_with_events, events, next, today, AHEAD_MS, PERMISSION,
};

#[cfg(target_os = "android")]
pub use insert::add_with_chooser;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;

    fn sydney(_at: i64) -> i64 {
        11 * HOUR
    }

    fn utc_ms(d: Day) -> i64 {
        d.number() * DAY_MS
    }

    fn ev(id: i64, begin: i64, end: i64, all_day: bool) -> Event {
        Event {
            id,
            calendar: 1,
            title: format!("e{id}"),
            begin,
            end,
            all_day,
        }
    }

    #[test]
    fn days_count_as_the_calendar() {
        assert_eq!(Day::new(1970, 1, 1).number(), 0);
        assert_eq!(Day::new(2000, 3, 1).number(), 11_017);
        assert_eq!(Day::new(1969, 12, 31).number(), -1);
        for n in [-800_000, -1, 0, 1, 11_016, 11_017, 20_820, 2_932_896] {
            assert_eq!(Day::from_number(n).number(), n);
        }
        assert_eq!(Day::from_number(20_819), Day::new(2027, 1, 1));
        assert_eq!(
            Day::new(2028, 2, 29).number() + 1,
            Day::new(2028, 3, 1).number()
        );
        // 6 Jan 2027 09:00 in Sydney is 5 Jan 22:00 UTC
        let at = utc_ms(Day::new(2027, 1, 5)) + 22 * HOUR;
        assert_eq!(Day::local(at, 11 * HOUR), Day::new(2027, 1, 6));
        assert_eq!(Day::local(at, 0), Day::new(2027, 1, 5));
    }

    #[test]
    fn lists_from_the_java() {
        let c = parse_calendars(
            r#"[{"id":3,"name":"Holidays in Australia","account":"a","colour":16711680,"visible":true},{"name":"no id"},"x"]"#,
        );
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].colour, 0xFF0000);
        let e = parse_events(
            r#"[{"id":2,"calendar":3,"title":"b","begin":200,"end":300,"all_day":false},
                {"id":1,"calendar":3,"title":"a","begin":100,"end":150},
                {"id":9,"begin":500,"end":400},
                {"id":8}]"#,
        );
        assert_eq!(e.iter().map(|e| e.id).collect::<Vec<_>>(), vec![1, 2]);
        assert!(parse_events("oops").is_empty());
    }

    #[test]
    fn the_next_event_as_the_kotlin() {
        let today = Day::new(2027, 1, 6);
        // 10 am Sydney on the 6th
        let now = utc_ms(today) - 11 * HOUR + 10 * HOUR;
        let started = ev(1, now - HOUR, now + HOUR, false);
        let later = ev(2, now + 3 * HOUR, now + 4 * HOUR, false);
        let tomorrow = ev(3, now + 25 * HOUR, now + 26 * HOUR, false);
        let all_day_today = ev(4, utc_ms(today), utc_ms(today) + DAY_MS, true);
        let all_day_past = ev(5, utc_ms(Day::new(2027, 1, 5)), utc_ms(today), true);
        let list = vec![
            started.clone(),
            later.clone(),
            tomorrow.clone(),
            all_day_today.clone(),
            all_day_past.clone(),
        ];
        assert_eq!(pick_next(&list, now, &sydney).unwrap().id, 2);
        // no timed one ahead: today's all-day one
        let only_all_day = vec![started, all_day_today, all_day_past.clone()];
        assert_eq!(pick_next(&only_all_day, now, &sydney).unwrap().id, 4);
        assert!(pick_next(&[all_day_past], now, &sydney).is_none());
        assert!(pick_next(&[], now, &sydney).is_none());
    }

    #[test]
    fn holiday_days_in_a_span() {
        let xmas = ev(
            1,
            utc_ms(Day::new(2026, 12, 25)),
            utc_ms(Day::new(2026, 12, 26)),
            true,
        );
        let boxing = ev(
            2,
            utc_ms(Day::new(2026, 12, 26)),
            utc_ms(Day::new(2026, 12, 27)),
            true,
        );
        // a three-day all-day event
        let long = ev(
            3,
            utc_ms(Day::new(2026, 12, 31)),
            utc_ms(Day::new(2027, 1, 3)),
            true,
        );
        // a timed event late on the 28th in Sydney is the 28th (UTC still the 28th, morning)
        let timed = ev(
            4,
            utc_ms(Day::new(2026, 12, 28)) - 11 * HOUR + 23 * HOUR,
            utc_ms(Day::new(2026, 12, 28)) - 11 * HOUR + 23 * HOUR + HOUR / 2,
            false,
        );
        let dup = ev(
            5,
            utc_ms(Day::new(2026, 12, 25)),
            utc_ms(Day::new(2026, 12, 26)),
            true,
        );
        let days = event_days(
            &[xmas, boxing, long, timed, dup],
            Day::new(2026, 12, 20),
            Day::new(2027, 1, 1),
            &sydney,
        );
        assert_eq!(
            days,
            vec![
                Day::new(2026, 12, 25),
                Day::new(2026, 12, 26),
                Day::new(2026, 12, 28),
                Day::new(2026, 12, 31),
                Day::new(2027, 1, 1),
            ]
        );
        let (a, b) = span(Day::new(2026, 12, 20), Day::new(2027, 1, 1));
        assert!(a < utc_ms(Day::new(2026, 12, 20)) - 11 * HOUR);
        assert!(b > utc_ms(Day::new(2027, 1, 2)));
    }

    #[test]
    fn todays_events() {
        let today = Day::new(2027, 1, 6);
        let now = utc_ms(today) - 11 * HOUR + 7 * HOUR;
        let morning = ev(1, now + HOUR, now + 2 * HOUR, false);
        let all_day = ev(2, utc_ms(today), utc_ms(today) + DAY_MS, true);
        let yesterday_all_day = ev(3, utc_ms(Day::new(2027, 1, 5)), utc_ms(today), true);
        let tomorrow = ev(4, now + 20 * HOUR, now + 21 * HOUR, false);
        // started last night, ends this morning
        let overnight = ev(5, now - 10 * HOUR, now - HOUR, false);
        let list = vec![morning, all_day, yesterday_all_day, tomorrow, overnight];
        let ids: Vec<i64> = today_fn(&list, now).iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![2, 5, 1]);
    }

    fn today_fn(list: &[Event], now: i64) -> Vec<&Event> {
        todays(list, now, &sydney)
    }

    #[test]
    fn new_events_on_whole_days() {
        let d = NewEvent::on_day("Runs out", Day::new(2026, 12, 29));
        assert_eq!(d.start, Day::new(2026, 12, 29).number() * DAY_MS);
        assert_eq!(d.checked(), d);
        // all day from a time in the day, ending at another: whole days, the last one included
        let e = NewEvent {
            start: d.start + 5 * 3_600_000,
            end: d.start + DAY_MS + 3_600_000,
            all_day: true,
            ..NewEvent::default()
        }
        .checked();
        assert_eq!((e.start, e.end), (d.start, d.start + 2 * DAY_MS));
        // an end before the start is moved up to it
        let t = NewEvent {
            start: 1000,
            end: 10,
            ..NewEvent::default()
        }
        .checked();
        assert_eq!(t.end, 1000);
    }
}
