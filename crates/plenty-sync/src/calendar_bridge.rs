//! "Add to calendar" straight onto the person's own calendar on Plenty Connect (the Kotlin `PlentyCalendarBridge`):
//! any Plenty app (Wallet's expiry dates, Warranty, Recipes' meal plans) puts an event there, reminder included,
//! without Android's chooser. Written in Plenty Calendar's own record format (an `events` record: `{ calendar, title,
//! start, end, allDay, tz, location, notes, reminders }`, all-day days as midnight UTC with the last day included) to
//! the person's default calendar: one of their own private Plenty Calendar calendars, never a shared one unless the
//! app passes it on purpose. Never put card numbers, barcodes or anything secret in the title or notes.

use serde_json::{json, Value};

use crate::client::Client;

/// The `events` collection.
pub const EVENTS: &str = "events";
/// The `calendars` collection.
pub const CALENDARS: &str = "calendars";
const DAY: i64 = 86_400_000;

/// The phone's time zone: its name (`Australia/Sydney`) and its offset from UTC at a moment (the shell reads both
/// from Android).
pub trait Zone {
    /// Its name.
    fn id(&self) -> String;
    /// Its offset from UTC at `at` (ms), in ms.
    fn offset(&self, at: i64) -> i64;
}

/// One calendar record as the server sends it, enough to choose one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    /// Its record id.
    pub id: String,
    /// Whose it is.
    pub owner: String,
    /// Who it's shared with.
    pub share: String,
    /// Deleted (or no data).
    pub deleted: bool,
    /// Plenty Calendar's kind (`own` for its own calendars).
    pub kind: Option<String>,
    /// Its name.
    pub name: Option<String>,
    /// Read only (a subscribed calendar).
    pub read_only: bool,
}

/// The person's default calendar among `all` (the Kotlin `pickCalendar`): their own (owner `me`), a Plenty Calendar
/// calendar, private, not deleted or read only. Plenty Calendar's first calendar (its `<phone>.1`) first, then by
/// name. None when there's none: never a family or shared calendar.
///
/// ```
/// use plenty_sync::calendar_bridge::{pick_calendar, Calendar};
/// let cal = |id: &str, share: &str| Calendar { id: id.into(), owner: "per_me".into(), share: share.into(), deleted: false, kind: Some("own".into()), name: None, read_only: false };
/// assert_eq!(pick_calendar(&[cal("dev.2", "private"), cal("dev.1", "private"), cal("dev.3", "household")], "per_me").as_deref(), Some("dev.1"));
/// assert_eq!(pick_calendar(&[cal("dev.3", "household")], "per_me"), None);
/// ```
pub fn pick_calendar(all: &[Calendar], me: &str) -> Option<String> {
    let mut mine: Vec<&Calendar> = all
        .iter()
        .filter(|c| {
            c.owner == me
                && !c.deleted
                && !c.read_only
                && c.kind.as_deref().is_none_or(|k| k == "own")
                && c.share == "private"
        })
        .collect();
    mine.sort_by_key(|c| {
        (
            !c.id.ends_with(".1"),
            c.name.as_deref().unwrap_or("").to_lowercase(),
            c.id.clone(),
        )
    });
    mine.first().map(|c| c.id.clone())
}

/// This app's record id for a new event (the Kotlin `recordId`): "<this phone's id, 12 characters>.ev-<24 letters
/// or digits>".
pub fn record_id(device: &str, unique: &str) -> String {
    let d: String = device.chars().take(12).collect();
    let u: String = unique
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(24)
        .collect();
    format!("{d}.ev-{u}")
}

/// The day `ms` falls on in `zone`, as the server keeps all-day days: midnight UTC that day.
pub fn wire_day(ms: i64, zone: &dyn Zone) -> i64 {
    (ms + zone.offset(ms)).div_euclid(DAY) * DAY
}

fn is_midnight(ms: i64, zone: &dyn Zone) -> bool {
    (ms + zone.offset(ms)).rem_euclid(DAY) == 0
}

/// One event to add. `start`/`end` in ms; all-day: any time on the first and last day (the last day included; an end
/// at midnight counts as the day before), in the phone's time zone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Event {
    /// Its title.
    pub title: String,
    /// When it starts.
    pub start: i64,
    /// When it ends.
    pub end: i64,
    /// All day.
    pub all_day: bool,
    /// Where.
    pub location: Option<String>,
    /// Notes.
    pub notes: Option<String>,
    /// One reminder this many minutes before (20160 = 14 days), or none.
    pub reminder_minutes: Option<i64>,
}

/// The event as Plenty Calendar keeps it on the server (the Kotlin `eventData`, field for field).
pub fn event_data(calendar: &str, e: &Event, zone: &dyn Zone) -> Value {
    let (start, end) = if e.all_day {
        let first = wire_day(e.start, zone);
        let end_day = if e.end > e.start && is_midnight(e.end, zone) {
            e.end - 1
        } else {
            e.end
        };
        (first, first.max(wire_day(end_day, zone)))
    } else {
        (e.start, e.start.max(e.end))
    };
    let reminders: Vec<i64> = e.reminder_minutes.filter(|m| *m >= 0).into_iter().collect();
    json!({
        "calendar": calendar,
        "title": e.title,
        "start": start,
        "end": end,
        "allDay": e.all_day,
        "tz": zone.id(),
        "location": e.location.clone().unwrap_or_default(),
        "notes": e.notes.clone().unwrap_or_default(),
        "reminders": reminders,
    })
}

/// Every calendar the server shows this person (theirs, shared with them, the household's).
pub fn calendars(client: &Client) -> Option<Vec<Calendar>> {
    let mut found: Vec<Calendar> = Vec::new();
    let mut since = 0i64;
    for _ in 0..20 {
        let answer = client
            .call_sync(
                "GET",
                &format!("/api/v1/sync?c={CALENDARS}&since={since}&limit=1000"),
                None,
            )
            .ok()?;
        for c in answer
            .get("changes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if c.get("c").and_then(Value::as_str) != Some(CALENDARS) {
                continue;
            }
            let Some(id) = c.get("id").and_then(Value::as_str) else {
                continue;
            };
            let data = c.get("data").filter(|d| d.is_object());
            let cal = Calendar {
                id: id.to_string(),
                owner: c
                    .get("owner")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                share: c
                    .get("share")
                    .and_then(Value::as_str)
                    .unwrap_or("private")
                    .to_string(),
                deleted: c.get("deleted").and_then(Value::as_bool) == Some(true) || data.is_none(),
                kind: data
                    .and_then(|d| d.get("kind"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                name: data
                    .and_then(|d| d.get("name"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                read_only: data
                    .and_then(|d| d.get("readOnly"))
                    .and_then(Value::as_bool)
                    == Some(true),
            };
            found.retain(|f| f.id != cal.id);
            found.push(cal);
        }
        since = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
        if answer.get("more").and_then(Value::as_bool) != Some(true) {
            break;
        }
    }
    Some(found)
}

/// Adds an event to `calendar` (only one the person picked) or the person's default: true when it's on the server.
/// False when it can't (not joined, no private Plenty Calendar calendar yet, the server can't be reached): the app
/// then falls back to Android's "add event". Call away from the screen's thread.
pub fn add(client: &Client, event: &Event, zone: &dyn Zone, calendar: Option<&str>) -> bool {
    if !client.is_joined() {
        return false;
    }
    let (Some(me), Some(device)) = (client.person_id(), client.device_id()) else {
        return false;
    };
    let target = match calendar {
        Some(c) => c.to_string(),
        None => match calendars(client).and_then(|all| pick_calendar(&all, &me)) {
            Some(c) => c,
            None => return false,
        },
    };
    let unique: String = plenty_crypto::keys::random_bytes(12)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let change = json!({
        "c": EVENTS,
        "id": record_id(&device, &unique),
        "base": 0,
        // an event is shared the way its calendar is, whatever this says
        "share": "private",
        "deleted": false,
        "data": event_data(&target, event, zone),
    });
    let Ok(answer) = client.call_sync(
        "POST",
        "/api/v1/sync",
        Some(&json!({ "changes": [change] })),
    ) else {
        return false;
    };
    answer
        .get("results")
        .and_then(Value::as_array)
        .and_then(|r| r.first())
        .and_then(|r| r.get("ok"))
        .and_then(Value::as_bool)
        == Some(true)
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

    struct Sydney;
    impl Zone for Sydney {
        fn id(&self) -> String {
            "Australia/Sydney".into()
        }
        fn offset(&self, _at: i64) -> i64 {
            11 * 3_600_000
        }
    }

    #[test]
    fn all_day_days_as_the_kotlin() {
        // 6 Jan 2027 09:00 in Sydney is 5 Jan 22:00 UTC: the day is the 6th
        let six_am_sydney = 1_799_190_000_000 - 11 * 3_600_000; // some time on a Sydney day
        let day = wire_day(six_am_sydney, &Sydney);
        assert_eq!(day.rem_euclid(DAY), 0);
        // an end at midnight is the end of the day before
        let midnight_next = day + DAY - 11 * 3_600_000;
        let e = Event {
            title: "Away".into(),
            start: six_am_sydney,
            end: midnight_next,
            all_day: true,
            ..Event::default()
        };
        let d = event_data("dev.1", &e, &Sydney);
        assert_eq!(
            (d["start"].as_i64(), d["end"].as_i64()),
            (Some(day), Some(day))
        );
        assert_eq!(d["tz"], "Australia/Sydney");
        assert_eq!(d["reminders"], json!([]));
        let timed = Event {
            title: "Dentist".into(),
            start: 10,
            end: 5,
            reminder_minutes: Some(30),
            ..Event::default()
        };
        let d = event_data("dev.1", &timed, &Sydney);
        assert_eq!(
            (
                d["start"].as_i64(),
                d["end"].as_i64(),
                d["reminders"].clone()
            ),
            (Some(10), Some(10), json!([30]))
        );
        assert_eq!(
            record_id("dev_abcdefghijklmnop", "a-b-c"),
            "dev_abcdefgh.ev-abc"
        );
    }
}
