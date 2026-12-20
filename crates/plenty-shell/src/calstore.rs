//! Android's calendar store, both ways (docs/SHELL.md "Calendar store"; Plenty Calendar design handover 1.0.0 §12
//! item 3, branch `calendar-core`): phone accounts' calendars (DAVx⁵, Google and others) read and changed, and an
//! app's own read-only local account (Calendar's Show in other apps, so Plenty Clock and widgets see its calendars).
//! [`calendar`](crate::calendar) stays the simple read-only view (Clock's).
//!
//! The Java side (`PlentyCalendarStore`) only passes things through: the calendars, one calendar's stored events with
//! their reminders and people, and a batch of [`Op`]s Rust built. Titles and places are personal: never logged.
//!
//! ```
//! use plenty_shell::calstore::{Op, ops_json};
//! use serde_json::json;
//! let ops = vec![
//!     Op::insert("events", json!({"calendar_id": 4, "title": "Dentist", "dtstart": 0, "dtend": 3_600_000, "eventTimezone": "UTC"})),
//!     Op::insert_for_new_event("reminders", 0, json!({"minutes": 10, "method": 1})),
//! ];
//! assert!(ops_json(&ops).contains("\"event_ref\":0"));
//! ```

use serde::Deserialize;
use serde_json::{json, Value};

/// Android's local account type (`CalendarContract.ACCOUNT_TYPE_LOCAL`).
pub const LOCAL: &str = "LOCAL";
/// Calendars may only be read by others (`CAL_ACCESS_READ`).
pub const ACCESS_READ: i64 = 200;
/// The owner can change everything (`CAL_ACCESS_OWNER`).
pub const ACCESS_OWNER: i64 = 700;
/// Events can be changed from this level up (`CAL_ACCESS_CONTRIBUTOR`).
pub const ACCESS_CONTRIBUTOR: i64 = 500;
/// A notification reminder (`Reminders.METHOD_ALERT`).
pub const METHOD_ALERT: i64 = 1;
/// An email reminder (`Reminders.METHOD_EMAIL`).
pub const METHOD_EMAIL: i64 = 2;

/// One calendar in Android's store.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct StoreCalendar {
    /// Android's id.
    pub id: i64,
    /// Its `NAME` (an app's own key for it).
    #[serde(default)]
    pub key: String,
    /// The name shown.
    #[serde(default)]
    pub name: String,
    /// The account.
    #[serde(default)]
    pub account: String,
    /// The account's type (`LOCAL`, `bitfire.at.davdroid`, `com.google`…).
    #[serde(default)]
    pub account_type: String,
    /// Its colour, Android's signed ARGB.
    #[serde(default)]
    pub colour: i64,
    /// Shown in calendar apps.
    #[serde(default)]
    pub visible: bool,
    /// Its access level.
    #[serde(default)]
    pub access: i64,
    /// The owner's account.
    #[serde(default)]
    pub owner: String,
    /// It syncs.
    #[serde(default)]
    pub sync: bool,
}

impl StoreCalendar {
    /// One of an app's own local account's calendars (`account`'s).
    pub fn is_own(&self, account: &str) -> bool {
        self.account_type == LOCAL && self.account == account
    }

    /// Events in it can be changed here.
    pub fn writable(&self) -> bool {
        self.access >= ACCESS_CONTRIBUTOR
    }
}

/// A reminder on a stored event.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct StoreReminder {
    /// Minutes before.
    #[serde(default)]
    pub minutes: i64,
    /// [`METHOD_ALERT`] or [`METHOD_EMAIL`].
    #[serde(default)]
    pub method: i64,
}

/// Someone invited to a stored event.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct StoreAttendee {
    /// Their name.
    #[serde(default)]
    pub name: String,
    /// Their email.
    #[serde(default)]
    pub email: String,
    /// Android's attendee status.
    #[serde(default)]
    pub status: i64,
    /// Android's relationship (2 the organiser).
    #[serde(default)]
    pub relationship: i64,
}

/// One stored event (its row, not each time it happens).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct StoreEvent {
    /// Android's id.
    pub id: i64,
    /// Its title (personal).
    #[serde(default)]
    pub title: String,
    /// Its description.
    #[serde(default)]
    pub description: String,
    /// Where.
    #[serde(default)]
    pub location: String,
    /// Starts (ms). All day: midnight UTC on its first day.
    #[serde(default)]
    pub dtstart: i64,
    /// Ends (ms), or 0 for a repeating event (then `duration`).
    #[serde(default)]
    pub dtend: i64,
    /// RFC 5545 duration of a repeating event (`P3600S`, `P1D`).
    #[serde(default)]
    pub duration: String,
    /// All day.
    #[serde(default)]
    pub all_day: bool,
    /// Its zone.
    #[serde(default)]
    pub tz: String,
    /// Its repeat rule.
    #[serde(default)]
    pub rrule: String,
    /// Skipped times.
    #[serde(default)]
    pub exdate: String,
    /// Android's status (0 tentative, 1 confirmed, 2 cancelled).
    #[serde(default)]
    pub status: i64,
    /// Busy 0, free 1.
    #[serde(default)]
    pub availability: i64,
    /// Android's access level.
    #[serde(default)]
    pub access: i64,
    /// Its own colour, or 0.
    #[serde(default)]
    pub colour: i64,
    /// An app's own mark on it (`SYNC_DATA1`).
    #[serde(default)]
    pub sync1: String,
    /// A second mark (`SYNC_DATA2`).
    #[serde(default)]
    pub sync2: String,
    /// The organiser's email.
    #[serde(default)]
    pub organizer: String,
    /// The repeating event a changed time belongs to, or 0.
    #[serde(default)]
    pub original_id: i64,
    /// The time it replaces (ms), or 0.
    #[serde(default)]
    pub original_time: i64,
    /// Its reminders.
    #[serde(default)]
    pub reminders: Vec<StoreReminder>,
    /// People invited.
    #[serde(default)]
    pub attendees: Vec<StoreAttendee>,
}

/// One change to Android's store.
#[derive(Debug, Clone, PartialEq)]
pub struct Op(Value);

impl Op {
    /// Adds a row to a table (`calendars`, `events`, `reminders`, `attendees`): column → value.
    pub fn insert(table: &str, values: Value) -> Op {
        Op(json!({"op": "insert", "table": table, "values": values}))
    }

    /// Adds a reminder or person to an event added earlier in the same batch (`event` its place in the batch).
    pub fn insert_for_new_event(table: &str, event: usize, values: Value) -> Op {
        Op(json!({"op": "insert", "table": table, "values": values, "event_ref": event}))
    }

    /// Changes a row.
    pub fn update(table: &str, id: i64, values: Value) -> Op {
        Op(json!({"op": "update", "table": table, "id": id, "values": values}))
    }

    /// Removes a row.
    pub fn delete(table: &str, id: i64) -> Op {
        Op(json!({"op": "delete", "table": table, "id": id}))
    }

    /// Removes every reminder (or person) of an event.
    pub fn delete_of_event(table: &str, event: i64) -> Op {
        Op(json!({"op": "delete", "table": table, "event_id": event}))
    }
}

/// The batch as the Java side reads it.
pub fn ops_json(ops: &[Op]) -> String {
    Value::Array(ops.iter().map(|o| o.0.clone()).collect()).to_string()
}

/// Every calendar from the Java side's JSON (bad entries left out).
pub fn parse_calendars(json: &str) -> Vec<StoreCalendar> {
    serde_json::from_str::<Vec<Value>>(json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// Every event from the Java side's JSON.
pub fn parse_events(json: &str) -> Vec<StoreEvent> {
    serde_json::from_str::<Vec<Value>>(json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// The answer to a batch: the new ids (or rows changed) in order, or the problem.
pub fn parse_answer(json: &str) -> Result<Vec<i64>, String> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Array(a)) => Ok(a.iter().map(|x| x.as_i64().unwrap_or(0)).collect()),
        Ok(v) => Err(v
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("the calendar store said no")
            .to_string()),
        Err(_) => Err("the calendar store said no".into()),
    }
}

/// Add to calendar (Plenty Core 0.34.0, plan 2.10): the batch that adds one all-day event to each of `calendars`
/// (Android's ids), each with its reminder.
///
/// ```
/// use plenty_shell::calstore::{add_ops, ops_json};
/// use plenty_ui::add_to_calendar::{CalendarDraft, Remind};
/// let d = CalendarDraft { title: "Warranty ends".into(), notes: String::new(), date: (2027, 3, 20) };
/// let ops = add_ops(&d, &[4, 7], Remind::WeeksBefore(1)).unwrap();
/// assert_eq!(ops.len(), 4, "an event and its reminder in each");
/// let j: serde_json::Value = serde_json::from_str(&ops_json(&ops)).unwrap();
/// assert_eq!(j[3]["event_ref"], 2);
/// assert_eq!(j[1]["values"]["minutes"], 7 * 24 * 60 - 9 * 60);
/// assert!(add_ops(&d, &[], Remind::None).unwrap().is_empty());
/// ```
pub fn add_ops(
    draft: &plenty_ui::add_to_calendar::CalendarDraft,
    calendars: &[i64],
    remind: plenty_ui::add_to_calendar::Remind,
) -> Result<Vec<Op>, String> {
    use plenty_ui::add_to_calendar::{remind_minutes, start_ms};
    let minutes = remind_minutes(draft.date, remind)?;
    let start = start_ms(draft.date)
        .ok_or_else(|| plenty_ui::words::word("plenty_core_cal_bad_day").to_string())?;
    let mut ops = Vec::new();
    for id in calendars {
        let at = ops.len();
        ops.push(Op::insert(
            "events",
            json!({
                "calendar_id": id,
                "title": draft.title,
                "description": draft.notes,
                "dtstart": start,
                "dtend": start + 86_400_000,
                "allDay": 1,
                "eventTimezone": "UTC",
            }),
        ));
        if let Some(m) = minutes {
            ops.push(Op::insert_for_new_event(
                "reminders",
                at,
                json!({"minutes": m, "method": METHOD_ALERT}),
            ));
        }
    }
    Ok(ops)
}

/// A new calendar in the app's own local account (`account`, "Plenty Wallet"), shown in every calendar app on the
/// phone: Add to calendar's "New calendar". Apply it as that account.
///
/// ```
/// let op = plenty_shell::calstore::new_calendar_op("Warranties", "Plenty Warranty", 0x2FBF71);
/// let j = plenty_shell::calstore::ops_json(&[op]);
/// assert!(j.contains("\"calendar_displayName\":\"Warranties\""));
/// assert!(j.contains("\"calendar_access_level\":700"));
/// ```
pub fn new_calendar_op(name: &str, account: &str, colour: u32) -> Op {
    let argb = i64::from(0xFF00_0000u32 | (colour & 0x00FF_FFFF)) - (1i64 << 32);
    Op::insert(
        "calendars",
        json!({
            "account_name": account,
            "account_type": LOCAL,
            "name": format!("plenty-added:{}", name.trim()),
            "calendar_displayName": name.trim(),
            "calendar_color": argb,
            "calendar_access_level": ACCESS_OWNER,
            "ownerAccount": account,
            "visible": 1,
            "sync_events": 1,
        }),
    )
}

/// The calendars an event can be added to, for the sheet (`plenty_ui::add_to_calendar::Sheet::new`): those that
/// are shown and can be written, each with the words for its account ("On this phone" for a local one).
pub fn addable(all: &[StoreCalendar]) -> Vec<(i64, String, String)> {
    all.iter()
        .filter(|c| c.visible && c.writable())
        .map(|c| {
            let account = if c.account_type == LOCAL {
                plenty_ui::words::word("plenty_core_cal_on_phone").to_string()
            } else {
                c.account.clone()
            };
            let name = if c.name.trim().is_empty() {
                c.account.clone()
            } else {
                c.name.clone()
            };
            (c.id, name, account)
        })
        .collect()
}

/// Where Add to calendar adds, chosen once and kept with the Open with choices (`apps::OpenKind::Calendar`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalendarApp {
    /// Here: the phone's calendars, on the sheet.
    Here,
    /// Another app's own new-event screen (Plenty Calendar first).
    App(String),
}

/// The kept choice's word for [`CalendarApp::Here`].
pub const HERE: &str = "here";

impl CalendarApp {
    /// From the kept choice.
    ///
    /// ```
    /// use plenty_shell::calstore::CalendarApp;
    /// assert_eq!(CalendarApp::from_kept(Some("here")), Some(CalendarApp::Here));
    /// assert_eq!(
    ///     CalendarApp::from_kept(Some("org.plentysoftware.calendar")),
    ///     Some(CalendarApp::App("org.plentysoftware.calendar".into()))
    /// );
    /// assert_eq!(CalendarApp::from_kept(None), None);
    /// ```
    pub fn from_kept(kept: Option<&str>) -> Option<CalendarApp> {
        match kept.map(str::trim) {
            None | Some("") => None,
            Some(HERE) => Some(CalendarApp::Here),
            Some(p) => Some(CalendarApp::App(p.to_string())),
        }
    }

    /// As it's kept.
    pub fn kept(&self) -> &str {
        match self {
            CalendarApp::Here => HERE,
            CalendarApp::App(p) => p,
        }
    }
}

#[cfg(target_os = "android")]
mod adding {
    use super::{add_ops, addable, apply, calendars, new_calendar_op, CalendarApp};
    use crate::apps::{Handler, OpenKind};
    use crate::phone::{class, Phone};
    use jni::objects::JValue;
    use plenty_ui::add_to_calendar::{remind_minutes, CalendarDraft, Remind, Sheet};

    /// Where Add to calendar adds, when the person chose (None: ask, with [`calendar_apps`]).
    pub fn calendar_app(phone: &Phone) -> Option<CalendarApp> {
        CalendarApp::from_kept(crate::apps::kept(phone).get(OpenKind::Calendar))
    }

    /// Keeps where Add to calendar adds (changeable in Settings), or asks again with None.
    pub fn keep_calendar_app(phone: &Phone, app: Option<&CalendarApp>) -> Result<(), String> {
        crate::apps::keep(phone, OpenKind::Calendar, app.map(CalendarApp::kept))
    }

    /// The calendar apps to offer besides "Here" (`plenty_core_cal_here`), Plenty Calendar first.
    pub fn calendar_apps(phone: &Phone) -> Vec<Handler> {
        crate::apps::order(
            crate::apps::handlers(phone, OpenKind::Calendar, ""),
            OpenKind::Calendar.prefer(),
        )
    }

    /// The sheet for the phone's calendars, `last` (the ids used last time) ticked.
    pub fn sheet(phone: &Phone, last: &[i64]) -> Sheet {
        Sheet::new(addable(&calendars(phone)), last)
    }

    /// Adds the event as the sheet says: a new calendar first when named (in the app's own local account,
    /// `account`), then the event and its reminder in every calendar chosen. Answers the calendars' names (for
    /// `plenty_ui::add_to_calendar::added_words`), or the problem in words. Needs the calendar permission
    /// (`permission::fix(Need::Calendar)`).
    pub fn add(
        phone: &Phone,
        account: &str,
        colour: u32,
        draft: &CalendarDraft,
        sheet: &Sheet,
    ) -> Result<Vec<String>, String> {
        sheet.ready(draft.date)?;
        if !super::allowed(phone) {
            return Err(plenty_ui::words::word("plenty_core_cal_not_allowed").to_string());
        }
        let mut ids = sheet.chosen();
        let mut names: Vec<String> = sheet
            .calendars
            .iter()
            .filter(|c| c.ticked)
            .map(|c| c.name.clone())
            .collect();
        let new_name = sheet.new_name.trim();
        if !new_name.is_empty() {
            let made = apply(
                phone,
                &[new_calendar_op(new_name, account, colour)],
                account,
            )?;
            if let Some(id) = made.first().copied().filter(|id| *id > 0) {
                ids.push(id);
                names.push(new_name.to_string());
            }
        }
        apply(phone, &add_ops(draft, &ids, sheet.remind)?, "")?;
        Ok(names)
    }

    /// Hands the event to another calendar app's own new-event screen (the reminder's minutes go with it, for a
    /// Plenty app that reads them). False when that app couldn't take it.
    pub fn open_in_app(
        phone: &Phone,
        package: &str,
        draft: &CalendarDraft,
        remind: Remind,
    ) -> bool {
        let minutes = remind_minutes(draft.date, remind)
            .ok()
            .flatten()
            .and_then(|m| i32::try_from(m).ok())
            .unwrap_or(-1);
        let (y, m, d) = draft.date;
        phone
            .with_screen("the event couldn't be handed over", |env, a| {
                let cls = class(env, a, "org.plentysoftware.shell.PlentyOpenWith")?;
                let (p, t, n) = (
                    env.new_string(package)?,
                    env.new_string(&draft.title)?,
                    env.new_string(&draft.notes)?,
                );
                env.call_static_method(
                    &cls,
                    "newEvent",
                    "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;IIII)Z",
                    &[
                        JValue::Object(a),
                        JValue::Object(&p),
                        JValue::Object(&t),
                        JValue::Object(&n),
                        JValue::Int(y),
                        JValue::Int(i32::try_from(m).unwrap_or(1)),
                        JValue::Int(i32::try_from(d).unwrap_or(1)),
                        JValue::Int(minutes),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use adding::{add, calendar_app, calendar_apps, keep_calendar_app, open_in_app, sheet};

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::{
        ops_json, parse_answer, parse_calendars, parse_events, Op, StoreCalendar, StoreEvent,
    };
    use crate::phone::{class, Phone};

    /// Reading the calendars.
    pub const READ: &str = "android.permission.READ_CALENDAR";
    /// Changing them.
    pub const WRITE: &str = "android.permission.WRITE_CALENDAR";
    const STORE: &str = "org.plentysoftware.shell.PlentyCalendarStore";

    /// Whether the app may read and change the calendars.
    pub fn allowed(phone: &Phone) -> bool {
        crate::permission::has(phone, READ) && crate::permission::has(phone, WRITE)
    }

    /// Asks for both (Android's own question). Needs the app open.
    pub fn ask(phone: &Phone) -> Result<(), String> {
        crate::permission::ask(phone, &[READ, WRITE])
    }

    fn text_call(
        phone: &Phone,
        method: &str,
        sig: &str,
        long: Option<i64>,
        strings: &[&str],
    ) -> String {
        phone
            .with("the calendar store couldn't be reached", |env, c| {
                let cls = class(env, c, STORE)?;
                let mut held = Vec::new();
                for s in strings {
                    held.push(env.new_string(s)?);
                }
                let mut args: Vec<JValue<'_, '_>> = vec![JValue::Object(c)];
                if let Some(n) = long {
                    args.push(JValue::Long(n));
                }
                for s in &held {
                    args.push(JValue::Object(s));
                }
                let r = env.call_static_method(&cls, method, sig, &args)?.l()?;
                if r.is_null() {
                    return Ok(String::new());
                }
                let s: String = env.get_string(&JString::from(r))?.into();
                Ok(s)
            })
            .unwrap_or_default()
    }

    /// Every calendar in the store (empty without permission).
    pub fn calendars(phone: &Phone) -> Vec<StoreCalendar> {
        if !crate::permission::has(phone, READ) {
            return Vec::new();
        }
        parse_calendars(&text_call(
            phone,
            "calendars",
            "(Landroid/content/Context;)Ljava/lang/String;",
            None,
            &[],
        ))
    }

    /// One calendar's stored events, with reminders and people (empty without permission).
    pub fn events(phone: &Phone, calendar: i64) -> Vec<StoreEvent> {
        if !crate::permission::has(phone, READ) {
            return Vec::new();
        }
        parse_events(&text_call(
            phone,
            "events",
            "(Landroid/content/Context;J)Ljava/lang/String;",
            Some(calendar),
            &[],
        ))
    }

    /// Applies a batch, as `account` (the app's own local account) when it isn't empty: the new ids in order.
    pub fn apply(phone: &Phone, ops: &[Op], account: &str) -> Result<Vec<i64>, String> {
        if ops.is_empty() {
            return Ok(Vec::new());
        }
        if !allowed(phone) {
            return Err("the calendar permission isn't given".into());
        }
        let answer = text_call(
            phone,
            "apply",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            None,
            &[&ops_json(ops), account],
        );
        parse_answer(&answer)
    }

    /// Asks the phone's accounts to sync their calendars now.
    pub fn request_sync(phone: &Phone) {
        let _ = phone.with("the accounts couldn't be asked to sync", |env, c| {
            let cls = class(env, c, STORE)?;
            env.call_static_method(
                &cls,
                "requestSync",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        });
    }
}

#[cfg(target_os = "android")]
pub use android::{allowed, apply, ask, calendars, events, request_sync, READ, WRITE};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_java_side_gives() {
        let c = parse_calendars(
            r#"[{"id":4,"key":"plenty:1","name":"Work","account":"me@x.org","account_type":"bitfire.at.davdroid","colour":-16776961,"visible":true,"access":700,"owner":"me@x.org","sync":true},{"bad":1}]"#,
        );
        assert_eq!(c.len(), 1);
        assert!(c[0].writable());
        assert!(!c[0].is_own("Plenty Calendar"));
        let e = parse_events(
            r#"[{"id":9,"title":"x","dtstart":1,"rrule":"FREQ=DAILY","duration":"P3600S","reminders":[{"minutes":10,"method":1}]}]"#,
        );
        assert_eq!(e[0].reminders[0].minutes, 10);
        assert_eq!(parse_answer("[12,1]"), Ok(vec![12, 1]));
        assert!(parse_answer(r#"{"error":"SecurityException"}"#).is_err());
    }

    #[test]
    fn builds_a_batch() {
        let ops = vec![
            Op::update("events", 3, json!({"title": "y"})),
            Op::delete_of_event("reminders", 3),
            Op::delete("events", 4),
        ];
        let j: Value = serde_json::from_str(&ops_json(&ops)).unwrap();
        assert_eq!(j[1]["event_id"], json!(3));
        assert_eq!(j[2]["op"], json!("delete"));
    }
}
