//! Plenty Connect's privacy pages, the phone's side (Plenty Core 0.35.0, bundle 3: F1 to F10; Plenty Connect 0.36.0's
//! routes): the person's role from hello (F1), Who saw what (F3, `GET /api/v1/mine/seen`), Safety reset (F4,
//! `GET` and `POST /api/v1/mine/safety-reset`), every phone in their name (`GET /api/v1/mine/phones`), Emergency
//! access (F7, `GET` and `PUT /api/v1/mine/emergency`, `POST /api/v1/mine/emergency/<ask>/refuse`, and a named
//! person's `POST /api/v1/emergency/<person>/ask`), and the household's defaults from hello (feedback 14).
//!
//! Each answer is read by a plain function (`*_from`) so it's tested without a server; the calls are blocking, so
//! they run on a background thread, never the screen's. `plenty_ui::privacy_pages` draws the pages from them.
//!
//! ```
//! use plenty_sync::privacy::{role_from, Role};
//! let hello = serde_json::json!({ "you": { "role": "teen" } });
//! assert_eq!(role_from(&hello), Role::Teen);
//! assert_eq!(role_from(&serde_json::json!({})), Role::Adult);
//! ```

use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn opt_text(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// A person's role (F1): the presets, Adult unless an admin chose another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    /// Runs the server: adds people, keeps backups, can download anyone's data (and it's shown to them).
    Admin,
    /// Uses every app and shares what they choose (the default).
    #[default]
    Adult,
    /// Every app; sharing outside home needs the admin's OK.
    Teen,
    /// Only the apps an adult picks; can't delete the family's things.
    Child,
    /// Only what's shared with them, until an end date (Add a guest comes with bundle 6).
    Guest,
    /// Helps someone else: sees what that person shares with them.
    Carer,
}

impl Role {
    /// Every role, in the order the pick-one list shows them.
    pub const ALL: [Role; 6] = [
        Role::Admin,
        Role::Adult,
        Role::Teen,
        Role::Child,
        Role::Guest,
        Role::Carer,
    ];

    /// The server's name for it (hello's `you.role`, `PUT /api/v1/web/people/<id>/role`).
    pub fn id(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Adult => "adult",
            Role::Teen => "teen",
            Role::Child => "child",
            Role::Guest => "guest",
            Role::Carer => "carer",
        }
    }

    /// From the server's name; anything unknown is Adult (an older server sends none).
    pub fn of(id: &str) -> Role {
        Role::ALL
            .into_iter()
            .find(|r| r.id() == id.trim().to_ascii_lowercase())
            .unwrap_or_default()
    }

    /// Whether someone in this role asks the admin before some things (a teen or a child; F6's requests).
    pub fn needs_ok(self) -> bool {
        matches!(self, Role::Teen | Role::Child)
    }
}

/// The person's role, from hello's `you.role` (Adult when there's none).
pub fn role_from(hello: &Value) -> Role {
    Role::of(
        hello
            .get("you")
            .and_then(|y| y.get("role"))
            .and_then(Value::as_str)
            .unwrap_or(""),
    )
}

/// One download of the person's things by someone else (F3): never what was in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// When (ms).
    pub at: i64,
    /// The kind (`contacts`, or `all` for everything).
    pub kind: String,
    /// The kind in words ("Contacts", "Everything").
    pub name: String,
    /// Who, by person id.
    pub by: String,
    /// Who, by name, when known.
    pub by_name: Option<String>,
    /// An admin's download of everyone's things at once.
    pub everyone: bool,
    /// The file had a password.
    pub password: bool,
}

/// Who saw what's answer: the downloads newest first, how many days it goes back, and what it can't see.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SeenList {
    /// Newest first.
    pub seen: Vec<Seen>,
    /// How far back it goes (90).
    pub days: i64,
    /// What it can't see, in one line (PRIV-07): the server's own words.
    pub limit: String,
}

/// Reads `GET /api/v1/mine/seen`'s answer.
///
/// ```
/// let a = serde_json::json!({ "seen": [{ "at": 5, "kind": "all", "name": "Everything", "by": "per_a",
///     "byName": "Riley", "everyone": true, "password": false }], "days": 90,
///     "limit": "Shows downloads made in Plenty, not someone opening the server's files directly." });
/// let s = plenty_sync::privacy::seen_from(&a);
/// assert_eq!(s.seen.len(), 1);
/// assert_eq!(s.seen[0].by_name.as_deref(), Some("Riley"));
/// assert_eq!(s.days, 90);
/// ```
pub fn seen_from(a: &Value) -> SeenList {
    SeenList {
        seen: list(a, "seen")
            .iter()
            .map(|x| Seen {
                at: num(x, "at"),
                kind: text(x, "kind"),
                name: text(x, "name"),
                by: text(x, "by"),
                by_name: opt_text(x, "byName"),
                everyone: flag(x, "everyone"),
                password: flag(x, "password"),
            })
            .collect(),
        days: a.get("days").and_then(Value::as_i64).unwrap_or(90),
        limit: text(a, "limit"),
    }
}

/// Who saw what (F3), from the server.
pub fn seen(c: &Client) -> Result<SeenList, SyncError> {
    c.call("GET", "/api/v1/mine/seen", None)
        .map(|a| seen_from(&a))
}

/// What a safety reset would do, or did (F4), in numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reset {
    /// Shared things that go back to only you.
    pub things: i64,
    /// People who lose access.
    pub people: i64,
    /// Public and calendar links switched off.
    pub links: i64,
    /// Other phones signed out.
    pub phones: i64,
}

/// Reads `GET` (or `POST`) `/api/v1/mine/safety-reset`'s answer; the preview's `limit` is [`reset_limit`].
pub fn reset_from(a: &Value) -> Reset {
    Reset {
        things: num(a, "things"),
        people: num(a, "people"),
        links: num(a, "links"),
        phones: num(a, "phones"),
    }
}

/// What a safety reset can't do (PRIV-02), from the preview: the server's words.
pub fn reset_limit(a: &Value) -> String {
    text(a, "limit")
}

/// What a safety reset would do now, and what it can't (the confirm's numbers).
pub fn safety_preview(c: &Client) -> Result<(Reset, String), SyncError> {
    c.call("GET", "/api/v1/mine/safety-reset", None)
        .map(|a| (reset_from(&a), reset_limit(&a)))
}

/// Stops all sharing (`sharing`) and signs out the person's other phones (`phones`); nothing is deleted.
pub fn safety_reset(c: &Client, sharing: bool, phones: bool) -> Result<Reset, SyncError> {
    let body = json!({ "sharing": sharing, "phones": phones });
    c.call("POST", "/api/v1/mine/safety-reset", Some(&body))
        .map(|a| reset_from(&a))
}

/// A phone on the server in the person's name (PRIV-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneIn {
    /// Its device id.
    pub id: String,
    /// Its name ("Pixel 8").
    pub name: String,
    /// The app that joined.
    pub app: String,
    /// When it joined (ms).
    pub added: i64,
    /// This phone.
    pub this: bool,
}

/// Reads `GET /api/v1/mine/phones`'s answer, newest first as the server gives it.
pub fn phones_from(a: &Value) -> Vec<PhoneIn> {
    list(a, "phones")
        .iter()
        .map(|x| PhoneIn {
            id: text(x, "id"),
            name: text(x, "name"),
            app: text(x, "app"),
            added: num(x, "added"),
            this: flag(x, "this"),
        })
        .collect()
}

/// Every phone joined in the person's name.
pub fn phones(c: &Client) -> Result<Vec<PhoneIn>, SyncError> {
    c.call("GET", "/api/v1/mine/phones", None)
        .map(|a| phones_from(&a))
}

/// Someone the person named for emergency access (F7), with how many days they wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Their person id.
    pub person: String,
    /// Their name, when known.
    pub name: Option<String>,
    /// The wait, in days.
    pub days: i64,
}

/// An ask for emergency access: waiting, open (the wait is over) or refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The ask's id (`emg_…`).
    pub id: String,
    /// Who asked (person id) and their name.
    pub by: String,
    /// Their name, when known.
    pub by_name: Option<String>,
    /// When they asked (ms).
    pub at: i64,
    /// When the wait is over (ms).
    pub until: i64,
    /// `waiting`, `open` or `refused`.
    pub status: String,
}

/// Emergency access as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Emergency {
    /// Who the person named (nobody by default).
    pub named: Vec<Named>,
    /// Who asked.
    pub asks: Vec<Ask>,
    /// People who named this person, with where their own ask stands.
    pub for_me: Vec<(Named, Option<Ask>)>,
    /// The waits that may be picked, in days.
    pub waits: Vec<i64>,
    /// The wait people get unless they pick.
    pub default_wait: i64,
}

fn ask_from(x: &Value) -> Ask {
    Ask {
        id: text(x, "id"),
        by: text(x, "by"),
        by_name: opt_text(x, "byName"),
        at: num(x, "at"),
        until: num(x, "until"),
        status: text(x, "status"),
    }
}

fn named_from(x: &Value) -> Named {
    Named {
        person: text(x, "person"),
        name: opt_text(x, "name"),
        days: num(x, "days"),
    }
}

/// Reads `GET /api/v1/mine/emergency`'s answer.
///
/// ```
/// let a = serde_json::json!({ "contacts": [], "asks": [], "forMe": [], "waits": [1, 3, 7, 14, 30], "default": 7 });
/// let e = plenty_sync::privacy::emergency_from(&a);
/// assert!(e.named.is_empty(), "nobody by default");
/// assert_eq!(e.default_wait, 7);
/// ```
pub fn emergency_from(a: &Value) -> Emergency {
    let mut waits: Vec<i64> = list(a, "waits").iter().filter_map(Value::as_i64).collect();
    if waits.is_empty() {
        waits = vec![1, 3, 7, 14, 30];
    }
    Emergency {
        named: list(a, "contacts").iter().map(named_from).collect(),
        asks: list(a, "asks").iter().map(ask_from).collect(),
        for_me: list(a, "forMe")
            .iter()
            .map(|x| {
                let ask = x.get("ask").filter(|v| v.is_object()).map(ask_from);
                (named_from(x), ask)
            })
            .collect(),
        waits,
        default_wait: a.get("default").and_then(Value::as_i64).unwrap_or(7),
    }
}

/// Emergency access, from the server.
pub fn emergency(c: &Client) -> Result<Emergency, SyncError> {
    c.call("GET", "/api/v1/mine/emergency", None)
        .map(|a| emergency_from(&a))
}

/// The body that names `people` (person id, wait in days), up to five; an empty list names nobody.
pub fn emergency_body(people: &[(String, i64)]) -> Value {
    let contacts: Vec<Value> = people
        .iter()
        .map(|(p, d)| json!({ "person": p, "days": d }))
        .collect();
    json!({ "contacts": contacts })
}

/// Names who may ask for emergency access (the whole list each time).
pub fn set_emergency(c: &Client, people: &[(String, i64)]) -> Result<Vec<Named>, SyncError> {
    c.call(
        "PUT",
        "/api/v1/mine/emergency",
        Some(&emergency_body(people)),
    )
    .map(|a| list(&a, "contacts").iter().map(named_from).collect())
}

/// Says no to an ask (`emg_…`), any time during its wait.
pub fn refuse_emergency(c: &Client, ask: &str) -> Result<Ask, SyncError> {
    let path = format!("/api/v1/mine/emergency/{ask}/refuse");
    c.call("POST", &path, None)
        .map(|a| a.get("ask").map(ask_from).unwrap_or_else(|| ask_from(&a)))
}

/// Asks for emergency access to someone who named this person (`per_…`); they're told at once.
pub fn ask_emergency(c: &Client, person: &str) -> Result<Ask, SyncError> {
    let path = format!("/api/v1/emergency/{person}/ask");
    c.call("POST", &path, None)
        .map(|a| a.get("ask").map(ask_from).unwrap_or_else(|| ask_from(&a)))
}

/// The household's defaults (feedback 14), from hello's `household.defaults`: only the ones an admin set (the
/// server leaves out "device", Use device default), as (key, value): `timeFormat` 12 or 24, `dateFormat` dmy, mdy
/// or ymd, `units` metric or imperial, `currency` a code, `firstDay` monday, sunday or saturday, `theme` black,
/// dark or light.
///
/// ```
/// let hello = serde_json::json!({ "household": { "region": ["AU"], "defaults": { "timeFormat": "24", "theme": "device" } } });
/// assert_eq!(plenty_sync::privacy::household_defaults(&hello), vec![("timeFormat".to_string(), "24".to_string())]);
/// ```
pub fn household_defaults(hello: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = hello
        .get("household")
        .and_then(|h| h.get("defaults"))
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .filter(|(_, v)| !v.is_empty() && v != "device")
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn roles_read_as_the_server_names_them() {
        for r in Role::ALL {
            assert_eq!(Role::of(r.id()), r);
        }
        assert_eq!(Role::of("ADMIN"), Role::Admin);
        assert_eq!(Role::of("someone"), Role::Adult);
        assert!(Role::Teen.needs_ok() && Role::Child.needs_ok());
        assert!(!Role::Adult.needs_ok() && !Role::Admin.needs_ok());
    }

    #[test]
    fn a_safety_reset_preview_and_its_limit() {
        let a = json!({ "things": 6, "people": 4, "links": 2, "phones": 2,
            "limit": "This doesn't stop an admin. To be safe from an admin, leave this server." });
        let r = reset_from(&a);
        assert_eq!((r.things, r.people, r.links, r.phones), (6, 4, 2, 2));
        assert!(reset_limit(&a).starts_with("This doesn't stop an admin"));
        assert_eq!(reset_from(&json!({})), Reset::default());
    }

    #[test]
    fn phones_and_who_saw() {
        let a = json!({ "phones": [{ "id": "d1", "name": "Pixel 8", "app": "talk", "added": 9, "this": true },
            { "id": "d2", "name": "Tablet", "app": "notes", "added": 3 }] });
        let p = phones_from(&a);
        assert_eq!(p.len(), 2);
        assert!(p[0].this && !p[1].this);
        let s = seen_from(&json!({}));
        assert!(s.seen.is_empty());
        assert_eq!(s.days, 90);
    }

    #[test]
    fn emergency_access_both_ways() {
        let a = json!({
            "contacts": [{ "person": "per_jordan1", "name": "Jordan", "days": 3 }],
            "asks": [{ "id": "emg_abcdefgh", "by": "per_jordan1", "byName": "Jordan", "at": 1, "until": 2,
                "status": "waiting" }],
            "forMe": [{ "person": "per_riley01", "name": "Riley", "days": 7, "ask": null }],
            "waits": [1, 3, 7], "default": 7 });
        let e = emergency_from(&a);
        assert_eq!(e.named[0].days, 3);
        assert_eq!(e.asks[0].status, "waiting");
        assert!(e.for_me[0].1.is_none());
        assert_eq!(e.waits, vec![1, 3, 7]);
        let body = emergency_body(&[("per_jordan1".into(), 3)]);
        assert_eq!(body["contacts"][0]["days"], 3);
        assert_eq!(emergency_body(&[])["contacts"], json!([]));
    }

    #[test]
    fn household_defaults_leave_out_device() {
        let hello = json!({ "household": { "defaults": {
            "units": "imperial", "theme": "device", "currency": "", "firstDay": "sunday" } } });
        assert_eq!(
            household_defaults(&hello),
            vec![
                ("firstDay".to_string(), "sunday".to_string()),
                ("units".to_string(), "imperial".to_string())
            ]
        );
        assert!(household_defaults(&json!({})).is_empty());
    }
}
