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
//! | `sms_sent`, `mms_sent` | answers to sending (Android's raw `code`; a picture message's `http` too) | [`Sent`] | nothing |
//! | `sms_delivered` | a delivery report | [`Delivery`] (also reads as [`Sent`]) | nothing |
//! | `mms_downloaded` | a picture message fetched | [`MmsDownloaded`] | nothing |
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
    /// `ringing`, `dialling`, `choose_sim` (waiting for its SIM: "ask every time" on a phone with two; answer with
    /// [`act`] `sim` and the SIM's id from [`sims`], Plenty Core 0.34.5), `active`, `holding` or `ended`.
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
    /// The caller's contact lookup address (`content://com.android.contacts/contacts/lookup/…`), put on the call
    /// notice as its person so Do Not Disturb lets a starred caller's call screen through (Plenty Core 0.34.5); ""
    /// puts the call's own `tel:` address there.
    pub person: String,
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
            "person": self.person,
        })
        .to_string()
    }
}

/// Rust's answer to `screen`. The shell never blocks or silences an emergency number, nor any call in the 24 hours
/// after a call to one (Plenty Core 0.35.0, TALK-08), whatever this says; it isn't even asked then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScreenAnswer {
    /// Reject it (always still in the call log, so a call back is never lost).
    pub block: bool,
    /// Let it through without ringing (Android 10 and later).
    pub silence: bool,
    /// Ignored since Plenty Core 0.35.0: a rejected call always goes in the call log (TALK-08). Kept only so an
    /// app that still sets it builds; it's never sent to the shell.
    pub skip_log: bool,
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
    /// It went (or was delivered): only Android's `Activity.RESULT_OK` (-1). A phone with no SIM gives 0
    /// (`RESULT_ERROR_NONE`) for a text that never went, so 0 is never taken as sent here; `code` says which.
    pub ok: bool,
    /// Android's raw result code (-1 OK; an `SmsManager.RESULT_ERROR_*` or, for a picture message,
    /// `MMS_ERROR_*` otherwise).
    pub code: i64,
    /// A picture message's HTTP status from the carrier (Plenty Core 0.35.0), 0 when Android gave none.
    pub http: i64,
}

impl Sent {
    /// Why a text didn't go, in plain words ([`why_not_sent`]); `None` when it went.
    pub fn why_not(&self, picture: bool) -> Option<String> {
        (!self.ok).then(|| why_not_sent(self.code, self.http, picture))
    }
}

/// A picture message fetched (`mms_downloaded`, Plenty Core 0.35.0 adds `code` and `http`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
#[serde(default)]
pub struct MmsDownloaded {
    /// The app's id for the download.
    pub id: String,
    /// It came, with its pdu.
    pub ok: bool,
    /// The message, base64 ("" when it didn't come).
    pub pdu: String,
    /// The SIM's subscription, or -1.
    pub sub: i64,
    /// Android's raw result code (-1 OK, else an `SmsManager.MMS_ERROR_*`).
    pub code: i64,
    /// The carrier's HTTP status, 0 when Android gave none.
    pub http: i64,
}

impl MmsDownloaded {
    /// Why it didn't come, in plain words; `None` when it came.
    pub fn why_not(&self) -> Option<String> {
        (!self.ok).then(|| why_not_sent(self.code, self.http, true))
    }
}

/// The words key for Android's result code of a text (`picture`: an MMS, whose codes are `SmsManager.MMS_ERROR_*`;
/// otherwise `SmsManager.RESULT_ERROR_*`), for [`why_not_sent`].
pub fn failure_key(code: i64, picture: bool) -> &'static str {
    if picture {
        match code {
            2 | 7 => "plenty_core_mms_error_settings",
            3 | 5 | 6 => "plenty_core_mms_error_connect",
            4 => "plenty_core_mms_error_carrier",
            8 | 11 => "plenty_core_mms_error_data",
            9 | 10 => "plenty_core_text_error_sim",
            12 => "plenty_core_mms_error_carrier_off",
            13 => "plenty_core_mms_error_too_big",
            _ => "plenty_core_text_error_unknown",
        }
    } else {
        match code {
            0 => "plenty_core_text_error_not_sent",
            2 => "plenty_core_text_error_radio_off",
            4 | 18 | 101 => "plenty_core_text_error_no_service",
            5 | 6 | 27 | 29 => "plenty_core_text_error_too_many",
            7 | 8 => "plenty_core_text_error_blocked",
            9 | 10 | 11 | 31 => "plenty_core_text_error_sim",
            12 => "plenty_core_text_error_short_code",
            _ => "plenty_core_text_error_unknown",
        }
    }
}

/// Why a text or picture message didn't go or come, in plain words (Talk shows it under the text): from Android's
/// raw result code, with the carrier's HTTP status for a picture message when it gave one.
pub fn why_not_sent(code: i64, http: i64, picture: bool) -> String {
    let words = plenty_ui::words::word(failure_key(code, picture)).to_string();
    if picture && http >= 400 {
        plenty_ui::words::fill("plenty_core_mms_error_http", &[&words, &http.to_string()])
    } else {
        words
    }
}

/// A delivery report (`sms_delivered`, Plenty Core 0.34.5): the [`Sent`] fields, and the report's own status read
/// from its pdu, which says whether the text really arrived (the result code is almost always OK).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Delivery {
    /// The app's id for the text.
    pub id: String,
    /// The last part of a long text.
    pub last: bool,
    /// Android's result code was OK.
    pub ok: bool,
    /// Android's result code.
    pub code: i64,
    /// The report's status (`SmsMessage.getStatus`), or -1 when it had no pdu.
    pub status: i64,
    /// The report's format: `3gpp` (GSM) or `3gpp2` (CDMA).
    pub format: String,
    /// The report's pdu, base64.
    pub pdu: String,
}

/// What a delivery report says happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    /// It arrived.
    Yes,
    /// Not yet: the network is still trying.
    Pending,
    /// It won't arrive.
    Failed,
}

impl Default for Delivery {
    fn default() -> Delivery {
        Delivery {
            id: String::new(),
            last: false,
            ok: false,
            code: 0,
            status: -1,
            format: String::new(),
            pdu: String::new(),
        }
    }
}

impl Delivery {
    /// What the report says, from its status as GSM or CDMA writes it; with no status, the result code.
    pub fn delivered(&self) -> Delivered {
        if self.status < 0 {
            return if self.ok {
                Delivered::Yes
            } else {
                Delivered::Failed
            };
        }
        if self.format == "3gpp2" {
            // CDMA: the error class in bits 24-25, the status in bits 16-21 (2: delivered)
            let class = (self.status >> 24) & 0x03;
            let code = (self.status >> 16) & 0x3f;
            return match class {
                0 if code == 2 => Delivered::Yes,
                0 | 2 => Delivered::Pending,
                _ => Delivered::Failed,
            };
        }
        // GSM's TP-Status: 0x00-0x1f done, 0x20-0x3f still trying, 0x40 and up failed
        match self.status {
            0..=0x1f => Delivered::Yes,
            0x20..=0x3f => Delivered::Pending,
            _ => Delivered::Failed,
        }
    }
}

/// A picture message's notice kept in Android's store before it's fetched (Plenty Core 0.34.5;
/// [`keep_mms_notice`]): an m-notification-ind row (`m_type` 130) in the inbox, so a failed download still leaves an
/// item to tap and fetch again. Its fields come from the WAP push the app read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MmsNotice {
    /// Who sent it.
    pub from: String,
    /// The carrier's address to fetch it from (`ct_l`).
    pub location: String,
    /// The transaction id (`tr_id`).
    pub transaction: String,
    /// Its size in bytes (`m_size`), or 0.
    pub size: i64,
    /// When it expires (s since 1970, `exp`), or 0.
    pub expiry: i64,
    /// When it came (ms since 1970).
    pub date_ms: i64,
    /// The SIM's subscription, or -1.
    pub sub: i64,
}

impl MmsNotice {
    /// As the Java reads it.
    pub fn to_json(&self) -> String {
        json!({
            "from": self.from,
            "location": self.location,
            "transaction": self.transaction,
            "size": self.size,
            "expiry": self.expiry,
            "date": self.date_ms,
            "sub": self.sub,
        })
        .to_string()
    }
}

/// A SIM.
///
/// ```
/// let s: plenty_shell::telecom::Sim = plenty_shell::telecom::parse(r#"{"id":"8961","label":"Work","sub":3}"#);
/// assert_eq!((s.label.as_str(), s.sub), ("Work", 3));
/// // an older answer, with no subscription: the phone's choice
/// let old: plenty_shell::telecom::Sim = plenty_shell::telecom::parse(r#"{"id":"8961"}"#);
/// assert_eq!(old.sub, -1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Sim {
    /// Its phone account id (what calls are placed with).
    pub id: String,
    /// Its name.
    pub label: String,
    /// Its number, when the carrier gives it.
    pub number: String,
    /// Its subscription id, what [`crate::texting::Outgoing::sub`] sends with (Plenty Core 0.35.1, C-T2: a
    /// conversation's "SIM for texts"), or -1 when Android doesn't say (the phone's choice).
    pub sub: i64,
}

impl Default for Sim {
    fn default() -> Self {
        Sim {
            id: String::new(),
            label: String::new(),
            number: String::new(),
            sub: -1,
        }
    }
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

    use super::{CallsNow, Event, MmsNotice, Role, Sim};
    use crate::jcall::{self, Arg};
    use crate::phone::Phone;

    const TELECOM: &str = "org.plentysoftware.shell.PlentyTelecom";
    const IN_CALL: &str = "org.plentysoftware.shell.PlentyInCall";
    const SMS: &str = "org.plentysoftware.shell.PlentySms";
    const EMERGENCY: &str = "org.plentysoftware.shell.PlentyEmergency";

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

    /// Whether the app's phone or texting role changed since this was last asked (Plenty Core 0.34.6; Talk's
    /// restore): Android tells an app nothing when someone changes the default apps in Settings, so the app asks on
    /// every resume and after a role request's answer, and writes what was waiting when this says yes. The first ask
    /// says whether either role is held.
    pub fn roles_changed(phone: &Phone) -> bool {
        use std::sync::atomic::{AtomicU8, Ordering};
        static LAST: AtomicU8 = AtomicU8::new(u8::MAX);
        let now = super::roles_bits(holds(phone, Role::Dialer), holds(phone, Role::Sms));
        super::roles_moved(LAST.swap(now, Ordering::Relaxed), now)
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

    /// Adds many calls to the call log at once (Plenty Core 0.34.6; `calls_json` makes the list), in batches of 500
    /// in place of one `add_call` each. Gives each call's row id in the same order as the list: the new row's, or the
    /// row already there for a call already in the log (the same number, type and second), so the same file brought
    /// in twice doubles nothing and a sync can link every call to its shared id. `None` in the list for an entry
    /// that wasn't a call; `None` overall when the app may not write the call log.
    pub fn add_calls(phone: &Phone, json: &str) -> Option<Vec<Option<String>>> {
        super::row_ids(&jcall::text(
            phone,
            TELECOM,
            "addCalls",
            true,
            &[Arg::S(json)],
        )?)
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

    /// Every emergency number known on this phone (Plenty Core 0.35.0, TALK-08): 000, 112 and 106 always, then
    /// what Android gives for the SIM and the country (`getEmergencyNumberList`, Android 10 and later, needing
    /// `READ_PHONE_STATE`), digits only.
    pub fn emergency_numbers(phone: &Phone) -> Vec<String> {
        let t = jcall::text(phone, EMERGENCY, "numbers", true, &[]).unwrap_or_default();
        let mut list: Vec<String> = serde_json::from_str(&t).unwrap_or_default();
        for n in super::ALWAYS_EMERGENCY {
            if !list.iter().any(|x| x == n) {
                list.push((*n).to_string());
            }
        }
        list
    }

    /// Whether `number` is an emergency number: one of the three always counted, or Android says so for this SIM
    /// and country (`TelephonyManager.isEmergencyNumber`, or `PhoneNumberUtils` before Android 10).
    pub fn is_emergency(phone: &Phone, number: &str) -> bool {
        super::always_emergency(number)
            || jcall::yes(phone, EMERGENCY, "isEmergency", true, &[Arg::S(number)])
    }

    /// When the last call to an emergency number was made from this phone (ms since 1970), kept by the shell as the
    /// call goes out; `None` when never.
    pub fn last_emergency_call(phone: &Phone) -> Option<i64> {
        match jcall::call(phone, "lastCall", EMERGENCY, "lastCall", true, &[], "J") {
            Ok(jcall::Ret::J(t)) if t > 0 => Some(t),
            _ => None,
        }
    }

    /// Whether blocking and silencing are paused now: a call to an emergency number in the last 24 hours. The
    /// shell's call screening already lets every call ring then, whatever the app answers.
    pub fn blocking_paused(phone: &Phone, now_ms: i64) -> bool {
        super::paused_after_emergency(last_emergency_call(phone), now_ms)
    }

    /// Every call now.
    pub fn calls(phone: &Phone) -> CallsNow {
        CallsNow::parse(&jcall::text(phone, IN_CALL, "calls", false, &[]).unwrap_or_default())
    }

    /// Keeps a picture message's notice in Android's store before it's fetched (an m-notification-ind row in the
    /// inbox, with its sender): the new row's address, or `None`. Delete it, or put the fetched message in its place,
    /// once the download comes; a failed download leaves it for the app to offer "Tap to download" again.
    pub fn keep_mms_notice(phone: &Phone, notice: &MmsNotice) -> Option<String> {
        let j = notice.to_json();
        jcall::text(phone, SMS, "keepNotice", true, &[Arg::S(&j)]).filter(|u| !u.is_empty())
    }

    /// Does something to a call (`id` "" for the main one): `answer`, `decline`, `reply` (with `key` the words),
    /// `end`, `hold`, `unhold`, `merge`, `swap`, `split`, `keydown` (with `key` the digit), `keyup`, `silence` (the
    /// ringing stops; the call stays), `sim` (with `key` the SIM's id from [`sims`], for a call in `choose_sim`;
    /// Plenty Core 0.34.5).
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

    /// What the phone's moves do while a call rings (Plenty Core 0.35.3, Talk's T15), both off until the app says:
    /// `face_down` silences the ring when the phone is turned face down (face up first, then face down for most of a
    /// second); `pocket` rings louder in a pocket or bag (the proximity sensor covered for a second while the phone
    /// isn't lying face down raises the ring's volume to the top, only when it rings out loud, and puts it back when
    /// the ringing stops). The sensors are listened to only while a call rings, and let go as soon as none does. Call
    /// it as the app starts and whenever either setting changes.
    pub fn ringing_moves(phone: &Phone, face_down: bool, pocket: bool) {
        jcall::run(
            phone,
            "org.plentysoftware.shell.PlentyRinging",
            "moves",
            false,
            &[Arg::B(face_down), Arg::B(pocket)],
        );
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

/// The two roles as bits, for [`roles_moved`]: 1 the phone app, 2 the texting app.
pub fn roles_bits(dialer: bool, sms: bool) -> u8 {
    u8::from(dialer) | (u8::from(sms) << 1)
}

/// Whether the roles moved from `before` (`u8::MAX`: never asked, so whether either is held now) to `now`.
pub fn roles_moved(before: u8, now: u8) -> bool {
    if before == u8::MAX {
        now != 0
    } else {
        before != now
    }
}

/// The row ids `add_calls` and `texting::add_texts` give back, from the Java side's list ("" for none).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn row_ids(json: &str) -> Option<Vec<Option<String>>> {
    let list: Vec<String> = serde_json::from_str(json).ok()?;
    let some = |id: String| (!id.is_empty()).then_some(id);
    Some(list.into_iter().map(some).collect())
}

/// A call for `add_calls` (Plenty Core 0.34.6).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewCall {
    /// The other person's number.
    pub number: String,
    /// Android's call type (1 incoming, 2 outgoing, 3 missed, 5 rejected, 6 blocked).
    pub kind: i64,
    /// When it started (ms since 1970).
    pub start: i64,
    /// How long it lasted (seconds).
    pub duration: i64,
}

/// The list `add_calls` takes.
pub fn calls_json(calls: &[NewCall]) -> String {
    serde_json::Value::Array(
        calls
            .iter()
            .map(|c| {
                serde_json::json!({
                    "number": c.number,
                    "type": c.kind,
                    "start": c.start,
                    "duration": c.duration,
                })
            })
            .collect(),
    )
    .to_string()
}

#[cfg(target_os = "android")]
pub use android::{
    act, add_call, add_calls, ask_role, block, blocked, blocking_paused, call_log,
    call_screen_shown, calls, carrier, delete_calls, emergency_numbers, fetch_voicemail, holds,
    is_blocked, is_emergency, keep_mms_notice, last_emergency_call, missed_seen, mute,
    open_default_apps, place_call, ringing_moves, role_available, roles_changed, route,
    sim_country, sims, voicemail_number,
};

/// The emergency numbers always counted, whatever Android says (Plenty Core 0.35.0, TALK-08; the Standard 5.0.1):
/// Australia's 000 and 106 (the text relay), and 112.
pub const ALWAYS_EMERGENCY: &[&str] = &["000", "112", "106"];

/// How long blocking and silencing pause after a call to an emergency number (24 hours).
pub const EMERGENCY_PAUSE_MS: i64 = 24 * 60 * 60 * 1000;

/// A number's digits (and a leading +), as the shell compares them.
pub fn number_digits(number: &str) -> String {
    let mut out = String::new();
    for ch in number.chars() {
        if ch.is_ascii_digit() || (ch == '+' && out.is_empty()) {
            out.push(ch);
        }
    }
    out
}

/// Whether `number` is one of [`ALWAYS_EMERGENCY`].
pub fn always_emergency(number: &str) -> bool {
    let d = number_digits(number);
    ALWAYS_EMERGENCY.contains(&d.as_str())
}

/// Whether `number` is in `list` (from [`emergency_numbers`]) or always counted: for tests and for checking a
/// rule (a block, prefix, country or silence rule refuses an emergency number and never matches one).
pub fn in_emergency_list(number: &str, list: &[String]) -> bool {
    let d = number_digits(number);
    !d.is_empty() && (always_emergency(&d) || list.iter().any(|n| number_digits(n) == d))
}

/// Whether blocking and silencing are paused at `now_ms`, after a call to an emergency number at `last`.
pub fn paused_after_emergency(last: Option<i64>, now_ms: i64) -> bool {
    last.is_some_and(|t| t > 0 && now_ms >= t && now_ms - t < EMERGENCY_PAUSE_MS)
}

/// Whether Android lets the app show its call screen over the lock screen as a full-screen notice (Android 14 and
/// later ask; before, always), and Android's page to turn it on, for a Settings row when it's off (Plenty Core
/// 0.34.5). When it can't, the shell opens the call screen itself for a ringing call.
#[cfg(target_os = "android")]
pub use crate::ring::{full_screen_allowed, open_full_screen_page};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn row_ids_in_order_with_none_for_a_bad_entry() {
        assert_eq!(
            row_ids(r#"["12","","7"]"#),
            Some(vec![Some("12".to_string()), None, Some("7".to_string())])
        );
        assert_eq!(row_ids("[]"), Some(Vec::new()));
        assert_eq!(row_ids("junk"), None);
    }

    #[test]
    fn a_role_given_or_taken_is_noticed_once() {
        let none = roles_bits(false, false);
        let both = roles_bits(true, true);
        assert!(!roles_moved(u8::MAX, none));
        assert!(roles_moved(u8::MAX, both));
        assert!(roles_moved(none, roles_bits(false, true)));
        assert!(!roles_moved(both, both));
        assert_eq!(roles_bits(true, false), 1);
    }

    #[test]
    fn calls_for_the_bulk_insert() {
        let one = NewCall {
            number: "0400 000 000".into(),
            kind: 2,
            start: 1_766_000_000_000,
            duration: 61,
        };
        let v: serde_json::Value = serde_json::from_str(&calls_json(&[one])).unwrap();
        assert_eq!(
            v,
            serde_json::json!([{"number": "0400 000 000", "type": 2, "start": 1_766_000_000_000_i64, "duration": 61}])
        );
        assert_eq!(calls_json(&[]), "[]");
    }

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
        assert_eq!(v["person"], "");
        assert_eq!(
            ScreenAnswer {
                block: true,
                silence: false,
                skip_log: true,
            }
            .to_json(),
            r#"{"block":true,"silence":false}"#
        );
    }

    #[test]
    fn delivery_reports_say_what_happened() {
        let gsm = |status| Delivery {
            status,
            ok: true,
            format: "3gpp".into(),
            ..Delivery::default()
        };
        assert_eq!(gsm(0).delivered(), Delivered::Yes);
        assert_eq!(gsm(32).delivered(), Delivered::Pending);
        assert_eq!(gsm(64).delivered(), Delivered::Failed);
        let cdma = |status| Delivery {
            status,
            format: "3gpp2".into(),
            ..Delivery::default()
        };
        assert_eq!(cdma(2 << 16).delivered(), Delivered::Yes);
        assert_eq!(cdma(4 << 16).delivered(), Delivered::Pending);
        assert_eq!(cdma(2 << 24).delivered(), Delivered::Pending);
        assert_eq!(cdma(3 << 24).delivered(), Delivered::Failed);
        let old: Delivery = parse(r#"{"id":"t1","last":true,"ok":false,"code":1}"#);
        assert_eq!(old.status, -1);
        assert_eq!(old.delivered(), Delivered::Failed);
        let none: Delivery = parse(r#"{"id":"t1","ok":true,"status":-1}"#);
        assert_eq!(none.delivered(), Delivered::Yes);
        let r: Delivery =
            parse(r#"{"id":"t2","ok":true,"status":64,"format":"3gpp","pdu":"AA=="}"#);
        assert_eq!(r.delivered(), Delivered::Failed);
    }

    #[test]
    fn a_picture_message_notice_for_the_java() {
        let n = MmsNotice {
            from: "0400".into(),
            location: "http://mms.example/1".into(),
            transaction: "T1".into(),
            size: 1024,
            sub: 1,
            ..MmsNotice::default()
        };
        let v: Value = serde_json::from_str(&n.to_json()).unwrap();
        assert_eq!(v["location"], "http://mms.example/1");
        assert_eq!(v["size"], 1024);
        assert_eq!(v["expiry"], 0);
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

    #[test]
    fn raw_codes_and_plain_reasons() {
        // a phone with no SIM answers 0 for a text that never went: never sent
        let none: Sent = parse(r#"{"id":"t1","last":true,"ok":false,"code":0}"#);
        assert!(!none.ok);
        assert_eq!(
            failure_key(none.code, false),
            "plenty_core_text_error_not_sent"
        );
        assert!(none.why_not(false).is_some_and(|w| !w.is_empty()));
        let went: Sent = parse(r#"{"id":"t1","last":true,"ok":true,"code":-1}"#);
        assert_eq!(went.why_not(false), None);
        assert_eq!(failure_key(2, false), "plenty_core_text_error_radio_off");
        // a picture message: MMS_ERROR_* and the carrier's HTTP status
        let m: Sent = parse(r#"{"id":"m1","last":true,"ok":false,"code":4,"http":503}"#);
        assert_eq!(m.http, 503);
        assert_eq!(failure_key(m.code, true), "plenty_core_mms_error_carrier");
        assert!(m.why_not(true).is_some_and(|w| w.contains("503")));
        assert_eq!(failure_key(8, true), "plenty_core_mms_error_data");
        assert_eq!(failure_key(99, true), "plenty_core_text_error_unknown");
        let d: MmsDownloaded =
            parse(r#"{"id":"d1","ok":false,"pdu":"","sub":1,"code":13,"http":0}"#);
        assert_eq!(failure_key(d.code, true), "plenty_core_mms_error_too_big");
        assert!(d.why_not().is_some_and(|w| !w.contains('%')));
        let old: MmsDownloaded = parse(r#"{"id":"d1","ok":true,"pdu":"AA==","sub":1}"#);
        assert_eq!((old.code, old.http, old.why_not()), (0, 0, None));
        // every key has its words
        for c in -1..40 {
            assert!(plenty_ui::words::has(failure_key(c, false)), "{c}");
            assert!(plenty_ui::words::has(failure_key(c, true)), "{c}");
        }
        assert!(plenty_ui::words::has("plenty_core_mms_error_http"));
    }

    #[test]
    fn emergency_numbers_are_never_blocked_and_pause_blocking() {
        for n in ["000", "112", "106", " 0 0 0", "(112)"] {
            assert!(always_emergency(n), "{n}");
        }
        assert!(!always_emergency("0400 000 000"));
        assert!(!always_emergency(""));
        let sim = vec!["911".to_string(), "+999".to_string()];
        assert!(in_emergency_list("911", &sim));
        assert!(in_emergency_list("+999", &sim));
        assert!(in_emergency_list("000", &[]));
        assert!(!in_emergency_list("0491570110", &sim));
        assert!(!in_emergency_list("", &sim));
        let now = 1_000_000_000_000;
        let hour = 60 * 60 * 1000;
        assert!(paused_after_emergency(Some(now - hour), now));
        assert!(!paused_after_emergency(Some(now - 24 * hour), now));
        assert!(!paused_after_emergency(None, now));
        assert!(!paused_after_emergency(Some(0), now));
        // a time in the future (the clock moved back) doesn't pause for ever
        assert!(!paused_after_emergency(Some(now + hour), now));
        // the shell is never told to leave a call out of the log
        let a = ScreenAnswer {
            block: true,
            silence: false,
            skip_log: true,
        };
        assert!(!a.to_json().contains("skip_log"));
    }
}
