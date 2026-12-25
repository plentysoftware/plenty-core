//! Reminders (docs/SHELL.md "Reminders"): a notification at a time, with up to three buttons. The app plans them, as
//! it plans alarms ([`crate::alarm::plan`]): the whole plan at once, each [`Reminder`] carrying everything needed to
//! show it without the app (its words, channel, buttons and the place a tap opens). The shell's receiver
//! `PlentyReminder` keeps the plan as [`PLAN_FILE`] in the app's own files, sets each with Android's exact alarms
//! (`setExactAndAllowWhileIdle`; as close as Android allows when "Alarms and reminders" is off), and when one comes
//! due posts its notification first, takes it out of the plan, then hands [`Event::Shown`] to the app's optional
//! `reminder` hook, to plan the next ones. A button (To Do's Mark done) goes through the shell's `PlentyNotice` to the
//! app's notification hook, `plenty_notification_action(button id, note)`, as every notification button does.
//!
//! After a restart, an update, a clock or time-zone change and a change to exact alarms the shell sets them all
//! again from the file alone and hands [`Event::Reset`] (a reminder for a time of day needs planning again after a
//! zone change). One that came due while the phone was off is shown late ([`Event::Late`]) if it's at most
//! [`LATE_MS`] old; an older one is handed over as [`Event::Missed`] and dropped.
//!
//! Unlike alarms they don't ring, don't show in the status bar's alarm clock, and aren't readable before the first
//! unlock: the plan holds the app's words (a to-do's title), so it stays in the app's usual storage.
//!
//! ```
//! use plenty_shell::remind::{Button, Plan, Reminder};
//! let mut r = Reminder::new("todo-1", 1_797_134_700_000, -42);
//! r.title = "Put the bins out".into();
//! r.text = "House".into();
//! r.channel = "due".into();
//! r.open = "list:House".into();
//! r.buttons = vec![Button::new("done:todo-1", "Mark done")];
//! let plan = Plan::of(&[r]).unwrap();
//! assert!(plan.to_json().contains("\"buttons\""));
//! ```

use serde::{Deserialize, Serialize};

pub use crate::alarm::Reset;

/// The plan's file name, in the app's files folder (the shell's `PlentyReminder` reads the same name).
pub const PLAN_FILE: &str = "plenty_reminders.json";

/// The most reminders a plan may hold (Android allows an app 500 alarms in all; To Do sets 40).
pub const MAX: usize = 200;

/// The longest a reminder's id (and a button's id) may be.
pub const ID_MAX: usize = 200;

/// The longest a reminder's words may be (title, text, each button), in characters.
pub const WORDS_MAX: usize = 1000;

/// The channel of a quiet reminder: nothing is shown, the app only hears [`Event::Shown`] (or `Late`, `Missed`) and
/// does the work itself (Talk's scheduled texts, sent on the minute as 0.20.4 sent them, with no notification).
pub const QUIET: &str = "plenty-quiet";

/// How late a reminder that came due while the phone was off may be and still show (12 hours).
pub const LATE_MS: i64 = 12 * 60 * 60 * 1000;

/// A button on a reminder's notification: its id comes back to the app's notification hook, or, with `open`, it
/// opens the app at that place straight away (Wallet's Show pass; Android 12 and newer won't let a button that
/// comes back to the app open a screen).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    /// What comes back to `plenty_notification_action` (To Do: `done:<to-do id>`).
    pub id: String,
    /// Its words ("Mark done").
    pub label: String,
    /// The place it opens the app at (`plenty_open`, read with `widget::opened_at`); "" for a button that comes
    /// back to the notification hook instead (Plenty Core 0.12.0, branch `wallet-core`).
    pub open: String,
}

impl Button {
    /// A button that comes back to the app's notification hook.
    pub fn new(id: &str, label: &str) -> Button {
        Button {
            id: id.into(),
            label: label.into(),
            open: String::new(),
        }
    }

    /// A button that opens the app at `place` (Wallet's "Show pass", opening `card:<id>`).
    ///
    /// ```
    /// use plenty_shell::remind::Button;
    /// let b = Button::opens("show:pass-1", "Show pass", "card:pass-1");
    /// assert_eq!(b.open, "card:pass-1");
    /// ```
    pub fn opens(id: &str, label: &str, place: &str) -> Button {
        Button {
            id: id.into(),
            label: label.into(),
            open: place.into(),
        }
    }
}

/// One planned reminder: when, and everything needed to show it without the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reminder {
    /// The app's own id for it (To Do: the to-do's id). Setting one with the same id again replaces it.
    pub id: String,
    /// When it shows, in milliseconds since 1970 (UTC).
    pub at: i64,
    /// The notification's number: showing the same number again replaces it, and `notify::cancel` takes it away (To
    /// Do keeps 0.20.4's: the id's Java hash code).
    pub note: i32,
    /// Its title (the to-do).
    pub title: String,
    /// Its line (the list).
    pub text: String,
    /// The channel (made by the app first with `notify::channel`, under the Kotlin app's id: To Do's `due`);
    /// [`QUIET`] shows nothing.
    pub channel: String,
    /// The place a tap opens the app at (`plenty_open`, as a widget's); "" opens it as it was.
    pub open: String,
    /// Up to three buttons.
    pub buttons: Vec<Button>,
}

impl Default for Reminder {
    fn default() -> Self {
        Reminder {
            id: String::new(),
            at: 0,
            note: 0,
            title: String::new(),
            text: String::new(),
            channel: "reminders".into(),
            open: String::new(),
            buttons: Vec::new(),
        }
    }
}

fn clip(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(WORDS_MAX)
        .collect()
}

fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= ID_MAX && !id.chars().any(char::is_control)
}

impl Reminder {
    /// A reminder with this id, time and notification number; fill in the words.
    pub fn new(id: &str, at: i64, note: i32) -> Reminder {
        Reminder {
            id: id.into(),
            at,
            note,
            ..Reminder::default()
        }
    }

    /// The reminder as the shell keeps it, or why it can't be: a plain id (up to [`ID_MAX`]) and a time are needed,
    /// and each button a plain id; at most three buttons; words cut to [`WORDS_MAX`]; an empty channel is
    /// `reminders`.
    pub fn checked(&self) -> Result<Reminder, String> {
        let mut r = self.clone();
        if !plain_id(&r.id) {
            return Err("a reminder needs a plain id of up to 200 characters".into());
        }
        if r.at <= 0 {
            return Err("a reminder needs a time".into());
        }
        if r.buttons.len() > 3 {
            return Err("a reminder has at most three buttons".into());
        }
        if r.buttons.iter().any(|b| !plain_id(&b.id)) {
            return Err("a reminder's button needs a plain id".into());
        }
        r.title = clip(&r.title);
        r.text = clip(&r.text);
        for b in &mut r.buttons {
            b.label = clip(&b.label);
            b.open = clip(&b.open);
        }
        if r.channel.trim().is_empty() {
            r.channel = "reminders".into();
        }
        r.open = clip(&r.open);
        Ok(r)
    }

    /// The reminder as JSON, as the shell's Java reads it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The whole plan.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Plan {
    /// The reminders, soonest first.
    #[serde(default)]
    pub reminders: Vec<Reminder>,
}

impl Plan {
    /// A plan from these reminders: each checked (one that can't be kept is an error), one per id (the last wins),
    /// soonest first, at most [`MAX`].
    pub fn of(reminders: &[Reminder]) -> Result<Plan, String> {
        let mut out: Vec<Reminder> = Vec::with_capacity(reminders.len());
        for r in reminders {
            let r = r.checked()?;
            out.retain(|o| o.id != r.id);
            out.push(r);
        }
        if out.len() > MAX {
            return Err("a plan holds at most 200 reminders".into());
        }
        out.sort_by_key(|r| r.at);
        Ok(Plan { reminders: out })
    }

    /// The plan in its file. Broken or missing is an empty plan; a reminder that can't be read is left out.
    pub fn from_json(text: &str) -> Plan {
        let Ok(serde_json::Value::Object(top)) = serde_json::from_str::<serde_json::Value>(text)
        else {
            return Plan::default();
        };
        let Some(serde_json::Value::Array(list)) = top.get("reminders") else {
            return Plan::default();
        };
        let mut reminders: Vec<Reminder> = list
            .iter()
            .filter_map(|v| serde_json::from_value::<Reminder>(v.clone()).ok())
            .filter_map(|r| r.checked().ok())
            .collect();
        reminders.sort_by_key(|r| r.at);
        Plan { reminders }
    }

    /// The plan as its file holds it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{\"reminders\":[]}".into())
    }

    /// The reminder with this id.
    pub fn get(&self, id: &str) -> Option<&Reminder> {
        self.reminders.iter().find(|r| r.id == id)
    }

    /// This plan with one kind's reminders replaced and every other kind's kept (Plenty Core 0.34.7): the kind is
    /// every id starting with `prefix` (Talk: `checkin:` beside its scheduled texts' `text:`), and each of
    /// `reminders` must start with it. Without this, planning one kind with `remind::plan` wiped the others.
    pub fn with_kind(&self, prefix: &str, reminders: &[Reminder]) -> Result<Plan, String> {
        if prefix.is_empty() {
            return Err("a kind of reminder needs an id prefix".into());
        }
        if reminders.iter().any(|r| !r.id.starts_with(prefix)) {
            return Err("each of a kind's reminders starts with its prefix".into());
        }
        let others = self
            .reminders
            .iter()
            .filter(|r| !r.id.starts_with(prefix))
            .cloned();
        let all: Vec<Reminder> = others.chain(reminders.iter().cloned()).collect();
        Plan::of(&all)
    }
}

/// What the shell hands the app's `reminder` hook. The notification is already up when the app hears of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A reminder came due and its notification is showing. It has left the plan: plan the next ones.
    Shown {
        /// Its id.
        id: String,
    },
    /// After a restart: this one came due while the phone was off, and is showing now, late.
    Late {
        /// Its id.
        id: String,
        /// When it was due (ms since 1970).
        at: i64,
    },
    /// After a restart: this one came due more than [`LATE_MS`] ago. It wasn't shown and has left the plan.
    Missed {
        /// Its id.
        id: String,
        /// When it was due (ms since 1970).
        at: i64,
    },
    /// The shell set every reminder again from the plan.
    Reset {
        /// Why.
        why: Reset,
    },
    /// An intent from the older app reached the receiver (the app keeps its old receiver's name): an alarm it set
    /// for something no longer planned (`action` "due"), or a button on a notification it posted (To Do 0.20.4's
    /// `org.plentysoftware.todo.DONE`: "done"). The last word of the intent's action, lower case, and its `id` extra.
    Older {
        /// The id extra.
        id: String,
        /// The action's last word, lower case.
        action: String,
    },
}

impl Event {
    /// The event from what the shell's Java hands Rust. An unknown kind is nothing.
    pub fn from_java(kind: &str, id: &str, n: i64) -> Option<Event> {
        Some(match kind {
            "shown" => Event::Shown { id: id.into() },
            "late" => Event::Late {
                id: id.into(),
                at: n,
            },
            "missed" => Event::Missed {
                id: id.into(),
                at: n,
            },
            "reset" => Event::Reset {
                why: match id {
                    "boot" => Reset::Boot,
                    "time" => Reset::TimeSet,
                    "zone" => Reset::ZoneChanged,
                    "update" => Reset::Updated,
                    "exact" => Reset::ExactChanged,
                    // an alarm the older app set before the takeover (Wallet 0.20.4's PassAlarmReceiver) came in
                    "older" => Reset::Updated,
                    _ => return None,
                },
            },
            "older" => {
                let (id, action) = id.split_once('\u{1f}')?;
                if id.is_empty() {
                    return None;
                }
                Event::Older {
                    id: id.into(),
                    action: action.into(),
                }
            }
            _ => return None,
        })
    }
}

/// The app's `reminder` hook when it has no reminders.
pub fn none<T>(_event: &Event, _phone: &T) {}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::JNIEnv;

    use super::{Event, Plan, Reminder};
    use crate::phone::{class, Phone};

    extern "Rust" {
        /// The app's answer to a reminder event (defined by `app_hooks!`).
        fn plenty_reminder_event(event: &Event, phone: &Phone);
    }

    const REMINDER: &str = "org.plentysoftware.shell.PlentyReminder";

    fn call(phone: &Phone, what: &str, method: &str, arg: &str) -> Result<(), String> {
        phone.with(what, |env, c| {
            let cls = class(env, c, REMINDER)?;
            let j = env.new_string(arg)?;
            env.call_static_method(
                &cls,
                method,
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Sets every reminder in `reminders` and takes away any other the shell had set (To Do: after every change,
    /// the next 40).
    pub fn plan(phone: &Phone, reminders: &[Reminder]) -> Result<(), String> {
        let json = Plan::of(reminders)?.to_json();
        call(phone, "the reminders couldn't be set", "replace", &json)
    }

    /// Sets one reminder (replacing any with its id), keeping the rest.
    pub fn set(phone: &Phone, reminder: &Reminder) -> Result<(), String> {
        let json = reminder.checked()?.to_json();
        call(phone, "the reminder couldn't be set", "set", &json)
    }

    /// Sets one kind's reminders (ids starting with `prefix`, [`Plan::with_kind`]) in place of that kind's
    /// before, keeping every other kind's as the shell holds them (Plenty Core 0.34.7).
    pub fn plan_kind(phone: &Phone, prefix: &str, reminders: &[Reminder]) -> Result<(), String> {
        let json = planned(phone).with_kind(prefix, reminders)?.to_json();
        call(phone, "the reminders couldn't be set", "replace", &json)
    }

    /// Takes away the reminder with this id (a notification already showing stays; `notify::cancel` takes it).
    pub fn cancel(phone: &Phone, id: &str) -> Result<(), String> {
        call(phone, "the reminder couldn't be taken away", "cancel", id)
    }

    /// The plan as the shell holds it.
    pub fn planned(phone: &Phone) -> Plan {
        phone
            .with("the reminders couldn't be read", |env, c| {
                let cls = class(env, c, REMINDER)?;
                let o = env
                    .call_static_method(
                        &cls,
                        "planned",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                let s: String = env.get_string(&JString::from(o))?.into();
                Ok(s)
            })
            .map(|t| Plan::from_json(&t))
            .unwrap_or_default()
    }

    /// Whether Android lets this app remind on the minute ("Alarms and reminders"; always before Android 12).
    pub fn exact_allowed(phone: &Phone) -> bool {
        phone
            .with("exact alarms couldn't be checked", |env, c| {
                let cls = class(env, c, REMINDER)?;
                env.call_static_method(
                    &cls,
                    "canExact",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Called by the shell's Java (`PlentyReminder.event`): hands the event to the app.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyReminder.event"): only reads the strings and
    // number JNI hands it, and calls the app's hook, which its stub defines with exactly this signature.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyReminder_event<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
        kind: JString<'a>,
        id: JString<'a>,
        n: i64,
    ) {
        let read = |env: &mut JNIEnv<'a>, s: &JString<'a>| -> String {
            if s.is_null() {
                return String::new();
            }
            env.get_string(s).map(String::from).unwrap_or_default()
        };
        let (kind, id) = (read(&mut env, &kind), read(&mut env, &id));
        let Some(event) = Event::from_java(&kind, &id, n) else {
            return;
        };
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return;
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
        unsafe { plenty_reminder_event(&event, &phone) };
    }
}

#[cfg(target_os = "android")]
pub use android::{cancel, exact_allowed, plan, plan_kind, planned, set};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_reminder_keeps_its_channel() {
        let mut r = Reminder::new("text-1", 1_797_134_700_000, 0);
        r.channel = QUIET.into();
        assert_eq!(r.checked().unwrap().channel, QUIET);
        assert!(r.to_json().contains("plenty-quiet"));
    }

    fn todo(id: &str, at: i64) -> Reminder {
        Reminder {
            title: "Put the bins out".into(),
            text: "House".into(),
            channel: "due".into(),
            open: "list:House".into(),
            buttons: vec![Button::new(&format!("done:{id}"), "Mark done")],
            ..Reminder::new(id, at, 7)
        }
    }

    #[test]
    fn reminders_are_checked() {
        assert!(todo("a", 5).checked().is_ok());
        assert!(Reminder::new("", 5, 0).checked().is_err());
        assert!(Reminder::new("a\nb", 5, 0).checked().is_err());
        assert!(Reminder::new(&"x".repeat(201), 5, 0).checked().is_err());
        assert!(Reminder::new("a", 0, 0).checked().is_err());
        let mut four = todo("a", 5);
        four.buttons = vec![Button::new("b", "B"); 4];
        assert!(four.checked().is_err());
        let mut bad = todo("a", 5);
        bad.buttons = vec![Button::new("", "B")];
        assert!(bad.checked().is_err());
        let mut odd = todo("a", 5);
        odd.title = "Two\nlines".into();
        odd.channel = " ".into();
        odd.buttons[0].label = "é".repeat(2000);
        let c = odd.checked().unwrap();
        assert_eq!(c.title, "Two lines");
        assert_eq!(c.channel, "reminders");
        assert_eq!(c.buttons[0].label.chars().count(), WORDS_MAX);
    }

    #[test]
    fn plans_round_trip_as_the_java_reads_them() {
        let plan = Plan::of(&[todo("b", 20), todo("a", 10), todo("b", 30)]).unwrap();
        assert_eq!(plan.reminders.len(), 2, "one per id, the last wins");
        assert_eq!(plan.reminders[0].id, "a");
        assert_eq!(plan.get("b").unwrap().at, 30);
        let json = plan.to_json();
        for key in [
            "\"reminders\"",
            "\"id\"",
            "\"at\"",
            "\"note\"",
            "\"title\"",
            "\"text\"",
            "\"channel\"",
            "\"open\"",
            "\"buttons\"",
            "\"label\"",
        ] {
            assert!(json.contains(key), "{key} missing");
        }
        assert_eq!(Plan::from_json(&json), plan);
        let many: Vec<Reminder> = (0..201).map(|i| todo(&i.to_string(), 5)).collect();
        assert!(Plan::of(&many).is_err());
    }

    #[test]
    fn one_kind_is_planned_without_wiping_the_others() {
        let kind = |p: &Plan, list: &[Reminder]| p.with_kind("checkin:", list).unwrap();
        let texts = Plan::of(&[todo("text:1", 10), todo("text:2", 20)]).unwrap();
        let with = kind(&texts, &[todo("checkin:a", 15)]);
        assert_eq!(with.reminders.len(), 3);
        assert_eq!(with.reminders[1].id, "checkin:a", "soonest first");
        // the kind planned again: its old ones go, the texts stay
        let again = kind(&with, &[todo("checkin:b", 5)]);
        let ids: Vec<&str> = again.reminders.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["checkin:b", "text:1", "text:2"]);
        // none left of the kind
        assert_eq!(kind(&again, &[]), texts);
        assert!(texts.with_kind("checkin:", &[todo("text:3", 5)]).is_err());
        assert!(texts.with_kind("", &[]).is_err());
    }

    #[test]
    fn a_broken_plan_is_never_a_crash() {
        assert_eq!(Plan::from_json(""), Plan::default());
        assert_eq!(Plan::from_json("{\"reminders\":3}"), Plan::default());
        let p = Plan::from_json(
            "{\"reminders\":[{\"id\":\"ok\",\"at\":5},{\"id\":\"\",\"at\":5},7,{\"id\":\"x\",\"at\":1,\"buttons\":[{\"id\":\"\",\"label\":\"x\"}]}]}",
        );
        assert_eq!(p.reminders.len(), 1);
        assert_eq!(p.reminders[0].channel, "reminders");
    }

    #[test]
    fn events_from_the_java() {
        assert_eq!(
            Event::from_java("shown", "a", 0),
            Some(Event::Shown { id: "a".into() })
        );
        assert_eq!(
            Event::from_java("late", "a", 9),
            Some(Event::Late {
                id: "a".into(),
                at: 9
            })
        );
        assert_eq!(
            Event::from_java("missed", "a", 9),
            Some(Event::Missed {
                id: "a".into(),
                at: 9
            })
        );
        assert_eq!(
            Event::from_java("reset", "zone", 0),
            Some(Event::Reset {
                why: Reset::ZoneChanged
            })
        );
        assert_eq!(Event::from_java("reset", "locked_boot", 0), None);
        assert_eq!(
            Event::from_java("older", "todo-1\u{1f}done", 0),
            Some(Event::Older {
                id: "todo-1".into(),
                action: "done".into()
            })
        );
        assert_eq!(Event::from_java("older", "nothing", 0), None);
        assert_eq!(Event::from_java("older", "\u{1f}due", 0), None);
        assert_eq!(Event::from_java("what", "a", 0), None);
        none(&Event::Shown { id: "a".into() }, &());
    }

    #[test]
    fn buttons_that_open_a_place() {
        let mut r = Reminder::new("pass-1", 1_797_134_700_000, 7);
        r.buttons = vec![Button::opens(
            "show:pass-1",
            "Show pass",
            "card:pass-1\u{0}",
        )];
        let c = r.checked().unwrap();
        assert_eq!(c.buttons[0].open, "card:pass-1 ");
        let json = Plan::of(&[r]).unwrap().to_json();
        assert!(json.contains("\"open\":\"card:pass-1 \""));
        // a plan written before buttons could open a place reads the same
        let old = Plan::from_json(
            r#"{"reminders":[{"id":"t","at":5,"buttons":[{"id":"done:t","label":"Mark done"}]}]}"#,
        );
        assert_eq!(
            old.get("t").unwrap().buttons[0],
            Button::new("done:t", "Mark done")
        );
        assert_eq!(
            Event::from_java("reset", "older", 0),
            Some(Event::Reset {
                why: Reset::Updated
            })
        );
    }
}
