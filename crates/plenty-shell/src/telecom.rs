//! Calls, the default phone and texting roles, and every event from the Talk family's system classes (docs/SHELL.md
//! "Calls and texts"; Plenty Talk design handover §8.3, branch `talk-core`). The shell's Java hands each event to
//! the app's `plenty_telecom_event` hook as a kind and a JSON text, and passes Rust's answer back:
//!
//! | kind | from | JSON | answer |
//! |---|---|---|---|
//! | `calls` | the in-call service, on any change | [`CallsNow`] | [`CallAnswer`]: the notification's words and what to do |
//! | `call_button` | a button on the call notification | `{"action"}` | anything (handled) |
//! | `screen` | the call-screening service, before a call rings | `{"number", "hidden"}` | [`ScreenAnswer`] |
//! | `role` | the roles request | `{"role": "dialer" or "sms", "held"}` | nothing |
//! | `sms` | a text arriving | [`SmsIn`] | nothing (Rust keeps it in Android's store and shows it) |
//! | `wap` | a picture message's notice | `{"pdu": base64, "sub"}` | nothing |
//! | `sms_sent`, `sms_delivered`, `mms_sent` | answers to sending | [`Sent`] | nothing |
//! | `mms_downloaded` | a picture message fetched | `{"id", "ok", "pdu", "sub"}` | nothing |
//! | `respond` | a quick reply from a ringing call | `{"number", "text"}` | nothing |
//! | `home` | the family's private contacts (`<package>.family`) | `{"method", "arg"}` | the Kotlin's answer |
//!
//! Numbers and words are personal: never logged.

use serde::Deserialize;
use serde_json::{json, Value};

/// One event from the shell's Java.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// What kind (see the table above).
    pub kind: String,
    /// Its JSON.
    pub json: String,
}

/// The phone's default-app roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The default phone app.
    Dialer,
    /// The default texting app.
    Sms,
}

impl Role {
    /// The name the Java takes.
    pub fn word(self) -> &'static str {
        match self {
            Role::Dialer => "dialer",
            Role::Sms => "sms",
        }
    }

    /// Android's role name.
    pub fn android(self) -> &'static str {
        match self {
            Role::Dialer => "android.app.role.DIALER",
            Role::Sms => "android.app.role.SMS",
        }
    }
}

/// One call, as the in-call service sees it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct LiveCall {
    /// The shell's id for it, for [`act`].
    pub id: String,
    /// The number ("" when hidden).
    pub number: String,
    /// `ringing`, `dialling`, `active`, `holding` or `ended`.
    pub state: String,
    /// When it connected (ms), or 0.
    pub connected: i64,
    /// Coming in (Android 10 and later; false before).
    pub incoming: bool,
    /// A group call.
    pub conference: bool,
    /// The group call it's part of, or "".
    pub parent: String,
    /// Can be merged with another.
    #[serde(rename = "canMerge")]
    pub can_merge: bool,
    /// Can swap within a group call.
    #[serde(rename = "canSwap")]
    pub can_swap: bool,
    /// Can be held.
    #[serde(rename = "canHold")]
    pub can_hold: bool,
    /// The SIM's account id.
    pub sim: String,
    /// Its ringing was silenced (Silence on a waiting call; the screen stays up and says "Ringing silenced").
    pub silenced: bool,
}

/// A connected Bluetooth device the call's sound can go to (Android 9 and later).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct AudioDevice {
    /// Its address, for [`route`] as `bluetooth:<address>`.
    pub address: String,
    /// Its own name ("Kitchen speaker"; "" when Android won't say).
    pub name: String,
}

/// Every call now, and where the sound goes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct CallsNow {
    /// The calls.
    pub calls: Vec<LiveCall>,
    /// Muted.
    pub muted: bool,
    /// `earpiece`, `speaker`, `bluetooth` or `headset`.
    pub route: String,
    /// The routes there are.
    pub routes: Vec<String>,
    /// The connected Bluetooth devices (Android 9 and later).
    pub devices: Vec<AudioDevice>,
    /// The address of the Bluetooth device in use ("" for none).
    pub device: String,
}

impl CallsNow {
    /// From the event's JSON (bad JSON is no calls).
    pub fn parse(json: &str) -> CallsNow {
        serde_json::from_str(json).unwrap_or_default()
    }

    /// The Bluetooth devices as (address, name), for `plenty_ui::people::sound_choices`.
    pub fn device_names(&self) -> Vec<(String, String)> {
        self.devices
            .iter()
            .map(|d| (d.address.clone(), d.name.clone()))
            .collect()
    }
}

/// A button on the call notification: its words and its action (`answer`, `decline`, `end`, `mute`, `speaker`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    /// The words.
    pub label: String,
    /// The action handed back as `call_button`.
    pub action: String,
}

/// Rust's answer to `calls`: the notification (no title: none), and what to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CallAnswer {
    /// The channel (0.20.4's: `simple_dialer_call_high_priority` while ringing, `simple_dialer_call` otherwise).
    pub channel: String,
    /// The channel's name (made the first time).
    pub channel_name: String,
    /// The name or number.
    pub title: String,
    /// "Incoming call", the running time…
    pub text: String,
    /// Ringing: high priority, with the full-screen call screen.
    pub ringing: bool,
    /// Up to three buttons.
    pub buttons: Vec<Button>,
    /// Open the call screen now.
    pub open: bool,
    /// Turn the screen off at the ear.
    pub ear: bool,
}

impl CallAnswer {
    /// As the Java reads it.
    pub fn to_json(&self) -> String {
        json!({
            "channel": self.channel,
            "channelName": self.channel_name,
            "title": self.title,
            "text": self.text,
            "ringing": self.ringing,
            "buttons": self.buttons.iter().map(|b| json!({"label": b.label, "action": b.action})).collect::<Vec<_>>(),
            "open": self.open,
            "ear": self.ear,
        })
        .to_string()
    }
}

/// Rust's answer to `screen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScreenAnswer {
    /// Reject it (still in the call log).
    pub block: bool,
    /// Let it through without ringing (Android 10 and later).
    pub silence: bool,
}

impl ScreenAnswer {
    /// As the Java reads it.
    pub fn to_json(self) -> String {
        json!({"block": self.block, "silence": self.silence}).to_string()
    }
}

/// A call to screen.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct Screen {
    /// The number.
    pub number: String,
    /// No number shown.
    pub hidden: bool,
}

/// A text that arrived.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct SmsIn {
    /// From.
    pub address: String,
    /// The words (every part joined).
    pub body: String,
    /// When it arrived (ms).
    pub date: i64,
    /// When it was sent (ms).
    pub sent: i64,
    /// The SIM's subscription, or -1.
    pub sub: i64,
    /// The message centre.
    pub centre: String,
}

/// An answer to sending.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct Sent {
    /// The app's id for the text.
    pub id: String,
    /// The last part of a long text.
    pub last: bool,
    /// It went (or was delivered).
    pub ok: bool,
    /// Android's result code.
    pub code: i64,
}

/// A SIM.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct Sim {
    /// Its phone account id (what calls are placed with).
    pub id: String,
    /// Its name.
    pub label: String,
    /// Its number, when the carrier gives it.
    pub number: String,
}

/// Reads one of the event JSONs (bad JSON is the empty value).
pub fn parse<T: for<'de> Deserialize<'de> + Default>(json: &str) -> T {
    serde_json::from_str(json).unwrap_or_default()
}

/// The family's private contacts' request (`home`): the method and its text.
pub fn home(json: &str) -> (String, Option<String>) {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let method = v
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let arg = v.get("arg").and_then(Value::as_str).map(str::to_string);
    (method, arg)
}

/// The app's `telecom` hook when it has no calls or texts: nothing to answer.
pub fn none<T>(_event: &Event, _phone: &T) -> Option<String> {
    None
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::jstring;
    use jni::JNIEnv;

    use super::{CallsNow, Event, Role, Sim};
    use crate::jcall::{self, Arg};
    use crate::phone::Phone;

    const TELECOM: &str = "org.plentysoftware.shell.PlentyTelecom";
    const IN_CALL: &str = "org.plentysoftware.shell.PlentyInCall";

    extern "Rust" {
        // Defined by the app, through `plenty_shell::app_hooks!`.
        fn plenty_telecom_event(event: &Event, phone: &Phone) -> Option<String>;
    }

    /// Whether this app holds a role.
    pub fn holds(phone: &Phone, role: Role) -> bool {
        let m = match role {
            Role::Dialer => "isDialer",
            Role::Sms => "isSms",
        };
        jcall::yes(phone, TELECOM, m, true, &[])
    }

    /// Whether the phone has the role at all (a tablet without calls may not).
    pub fn role_available(phone: &Phone, role: Role) -> bool {
        jcall::yes(
            phone,
            TELECOM,
            "roleAvailable",
            true,
            &[Arg::S(role.android())],
        )
    }

    /// Asks Android for a role; the answer comes as event `role`.
    pub fn ask_role(phone: &Phone, role: Role) -> bool {
        jcall::run(phone, TELECOM, "askRole", true, &[Arg::S(role.word())])
    }

    /// Opens Android's Default apps page.
    pub fn open_default_apps(phone: &Phone) -> bool {
        jcall::run(phone, TELECOM, "openDefaultApps", true, &[])
    }

    /// Places a call on a SIM (its account id, or "" for the phone's choice). False when it couldn't. `number`
    /// "voicemail:" calls the phone's own voicemail, its number found by Android (the carrier may not tell apps).
    pub fn place_call(phone: &Phone, number: &str, sim: &str) -> bool {
        jcall::yes(
            phone,
            TELECOM,
            "placeCall",
            true,
            &[Arg::S(number), Arg::S(sim)],
        )
    }

    /// The SIMs.
    pub fn sims(phone: &Phone) -> Vec<Sim> {
        let t = jcall::text(phone, TELECOM, "sims", true, &[]).unwrap_or_default();
        serde_json::from_str(&t).unwrap_or_default()
    }

    /// The carrier's voicemail number ("" when not known).
    pub fn voicemail_number(phone: &Phone) -> String {
        jcall::text(phone, TELECOM, "voicemailNumber", true, &[]).unwrap_or_default()
    }

    /// Asks the carrier's voicemail app to fetch a voicemail's recording that isn't on the phone yet (`uri`: the
    /// voicemail's address); it comes into Android's store, and the app reads it again. False when it couldn't ask.
    pub fn fetch_voicemail(phone: &Phone, uri: &str) -> bool {
        jcall::yes(phone, TELECOM, "fetchVoicemail", true, &[Arg::S(uri)])
    }

    /// The carrier's name.
    pub fn carrier(phone: &Phone) -> String {
        jcall::text(phone, TELECOM, "carrier", true, &[]).unwrap_or_default()
    }

    /// The SIM's country (ISO, lower case), or "".
    pub fn sim_country(phone: &Phone) -> String {
        jcall::text(phone, TELECOM, "simCountry", true, &[]).unwrap_or_default()
    }

    /// Clears Android's missed-call badge.
    pub fn missed_seen(phone: &Phone) {
        jcall::run(phone, TELECOM, "missedSeen", true, &[]);
        jcall::run(phone, TELECOM, "markCallsSeen", true, &[]);
    }

    /// The call log's newest calls (JSON rows: id, number, name, type, start, duration, sim, new).
    pub fn call_log(phone: &Phone, max: i32) -> String {
        jcall::call(
            phone,
            "callLog",
            TELECOM,
            "callLog",
            true,
            &[Arg::I(max)],
            "Ljava/lang/String;",
        )
        .ok()
        .and_then(|r| match r {
            jcall::Ret::S(s) => s,
            _ => None,
        })
        .unwrap_or_else(|| "[]".into())
    }

    /// Adds a call to the call log (`{"number", "type", "start", "duration"}`): its id, or "".
    pub fn add_call(phone: &Phone, json: &str) -> String {
        jcall::text(phone, TELECOM, "addCall", true, &[Arg::S(json)]).unwrap_or_default()
    }

    /// Deletes calls by id: how many went.
    pub fn delete_calls(phone: &Phone, ids: &[String]) -> i32 {
        jcall::int(
            phone,
            TELECOM,
            "deleteCalls",
            true,
            &[Arg::S(&ids.join(","))],
        )
        .unwrap_or(0)
    }

    /// Android's blocked numbers, or `None` when this app may not read them (not a default app).
    pub fn blocked(phone: &Phone) -> Option<Vec<String>> {
        let t = jcall::text(phone, TELECOM, "blocked", true, &[])?;
        serde_json::from_str(&t).ok()
    }

    /// Blocks or unblocks a number.
    pub fn block(phone: &Phone, number: &str, on: bool) -> bool {
        jcall::yes(phone, TELECOM, "block", true, &[Arg::S(number), Arg::B(on)])
    }

    /// Whether Android has a number blocked.
    pub fn is_blocked(phone: &Phone, number: &str) -> bool {
        jcall::yes(phone, TELECOM, "isBlocked", true, &[Arg::S(number)])
    }

    /// Every call now.
    pub fn calls(phone: &Phone) -> CallsNow {
        CallsNow::parse(&jcall::text(phone, IN_CALL, "calls", false, &[]).unwrap_or_default())
    }

    /// Does something to a call (`id` "" for the main one): `answer`, `decline`, `reply` (with `key` the words),
    /// `end`, `hold`, `unhold`, `merge`, `swap`, `split`, `keydown` (with `key` the digit), `keyup`, `silence` (the
    /// ringing stops; the call stays).
    pub fn act(phone: &Phone, id: &str, what: &str, key: &str) -> bool {
        jcall::yes(
            phone,
            IN_CALL,
            "act",
            false,
            &[Arg::S(id), Arg::S(what), Arg::S(key)],
        )
    }

    /// Mutes or unmutes the microphone.
    pub fn mute(phone: &Phone, on: bool) {
        jcall::run(phone, IN_CALL, "mute", false, &[Arg::B(on)]);
    }

    /// Sends the sound to `earpiece`, `speaker`, `bluetooth`, `bluetooth:<address>` (one device, from
    /// [`CallsNow::devices`]) or `headset`.
    pub fn route(phone: &Phone, to: &str) {
        jcall::run(phone, IN_CALL, "route", false, &[Arg::S(to)]);
    }

    /// Tells the shell the app's own call screen is showing (`true`) or isn't any more (`false`): call it when the
    /// screen opens and closes. While it shows and the app is in front, the call notification stays (ongoing, with
    /// its full-screen call screen) but moves to a quiet twin of its channel, so it doesn't drop down as a heads-up
    /// over the screen's own Decline and Answer; leaving the screen, or the app going behind another, brings the
    /// heads-up back, as the phone's own dialer does (Plenty Core 0.34.0).
    pub fn call_screen_shown(phone: &Phone, shown: bool) {
        jcall::run(phone, IN_CALL, "screenShown", false, &[Arg::B(shown)]);
    }

    /// Called by the shell's Java (`PlentyTelecom.event`) for every Talk family event: hands it to the app and gives
    /// back its answer.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyTelecom.event"): only reads what JNI hands
    // it, and calls the app's hook, which its stub defines with exactly this signature.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyTelecom_event<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
        kind: JString<'a>,
        json: JString<'a>,
    ) -> jstring {
        let read = |env: &mut JNIEnv<'a>, s: &JString<'a>| -> String {
            if s.is_null() {
                return String::new();
            }
            env.get_string(s).map(String::from).unwrap_or_default()
        };
        let event = Event {
            kind: read(&mut env, &kind),
            json: read(&mut env, &json),
        };
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return std::ptr::null_mut();
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
        let answer = unsafe { plenty_telecom_event(&event, &phone) };
        match answer.and_then(|a| env.new_string(a).ok()) {
            Some(s) => s.into_raw(),
            None => std::ptr::null_mut(),
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{
    act, add_call, ask_role, block, blocked, call_log, call_screen_shown, calls, carrier,
    delete_calls, fetch_voicemail, holds, is_blocked, missed_seen, mute, open_default_apps,
    place_call, role_available, route, sim_country, sims, voicemail_number,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn calls_from_the_in_call_service() {
        let j = r#"{"calls":[{"id":"c1","number":"0400111222","state":"active","connected":5,"incoming":true,"conference":false,"parent":"","canMerge":false,"canSwap":false,"canHold":true,"sim":"1"}],"muted":true,"route":"speaker","routes":["earpiece","speaker"]}"#;
        let n = CallsNow::parse(j);
        assert_eq!(n.calls.len(), 1);
        assert_eq!(n.calls[0].state, "active");
        assert!(n.calls[0].can_hold);
        assert!(n.muted);
        assert_eq!(n.route, "speaker");
        assert_eq!(CallsNow::parse("junk"), CallsNow::default());
        // no audio yet: still the calls
        assert_eq!(CallsNow::parse(r#"{"calls":[]}"#).route, "");
    }

    #[test]
    fn bluetooth_devices_and_a_silenced_call() {
        let j = r#"{"calls":[{"id":"c2","state":"ringing","silenced":true}],"route":"bluetooth","routes":["earpiece","speaker","bluetooth"],"devices":[{"address":"AA:BB","name":"Kitchen speaker"}],"device":"AA:BB"}"#;
        let n = CallsNow::parse(j);
        assert!(n.calls[0].silenced);
        assert_eq!(n.device, "AA:BB");
        assert_eq!(
            n.device_names(),
            vec![("AA:BB".to_string(), "Kitchen speaker".to_string())]
        );
        // a phone before Android 9 sends no devices
        assert!(CallsNow::parse(r#"{"calls":[]}"#).devices.is_empty());
    }

    #[test]
    fn answers_for_the_java() {
        let a = CallAnswer {
            channel: "simple_dialer_call".into(),
            title: "Sam".into(),
            buttons: vec![Button {
                label: "End call".into(),
                action: "end".into(),
            }],
            ..CallAnswer::default()
        };
        let v: Value = serde_json::from_str(&a.to_json()).unwrap();
        assert_eq!(v["buttons"][0]["action"], "end");
        assert_eq!(v["channelName"], "");
        assert_eq!(
            ScreenAnswer {
                block: true,
                silence: false
            }
            .to_json(),
            r#"{"block":true,"silence":false}"#
        );
    }

    #[test]
    fn texts_and_answers_from_the_receivers() {
        let s: SmsIn =
            parse(r#"{"address":"0400","body":"hi","date":2,"sent":1,"sub":1,"centre":""}"#);
        assert_eq!(s.body, "hi");
        let r: Sent = parse(r#"{"id":"t1","last":true,"ok":false,"code":1}"#);
        assert!(!r.ok);
        let sc: Screen = parse(r#"{"number":"","hidden":true}"#);
        assert!(sc.hidden);
        assert_eq!(
            home(r#"{"method":"contact.get","arg":"4"}"#),
            ("contact.get".into(), Some("4".into()))
        );
        assert_eq!(home(r#"{"method":"read:/contacts","arg":null}"#).1, None);
        assert_eq!(Role::Sms.android(), "android.app.role.SMS");
    }
}
