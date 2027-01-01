//! The family door (the Kotlin `ConnectFamily`, `ConnectFamilyProvider` and `ConnectTrust`, 0.22): Plenty apps on one
//! phone join Plenty Connect once for the whole phone and share one sync interval, by asking each other through a door
//! at `content://<package>.plentyconnect`. These are the door's rules, the same as the Kotlin's word for word, so old
//! and new apps answer each other; the shell carries the questions and answers.
//!
//! ```
//! use plenty_sync::family::{trusts, PLENTY_KEY};
//! // the same key as this app: trusted, both ways
//! assert!(trusts("org.plentysoftware.notes", "org.plentysoftware.todo", true, &[]));
//! // never itself, and a debug build only with debug builds
//! assert!(!trusts("org.plentysoftware.notes", "org.plentysoftware.notes", true, &[]));
//! assert!(!trusts("org.plentysoftware.notes", "org.plentysoftware.todo.debug", true, &[]));
//! assert_eq!(PLENTY_KEY.len(), 64);
//! ```

use std::collections::BTreeMap;

use crate::link::JoinLink;

/// The door's address after the package: `content://org.plentysoftware.notes.plentyconnect`.
pub const AUTHORITY_SUFFIX: &str = ".plentyconnect";
/// Sync now.
pub const SYNC: &str = "sync";
/// Fetch everything again and send everything (nothing doubles, nothing is deleted).
pub const RESYNC: &str = "resync";
/// The round's kept state (Plenty Core 0.34.0): syncing, when it last worked and tried, what came down, what was
/// refused. Additive: an older app answers nothing to it, and the asker falls back to `status`.
pub const STATE: &str = "state";
/// What a Core 0.34.0 door answers an app that asks it for a code when the server has taken it off (removed or
/// replaced, or no longer knows it): the bare word, never the server's sentence, so the asker moves on to the next
/// app (plan 1.5; the Connect app answers the same).
pub const REMOVED: &str = "removed";
/// SHA-256 of the Plenty Apps release certificate (Plenty Connect 0.21.3's APK).
pub const PLENTY_KEY: &str = "1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b";
/// SHA-256 of Restock's release certificate (Restock 1.3.1's APK).
pub const RESTOCK_KEY: &str = "5e107467758d87fe3db0a26c2ec069f763a5c642a872ce3bb25b6d393a64bbe3";
/// Restock: its own brand and key, trusted by name and key.
pub const RESTOCK: &str = "org.plentysoftware.restock";
/// The Plenty Connect app.
pub const CONNECT: &str = "org.plentysoftware.connect";
/// Every Plenty app and the ones that sync, from Plenty Core's one list (`plenty-model/family.toml`, 0.34.0): the
/// apps that synced before the move to Rust, in their old order, then the newer apps (Bookmarks, News, Health, Find,
/// Code Scanner, Refuel and Little Joey, which the hand-typed list of 0.33.0 missed).
pub use plenty_model::family::{find, FamilyApp, SigningKey, FAMILY, SYNCING};

/// The sync intervals a door accepts, in minutes (the Kotlin `Connect.INTERVALS`).
pub const INTERVALS: &[i32] = &[15, 30, 60, 360, 720, 1440];

/// An app's id: its package without `.debug` (the Kotlin `PlentyApps.id`).
///
/// ```
/// assert_eq!(plenty_sync::family::app_id("org.plentysoftware.notes.debug"), "org.plentysoftware.notes");
/// ```
pub fn app_id(package: &str) -> &str {
    package.strip_suffix(".debug").unwrap_or(package)
}

/// The packages this app may ask (the Kotlin `others`, before checking they're installed and trusted): every syncing
/// app and Plenty Connect, as debug builds when this is one, but not itself.
pub fn candidates(me: &str) -> Vec<String> {
    let debug = if me.ends_with(".debug") { ".debug" } else { "" };
    SYNCING
        .iter()
        .chain(std::iter::once(&CONNECT))
        .map(|p| format!("{p}{debug}"))
        .filter(|p| p != me)
        .collect()
}

/// Whether `me` may talk to `pkg` through the door, both ways (the Kotlin `ConnectTrust.trusts`): `same_key` is
/// Android's word that they're signed alike; `certs` the SHA-256 of `pkg`'s certificates (lower-case hex).
pub fn trusts(me: &str, pkg: &str, same_key: bool, certs: &[String]) -> bool {
    if pkg == me || !pkg.starts_with("org.plentysoftware.") {
        return false;
    }
    // a debug build only talks to debug builds, a release build to release builds
    if pkg.ends_with(".debug") != me.ends_with(".debug") {
        return false;
    }
    if same_key {
        return true;
    }
    let pinned: &[&str] = if app_id(pkg) == RESTOCK {
        &[RESTOCK_KEY]
    } else {
        return false;
    };
    !certs.is_empty() && certs.iter().all(|c| pinned.contains(&c.as_str()))
}

/// One value in a question or answer (Android's `Bundle`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// `putBoolean`.
    Bool(bool),
    /// `putString`.
    Text(String),
    /// `putLong`.
    Long(i64),
    /// `putInt`.
    Int(i32),
    /// `putStringArrayList`.
    List(Vec<String>),
}

/// A question's extras or an answer.
pub type Bundle = BTreeMap<String, Value>;

fn text(b: &Bundle, k: &str) -> Option<String> {
    match b.get(k) {
        Some(Value::Text(s)) => Some(s.clone()),
        _ => None,
    }
}

fn flag(b: &Bundle, k: &str) -> bool {
    matches!(b.get(k), Some(Value::Bool(true)))
}

/// What an app says about itself (the `status` answer).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// Joined to a server.
    pub joined: bool,
    /// The server's id.
    pub server: Option<String>,
    /// The household's name.
    pub house: Option<String>,
    /// The person's name.
    pub person: Option<String>,
    /// This phone's name on the server.
    pub device: Option<String>,
    /// When it last synced (ms; 0 never, or an app too old to say).
    pub last_sync: i64,
    /// Its last problem, in words.
    pub problem: Option<String>,
    /// The door methods it offers ([`SYNC`], [`RESYNC`]).
    pub can: Vec<String>,
    /// This phone's group (so an app with another key shows as the same phone).
    pub group: Option<String>,
    /// A round is running now (Plenty Core 0.34.0; false from older apps).
    pub syncing: bool,
    /// When a round was last tried (ms; 0 never, or an older app).
    pub last_try: i64,
    /// What the last round brought down (0 from older apps).
    pub received: i64,
    /// The server took this app off (removed or replaced): it can't give codes until it joins again.
    pub removed: bool,
    /// When this app last heard from the server (ms; 0 from older apps): the donor order's first key (plan 1.5).
    pub checked: i64,
}

impl Status {
    /// As an answer.
    pub fn to_bundle(&self) -> Bundle {
        let mut b = Bundle::new();
        b.insert("joined".into(), Value::Bool(self.joined));
        let mut put = |k: &str, v: &Option<String>| {
            if let Some(v) = v {
                b.insert(k.into(), Value::Text(v.clone()));
            }
        };
        put("server", &self.server);
        put("house", &self.house);
        put("person", &self.person);
        put("device", &self.device);
        put("problem", &self.problem);
        put("group", &self.group);
        b.insert("lastSync".into(), Value::Long(self.last_sync));
        b.insert("can".into(), Value::List(self.can.clone()));
        // Plenty Core 0.34.0's keys: added, never renamed (0.33.0's readers skip them)
        b.insert("syncing".into(), Value::Bool(self.syncing));
        b.insert("lastTry".into(), Value::Long(self.last_try));
        b.insert("received".into(), Value::Long(self.received));
        b.insert("removed".into(), Value::Bool(self.removed));
        b.insert("checked".into(), Value::Long(self.checked));
        b
    }

    /// From another app's answer.
    pub fn from_bundle(b: &Bundle) -> Status {
        Status {
            joined: flag(b, "joined"),
            server: text(b, "server"),
            house: text(b, "house"),
            person: text(b, "person"),
            device: text(b, "device"),
            last_sync: match b.get("lastSync") {
                Some(Value::Long(n)) => *n,
                _ => 0,
            },
            problem: text(b, "problem"),
            can: match b.get("can") {
                Some(Value::List(l)) => l.clone(),
                _ => Vec::new(),
            },
            group: text(b, "group"),
            syncing: flag(b, "syncing"),
            last_try: long(b, "lastTry"),
            received: long(b, "received"),
            removed: flag(b, "removed"),
            checked: long(b, "checked"),
        }
    }
}

fn long(b: &Bundle, k: &str) -> i64 {
    match b.get(k) {
        Some(Value::Long(n)) => *n,
        Some(Value::Int(n)) => i64::from(*n),
        _ => 0,
    }
}

/// What the door's `sync` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Started {
    /// A round started now.
    Now,
    /// One was running already; it carries on.
    Already,
    /// It will run when Android lets it (an older app's job).
    Queued,
}

/// The round's kept state as the door's `state` answer.
pub fn state_bundle(s: &crate::state::SyncState) -> Bundle {
    let mut b = Bundle::new();
    let c = s.last.unwrap_or_default();
    let n = |x: usize| Value::Long(i64::try_from(x).unwrap_or(i64::MAX));
    b.insert("syncing".into(), Value::Bool(s.syncing));
    b.insert("lastOk".into(), Value::Long(s.last_ok));
    b.insert("lastTry".into(), Value::Long(s.last_try));
    b.insert("sent".into(), n(c.sent + c.deleted));
    b.insert("received".into(), n(c.brought_down()));
    b.insert("failed".into(), n(c.failed));
    b.insert("refused".into(), Value::List(s.refused.clone()));
    b.insert(
        "every".into(),
        Value::Long(crate::schedule::chosen(s.every)),
    );
    b.insert("removed".into(), Value::Bool(s.removed));
    if let Some(p) = &s.problem {
        b.insert("problem".into(), Value::Text(p.clone()));
    }
    if let Some(p) = &s.restore_problem {
        b.insert("restoreProblem".into(), Value::Text(p.clone()));
    }
    // the join-progress hook (Plenty Core 0.35.4): how far the first pull after joining has got; -1 for a total the
    // server doesn't count. An older asker doesn't read these, and an older app doesn't answer them.
    if let Some(g) = s.getting {
        b.insert("gettingSoFar".into(), n(g.so_far));
        b.insert(
            "gettingOf".into(),
            Value::Long(g.of.map_or(-1, |m| i64::try_from(m).unwrap_or(i64::MAX))),
        );
        b.insert("gettingDone".into(), Value::Bool(g.done));
    }
    b
}

/// Another app's `state` answer as the round's state (None from an older app, which doesn't know `state`).
pub fn state_from(b: Option<&Bundle>) -> Option<crate::state::SyncState> {
    let b = b?;
    if !b.contains_key("lastOk") {
        return None;
    }
    let count = |k: &str| usize::try_from(long(b, k)).unwrap_or(0);
    Some(crate::state::SyncState {
        syncing: flag(b, "syncing"),
        last_ok: long(b, "lastOk"),
        last_try: long(b, "lastTry"),
        last: Some(crate::state::Counts {
            sent: count("sent"),
            received: count("received"),
            failed: count("failed"),
            ..crate::state::Counts::default()
        }),
        problem: text(b, "problem"),
        refused: match b.get("refused") {
            Some(Value::List(l)) => l.clone(),
            _ => Vec::new(),
        },
        restore_problem: text(b, "restoreProblem"),
        every: long(b, "every"),
        removed: flag(b, "removed"),
        getting: b
            .contains_key("gettingSoFar")
            .then(|| crate::state::Getting {
                so_far: count("gettingSoFar"),
                of: usize::try_from(long(b, "gettingOf")).ok(),
                done: flag(b, "gettingDone"),
            }),
        ..crate::state::SyncState::default()
    })
}

/// What the app behind the door does (its Plenty Connect client and sync).
pub trait Door {
    /// Its status (`can` is filled in by [`answer`]).
    fn status(&self) -> Status;
    /// Whether it can sync from here, without being opened.
    fn can_sync_now(&self) -> bool;
    /// Starts a round now (Plenty Core 0.34.0: on a thread, not a job Android runs when it likes); with `resync`,
    /// everything again first. Answers only once the round's state says syncing.
    fn sync(&self, resync: bool) -> Started;
    /// The round's kept state, for the `state` question (None: an app that keeps none).
    fn state(&self) -> Option<crate::state::SyncState> {
        None
    }
    /// A one-time join link for `app` (an app id), or what went wrong.
    fn code(&self, app: &str) -> Result<Option<String>, String>;
    /// Joins with `link` as `device`, then sets the interval (if one) and schedules syncing.
    fn join(&self, link: &JoinLink, device: &str, interval: Option<i32>) -> Result<(), String>;
    /// Leaves and forgets the server.
    fn leave(&self);
    /// Sets the sync interval (minutes).
    fn interval(&self, minutes: i32);
    /// Pair once for the whole phone: this app's pairings, for another Plenty app to offer (see [`pairs_json`]).
    /// None for an app without phone-to-phone sync.
    fn pairings(&self) -> Vec<Pairing> {
        Vec::new()
    }
    /// Removes the pairing `id` (another Plenty app unpaired it everywhere): true when there was one.
    fn unpair(&self, _id: &str) -> bool {
        false
    }
    /// The family store this app holds for the apps of its family on the phone (Plenty Core 0.34.3: Talk for
    /// Phone, Messages and Contacts), answered through the door to its members only. None: it holds none.
    fn family_store(&self) -> Option<crate::family_store::Shared<'_>> {
        None
    }
    /// The person's My card, for [`MY_CARD`] (Plenty Core 0.35.2, CODE-S-01). None: this app keeps none.
    fn my_card(&self) -> Option<MyCard> {
        None
    }
}

/// The door's question for the person's My card (Plenty Core 0.35.2): one My card across the apps, kept by Contacts
/// (Talk, T24), which every other Plenty app reads instead of keeping its own (outside review CODE-S-01).
pub const MY_CARD: &str = "my-card";

/// The person's My card as the door gives it to the other Plenty apps on the phone: the same person, on their own
/// phone, so the name, the numbers and the emails they put on it. Only apps signed with the family's key can ask
/// ([`trusts`]); nothing else of Contacts goes through.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MyCard {
    /// The name on the card.
    pub name: String,
    /// The phone numbers on it, as written.
    pub phones: Vec<String>,
    /// The emails on it.
    pub emails: Vec<String>,
}

/// The most of each list the door gives.
const MY_CARD_MOST: usize = 10;

impl MyCard {
    /// The card as the door's answer.
    pub fn to_bundle(&self) -> Bundle {
        let mut b = Bundle::new();
        b.insert(
            "name".into(),
            Value::Text(self.name.chars().take(200).collect()),
        );
        let clip = |v: &[String]| -> Vec<String> {
            v.iter()
                .take(MY_CARD_MOST)
                .map(|s| s.chars().take(200).collect())
                .collect()
        };
        b.insert("phones".into(), Value::List(clip(&self.phones)));
        b.insert("emails".into(), Value::List(clip(&self.emails)));
        b
    }

    /// The card from the door's answer; `None` for no card (an empty name, or an app that keeps none).
    pub fn from_bundle(b: Option<&Bundle>) -> Option<MyCard> {
        let b = b?;
        let name = text(b, "name")?.trim().to_string();
        if name.is_empty() {
            return None;
        }
        let list = |k: &str| -> Vec<String> {
            match b.get(k) {
                Some(Value::List(v)) => v.iter().take(MY_CARD_MOST).cloned().collect(),
                _ => Vec::new(),
            }
        };
        Some(MyCard {
            name,
            phones: list("phones"),
            emails: list("emails"),
        })
    }
}

/// The first My card among the answers of the apps asked (Talk's first, as [`candidates`] lists them).
pub fn my_card_from(answers: Vec<(String, Option<Bundle>)>) -> Option<MyCard> {
    answers
        .into_iter()
        .find_map(|(_, b)| MyCard::from_bundle(b.as_ref()))
}

/// One of an app's pairings, as another Plenty app on the phone sees it (the Kotlin `PairFamily.pairsJson`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    /// Its id, made from the root key.
    pub id: String,
    /// The other phone's name.
    pub name: String,
    /// The pairing's root key (each app makes its own key from it).
    pub root: Vec<u8>,
    /// Which side this phone is (0 or 1).
    pub side: i32,
    /// When it was made (ms).
    pub created: i64,
}

/// An app's pairings as its door answers `pairs` (the Kotlin's JSON, field for field).
pub fn pairs_json(pairs: &[Pairing]) -> String {
    serde_json::Value::Array(
        pairs
            .iter()
            .map(|p| serde_json::json!({"id": p.id, "name": p.name, "root": plenty_crypto::encoding::b64u(&p.root), "side": p.side, "created": p.created}))
            .collect(),
    )
    .to_string()
}

/// A pairing another Plenty app here has that this one could use (the Kotlin `PairFamily.Offer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairOffer {
    /// The pairing.
    pub pairing: Pairing,
    /// The package it came from.
    pub from: String,
}

/// The offers in one app's `pairs` answer (the Kotlin `PairFamily.offers`): only a pairing whose id matches its root
/// key, that this app doesn't have (`mine`) and hasn't been offered already (`seen`); names to 60 characters, the
/// side 0 or 1.
pub fn offers_in(
    from: &str,
    answer: Option<&Bundle>,
    mine: &[String],
    seen: &mut Vec<String>,
) -> Vec<PairOffer> {
    let Some(list) = answer.and_then(|b| text(b, "pairs")) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(arr)) = serde_json::from_str::<serde_json::Value>(&list) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for o in arr {
        let Some(id) = o.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(root) = o
            .get("root")
            .and_then(|v| v.as_str())
            .and_then(|r| plenty_crypto::encoding::unb64u(r).ok())
            .filter(|r| r.len() == 32)
        else {
            continue;
        };
        if plenty_crypto::pairing::pair_id(&root) != id
            || mine.iter().any(|m| m == id)
            || seen.iter().any(|s| s == id)
        {
            continue;
        }
        seen.push(id.to_string());
        let name: String = o
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(60)
            .collect();
        let side = o
            .get("side")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .clamp(0, 1);
        let created = o.get("created").and_then(|v| v.as_i64()).unwrap_or(0);
        out.push(PairOffer {
            pairing: Pairing {
                id: id.to_string(),
                name,
                root,
                side: i32::try_from(side).unwrap_or(0),
                created,
            },
            from: from.to_string(),
        });
    }
    out
}

/// The pairing door's answer (the Kotlin `PlentyPairProvider.call`): `pairs`, `has` and `unpair`; None for anything
/// else.
pub fn pair_answer(door: &dyn Door, method: &str, arg: Option<&str>) -> Option<Bundle> {
    let mut b = Bundle::new();
    match method {
        "pairs" => {
            b.insert("pairs".into(), Value::Text(pairs_json(&door.pairings())));
        }
        "has" => {
            let has = arg.is_some_and(|id| door.pairings().iter().any(|p| p.id == id));
            b.insert("has".into(), Value::Bool(has));
        }
        "unpair" => {
            let gone = arg.is_some_and(|id| door.unpair(id));
            b.insert("ok".into(), Value::Bool(gone));
        }
        _ => return None,
    }
    Some(b)
}

fn ok() -> Bundle {
    let mut b = Bundle::new();
    b.insert("ok".into(), Value::Bool(true));
    b
}

fn problem(p: &str) -> Bundle {
    let mut b = Bundle::new();
    b.insert("problem".into(), Value::Text(p.into()));
    b
}

/// The door's answer to `method` from `caller` (a trusted package), or `None` for a method it doesn't know (the
/// Kotlin `ConnectFamilyProvider.call`).
pub fn answer(
    door: &dyn Door,
    method: &str,
    arg: Option<&str>,
    extras: &Bundle,
    caller: &str,
) -> Option<Bundle> {
    // the family store's questions (Plenty Core 0.34.3), from its members only
    if crate::family_store::is_store_method(method) {
        return crate::family_store::answer(door.family_store().as_ref(), method, extras, caller);
    }
    let joined = door.status().joined;
    Some(match method {
        "status" => {
            let mut s = door.status();
            s.can = if door.can_sync_now() {
                vec![SYNC.into(), RESYNC.into()]
            } else {
                Vec::new()
            };
            s.to_bundle()
        }
        SYNC | RESYNC => {
            if !joined {
                problem("This app isn't on Plenty Connect.")
            } else if !door.can_sync_now() {
                problem("This app can't sync from here. Open it and sync from its settings.")
            } else {
                let started = door.sync(method == RESYNC);
                let mut b = ok();
                b.insert("started".into(), Value::Bool(started != Started::Queued));
                b
            }
        }
        STATE => state_bundle(&door.state()?),
        MY_CARD => match door.my_card() {
            Some(card) => card.to_bundle(),
            None => problem("This app keeps no My card."),
        },
        "code" => {
            if !joined {
                problem("not joined")
            } else {
                match door.code(app_id(caller)) {
                    Ok(Some(link)) => {
                        let mut b = Bundle::new();
                        b.insert("link".into(), Value::Text(link));
                        b
                    }
                    Ok(None) => problem("The server didn't give a code."),
                    Err(e) => problem(if e.is_empty() { "failed" } else { &e }),
                }
            }
        }
        "join" => {
            if joined {
                let mut b = ok();
                b.insert("already".into(), Value::Bool(true));
                return Some(b);
            }
            let Some(link) = text(extras, "link").and_then(|l| JoinLink::parse(&l)) else {
                return Some(problem("bad link"));
            };
            let device: String = text(extras, "device")
                .map(|d| d.chars().take(60).collect())
                .unwrap_or_default();
            let interval = match extras.get("interval") {
                Some(Value::Int(n)) if INTERVALS.contains(n) => Some(*n),
                _ => None,
            };
            match door.join(&link, &device, interval) {
                Ok(()) => ok(),
                Err(e) => problem(if e.is_empty() { "failed" } else { &e }),
            }
        }
        "leave" => {
            if joined {
                door.leave();
            }
            ok()
        }
        "interval" => {
            if let Some(n) = arg.and_then(|a| a.trim().parse::<i32>().ok()) {
                door.interval(n);
            }
            ok()
        }
        _ => return None,
    })
}

/// What join-once (the older way, from Plenty Connect 0.2: the `JOIN_ONCE` intent) answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinOnce {
    /// It joined, or already was.
    pub ok: bool,
    /// What went wrong, in words (`bad-link` for a code it can't read).
    pub problem: Option<String>,
    /// It was already joined.
    pub already: bool,
}

impl JoinOnce {
    /// What another app's join-once screen answered, as the shell passes it back to the app that asked
    /// (`ok`, `already` and the problem on three lines; None when that app couldn't be started, so it's too old for
    /// join-once or isn't there). The Kotlin Plenty Connect reads the same result: `RESULT_OK`, then
    /// `plenty_connect_already` and `plenty_connect_problem`.
    ///
    /// ```
    /// use plenty_sync::family::JoinOnce;
    /// assert!(JoinOnce::from_answer(Some("1\n1\n")).already);
    /// assert_eq!(JoinOnce::from_answer(Some("0\n0\nThe server said no.")).problem.as_deref(), Some("The server said no."));
    /// assert!(!JoinOnce::from_answer(None).ok);
    /// ```
    pub fn from_answer(answer: Option<&str>) -> JoinOnce {
        let Some(a) = answer else {
            return JoinOnce {
                ok: false,
                problem: None,
                already: false,
            };
        };
        let mut lines = a.splitn(3, '\n');
        let ok = lines.next() == Some("1");
        let already = lines.next() == Some("1");
        let problem = lines
            .next()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        JoinOnce {
            ok,
            problem,
            already,
        }
    }
}

/// Join-once (the Kotlin `ConnectAutoJoinActivity`), in its order: a code it can't read, then already joined, then
/// joining as `device` (60 characters at most).
pub fn join_once(door: &dyn Door, link: Option<&str>, device: Option<&str>) -> JoinOnce {
    let Some(link) = link.and_then(JoinLink::parse) else {
        return JoinOnce {
            ok: false,
            problem: Some("bad-link".into()),
            already: false,
        };
    };
    if door.status().joined {
        return JoinOnce {
            ok: true,
            problem: None,
            already: true,
        };
    }
    let device: String = device
        .map(|d| d.chars().take(60).collect())
        .unwrap_or_default();
    match door.join(&link, &device, None) {
        Ok(()) => JoinOnce {
            ok: true,
            problem: None,
            already: false,
        },
        Err(e) => JoinOnce {
            ok: false,
            problem: Some(if e.is_empty() { "failed".into() } else { e }),
            already: false,
        },
    }
}

/// Whether to ask "Welcome back" now (the Kotlin `ConnectWelcomeBack.maybeAsk`): once a run, never after "No, leave
/// separate", on the main screen only, after the first-start welcome (which asks the same), and only when not joined.
/// Then the app finds a joined app with [`joined_here`] and, if there is one, asks.
pub fn ask_welcome_back(
    asked_this_run: bool,
    never: bool,
    main_screen: bool,
    welcome_done: bool,
    joined: bool,
) -> bool {
    !asked_this_run && !never && main_screen && welcome_done && !joined
}

/// The first app among `answers` (each app's `status` answer, in the order asked) that's joined.
pub fn joined_here(answers: Vec<(String, Option<Bundle>)>) -> Option<(String, Status)> {
    answers.into_iter().find_map(|(pkg, b)| {
        b.map(|b| Status::from_bundle(&b))
            .filter(|s| s.joined)
            .map(|s| (pkg, s))
    })
}

/// The join link in another app's answer to `code` (the Kotlin `codeFrom` and `joinThrough`), or what went wrong in
/// its words.
pub fn code_from(answer: Option<&Bundle>) -> Result<JoinLink, String> {
    let Some(b) = answer else {
        return Err(
            "Couldn't ask the other Plenty app. Update it, or scan the QR code instead.".into(),
        );
    };
    let Some(link) = text(b, "link") else {
        return Err(text(b, "problem")
            .unwrap_or_else(|| "Couldn't get a code. Scan the QR code instead.".into()));
    };
    JoinLink::parse(&link)
        .ok_or_else(|| "That code didn't work. Scan the QR code instead.".to_string())
}

/// The Kotlin's words for another app's answer to `sync`/`resync`/`join`: `None` when it worked.
pub fn said(answer: Option<&Bundle>, failed: &str) -> Option<String> {
    match answer {
        None => Some("This app needs updating first.".into()),
        Some(b) if flag(b, "ok") => None,
        Some(b) => Some(text(b, "problem").unwrap_or_else(|| failed.into())),
    }
}

/// The apps to ask for a join code, best first (plan 1.5, the donor order): the Plenty Connect app first, then every
/// other joined app by when it last heard from the server (`checked`), then by its last sync. Apps that aren't
/// joined, or that know the server took them off, are left out. `answers`: each app's `status` answer, as asked.
pub fn donors(answers: Vec<(String, Option<Bundle>)>) -> Vec<(String, Status)> {
    let mut out: Vec<(String, Status)> = answers
        .into_iter()
        .filter_map(|(pkg, b)| {
            let s = Status::from_bundle(&b?);
            (s.joined && !s.removed).then_some((pkg, s))
        })
        .collect();
    out.sort_by(|(a, x), (b, y)| {
        let connect = |p: &str| app_id(p) != CONNECT;
        connect(a)
            .cmp(&connect(b))
            .then(y.checked.cmp(&x.checked))
            .then(y.last_sync.cmp(&x.last_sync))
    });
    out
}

/// What one donor said when asked for a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DonorSays {
    /// A join link.
    Link(JoinLink),
    /// The server took it off (or replaced it, or doesn't know it): try the next app.
    Removed,
    /// Anything else that went wrong (its words, for the log only): try the next app.
    Failed(String),
    /// No answer (not there, too old for the door, or too slow).
    Silent,
}

/// What a donor's `code` answer says. A 0.33.0 app answers the server's sentence instead of the bare word; it's
/// read as removed too.
pub fn donor_says(answer: Option<&Bundle>) -> DonorSays {
    let Some(b) = answer else {
        return DonorSays::Silent;
    };
    if let Some(link) = text(b, "link") {
        return match JoinLink::parse(&link) {
            Some(l) => DonorSays::Link(l),
            None => DonorSays::Failed("a link that couldn't be read".into()),
        };
    }
    let p = text(b, "problem").unwrap_or_default();
    let lower = p.to_lowercase();
    if matches!(p.as_str(), REMOVED | "replaced" | "auth")
        || lower.contains("was removed")
        || lower.contains("removed from")
        || lower.contains("replaced")
        || lower.contains("doesn't recognise this phone")
    {
        DonorSays::Removed
    } else {
        DonorSays::Failed(p)
    }
}

/// No app on the phone could give a code: what each said, for the log (never shown; the page says plainly that no
/// Plenty app here could get a code).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NoDonor {
    /// Each app asked, and what it said.
    pub tried: Vec<(String, String)>,
}

impl NoDonor {
    /// One line for the log: packages and what each said, nothing personal.
    pub fn log_line(&self) -> String {
        if self.tried.is_empty() {
            return "no joined Plenty app here".into();
        }
        self.tried
            .iter()
            .map(|(p, w)| format!("{p}: {w}"))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Asks each donor in turn for a code (`ask`: the shell's door question, `None` when there's no answer within its
/// wait), moving on after any refusal or silence. Another app's "removed" is never this app's problem: only a link
/// comes back, with the package that gave it.
pub fn code_from_donors(
    donors: &[(String, Status)],
    ask: &mut dyn FnMut(&str) -> Option<Bundle>,
) -> Result<(String, JoinLink), NoDonor> {
    let mut no = NoDonor::default();
    for (pkg, _) in donors {
        match donor_says(ask(pkg).as_ref()) {
            DonorSays::Link(l) => return Ok((pkg.clone(), l)),
            DonorSays::Removed => no.tried.push((pkg.clone(), REMOVED.into())),
            DonorSays::Failed(w) => no.tried.push((pkg.clone(), w)),
            DonorSays::Silent => no.tried.push((pkg.clone(), "no answer".into())),
        }
    }
    Err(no)
}

/// The extras for asking another app to join (the Kotlin `joinThroughDoor` and `joinOthers`).
pub fn join_extras(link: &str, device: &str, interval: i32, group: Option<&str>) -> Bundle {
    let mut b = Bundle::new();
    b.insert("link".into(), Value::Text(link.into()));
    b.insert("device".into(), Value::Text(device.into()));
    b.insert("interval".into(), Value::Int(interval));
    if let Some(g) = group {
        b.insert("group".into(), Value::Text(g.into()));
    }
    b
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
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        joined: bool,
        can: bool,
        log: RefCell<Vec<String>>,
    }

    impl Door for Fake {
        fn status(&self) -> Status {
            Status {
                joined: self.joined,
                server: Some("srv".into()),
                house: Some("Home".into()),
                last_sync: 5,
                ..Status::default()
            }
        }
        fn can_sync_now(&self) -> bool {
            self.can
        }
        fn sync(&self, resync: bool) -> Started {
            self.log.borrow_mut().push(format!("sync {resync}"));
            Started::Now
        }
        fn code(&self, app: &str) -> Result<Option<String>, String> {
            self.log.borrow_mut().push(format!("code {app}"));
            Ok(Some("https://plenty.example/join#x".into()))
        }
        fn join(
            &self,
            _link: &JoinLink,
            device: &str,
            interval: Option<i32>,
        ) -> Result<(), String> {
            self.log
                .borrow_mut()
                .push(format!("join {device} {interval:?}"));
            Ok(())
        }
        fn leave(&self) {
            self.log.borrow_mut().push("leave".into());
        }
        fn interval(&self, minutes: i32) {
            self.log.borrow_mut().push(format!("interval {minutes}"));
        }
    }

    struct WithCard;

    impl Door for WithCard {
        fn status(&self) -> Status {
            Status::default()
        }
        fn can_sync_now(&self) -> bool {
            false
        }
        fn sync(&self, _resync: bool) -> Started {
            Started::Queued
        }
        fn code(&self, _app: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn join(
            &self,
            _link: &JoinLink,
            _device: &str,
            _interval: Option<i32>,
        ) -> Result<(), String> {
            Ok(())
        }
        fn leave(&self) {}
        fn interval(&self, _minutes: i32) {}
        fn my_card(&self) -> Option<MyCard> {
            Some(MyCard {
                name: "Alex Rivers".into(),
                phones: vec!["0491 570 006".into()],
                emails: vec!["alex@example.com".into()],
            })
        }
    }

    #[test]
    fn one_my_card_through_the_door() {
        let asker = "org.plentysoftware.wallet";
        let got = answer(&WithCard, MY_CARD, None, &Bundle::new(), asker);
        let card = MyCard::from_bundle(got.as_ref()).unwrap();
        assert_eq!(card.name, "Alex Rivers");
        assert_eq!(card.phones, vec!["0491 570 006".to_string()]);
        // an app that keeps none says so, and the asker moves on to the next
        let none = answer(&Fake::default(), MY_CARD, None, &Bundle::new(), asker);
        assert!(MyCard::from_bundle(none.as_ref()).is_none());
        let first = my_card_from(vec![
            ("org.plentysoftware.notes".into(), none),
            ("org.plentysoftware.talk".into(), got),
        ]);
        assert_eq!(first.map(|c| c.name), Some("Alex Rivers".to_string()));
        assert!(my_card_from(Vec::new()).is_none());
    }

    #[test]
    fn the_family_list_agrees_with_the_door() {
        // Plenty Connect answers the door but doesn't sync; Restock is trusted by its own key
        let connect = find(CONNECT).map(|a| (a.door, a.syncs));
        assert_eq!(connect, Some((true, false)));
        let restock = find(RESTOCK).map(|a| (a.key, a.syncs));
        assert_eq!(restock, Some((SigningKey::Restock, true)));
        // every app this one may ask is in the list and answers the door
        for p in candidates("org.plentysoftware.notes") {
            assert!(find(&p).is_some_and(|a| a.door), "{p}");
        }
        // the apps 0.33.0's hand-typed list missed are asked now
        let c = candidates("org.plentysoftware.notes");
        assert!(c.iter().any(|p| p == "org.plentysoftware.bookmarks"));
        assert!(c.iter().any(|p| p == "org.plentysoftware.refuel"));
    }

    #[test]
    fn trust_as_the_kotlin() {
        let me = "org.plentysoftware.notes";
        assert!(trusts(me, "org.plentysoftware.todo", true, &[]));
        assert!(!trusts(me, "org.plentysoftware.todo", false, &[]));
        assert!(!trusts(me, "com.example.todo", true, &[]));
        // Restock with its pinned key, and only that key
        assert!(trusts(me, RESTOCK, false, &[RESTOCK_KEY.into()]));
        assert!(!trusts(
            me,
            RESTOCK,
            false,
            &[RESTOCK_KEY.into(), PLENTY_KEY.into()]
        ));
        assert!(!trusts(me, RESTOCK, false, &[]));
        assert!(trusts(
            "org.plentysoftware.notes.debug",
            "org.plentysoftware.todo.debug",
            true,
            &[]
        ));
        let c = candidates("org.plentysoftware.notes.debug");
        assert!(
            c.contains(&"org.plentysoftware.connect.debug".to_string())
                && !c.iter().any(|p| p == "org.plentysoftware.notes.debug")
        );
        assert_eq!(c.len(), SYNCING.len());
    }

    #[test]
    fn join_once_in_the_kotlin_order() {
        let joined = Fake {
            joined: true,
            ..Fake::default()
        };
        // a code it can't read comes first, even when joined
        assert_eq!(
            join_once(&joined, Some("nonsense"), None)
                .problem
                .as_deref(),
            Some("bad-link")
        );
        assert_eq!(
            join_once(&joined, None, None).problem.as_deref(),
            Some("bad-link")
        );
    }

    #[test]
    fn welcome_back_as_the_kotlin() {
        assert!(ask_welcome_back(false, false, true, true, false));
        for (a, n, m, w, j) in [
            (true, false, true, true, false),
            (false, true, true, true, false),
            (false, false, false, true, false),
            (false, false, true, false, false),
            (false, false, true, true, true),
        ] {
            assert!(!ask_welcome_back(a, n, m, w, j));
        }
        let joined = Status {
            joined: true,
            house: Some("Home".into()),
            ..Status::default()
        }
        .to_bundle();
        let not = Status::default().to_bundle();
        let found = joined_here(vec![
            ("a".into(), None),
            ("b".into(), Some(not)),
            ("c".into(), Some(joined)),
        ])
        .unwrap();
        assert_eq!(
            (found.0.as_str(), found.1.house.as_deref()),
            ("c", Some("Home"))
        );
        assert!(code_from(None).unwrap_err().contains("Update it"));
        assert_eq!(
            code_from(Some(&problem("not joined"))).unwrap_err(),
            "not joined"
        );
        let mut b = Bundle::new();
        b.insert("link".into(), Value::Text("nonsense".into()));
        assert!(code_from(Some(&b)).unwrap_err().contains("didn't work"));
    }

    fn joined_status(checked: i64, last: i64) -> Bundle {
        Status {
            joined: true,
            house: Some("Home".into()),
            checked,
            last_sync: last,
            ..Status::default()
        }
        .to_bundle()
    }

    #[test]
    fn the_connect_app_is_asked_first_then_the_freshest() {
        let removed = Status {
            joined: true,
            removed: true,
            ..Status::default()
        }
        .to_bundle();
        let order = donors(vec![
            ("org.plentysoftware.notes".into(), Some(joined_status(5, 9))),
            ("org.plentysoftware.restock".into(), Some(removed)),
            ("org.plentysoftware.todo".into(), Some(joined_status(7, 1))),
            ("org.plentysoftware.weather".into(), None),
            (
                "org.plentysoftware.bookmarks".into(),
                Some(Status::default().to_bundle()),
            ),
            (CONNECT.into(), Some(joined_status(1, 1))),
            (
                "org.plentysoftware.clock".into(),
                Some(joined_status(5, 10)),
            ),
        ]);
        let pkgs: Vec<&str> = order.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            pkgs,
            [
                CONNECT,
                "org.plentysoftware.todo",
                "org.plentysoftware.clock",
                "org.plentysoftware.notes"
            ]
        );
    }

    #[test]
    fn the_first_donor_removed_the_second_works() {
        let order = donors(vec![
            (CONNECT.into(), Some(joined_status(9, 9))),
            ("org.plentysoftware.notes".into(), Some(joined_status(5, 5))),
            ("org.plentysoftware.todo".into(), Some(joined_status(4, 4))),
        ]);
        let mut asked = Vec::new();
        let got = code_from_donors(&order, &mut |p| {
            asked.push(p.to_string());
            match p {
                // the Connect app was taken off with the phone: the bare word
                CONNECT => Some(problem(REMOVED)),
                // an older app says the server's sentence
                "org.plentysoftware.notes" => Some(problem("This phone was removed from the server.")),
                _ => {
                    let mut b = Bundle::new();
                    b.insert(
                        "link".into(),
                        Value::Text("plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2Fnas.lan".into()),
                    );
                    Some(b)
                }
            }
        })
        .unwrap();
        assert_eq!(got.0, "org.plentysoftware.todo");
        assert_eq!(asked.len(), 3);
    }

    #[test]
    fn no_donor_shows_no_other_apps_words() {
        let order = donors(vec![
            (CONNECT.into(), Some(joined_status(9, 9))),
            ("org.plentysoftware.notes".into(), Some(joined_status(5, 5))),
        ]);
        let no = code_from_donors(&order, &mut |p| {
            (p == CONNECT).then(|| problem("This phone was removed from the server."))
        })
        .unwrap_err();
        assert_eq!(no.tried.len(), 2);
        assert_eq!(no.tried[0].1, REMOVED);
        assert_eq!(no.tried[1].1, "no answer");
        assert!(code_from_donors(&[], &mut |_| None)
            .unwrap_err()
            .tried
            .is_empty());
        assert_eq!(donor_says(Some(&problem("auth"))), DonorSays::Removed);
        assert_eq!(
            donor_says(Some(&problem("Can't reach the server at 10.0.0.2:8787."))),
            DonorSays::Failed("Can't reach the server at 10.0.0.2:8787.".into())
        );
    }

    #[test]
    fn state_goes_through_the_door_and_back() {
        let s = crate::state::SyncState {
            syncing: true,
            last_ok: 50,
            last_try: 60,
            last: Some(crate::state::Counts {
                received: 10,
                restored: 4,
                sent: 2,
                failed: 1,
                ..crate::state::Counts::default()
            }),
            problem: None,
            refused: vec!["This is too big to keep on your Plenty Connect server.".into()],
            every: 30,
            ..crate::state::SyncState::default()
        };
        let back = state_from(Some(&state_bundle(&s))).unwrap();
        assert!(back.syncing);
        assert_eq!((back.last_ok, back.last_try, back.every), (50, 60, 30));
        assert_eq!(back.last.unwrap().received, 14);
        assert_eq!(back.refused, s.refused);
        // an older app's answer to `state` is nothing; a `status` answer isn't a state
        assert!(state_from(None).is_none());
        assert!(state_from(Some(&Status::default().to_bundle())).is_none());
    }

    #[test]
    fn the_join_progress_goes_through_the_door() {
        // Plenty Core 0.35.4: how far the first pull has got, with a total the server counts or doesn't
        for of in [Some(1330), None] {
            let s = crate::state::SyncState {
                syncing: true,
                last_ok: 1,
                getting: Some(crate::state::Getting {
                    so_far: 1204,
                    of,
                    done: false,
                }),
                ..crate::state::SyncState::default()
            };
            let back = state_from(Some(&state_bundle(&s))).unwrap();
            assert_eq!(back.getting, s.getting);
        }
        // an app from before 0.35.4 says nothing of it
        let old = crate::state::SyncState {
            last_ok: 1,
            ..crate::state::SyncState::default()
        };
        assert_eq!(state_from(Some(&state_bundle(&old))).unwrap().getting, None);
    }

    fn fixture_value(v: &serde_json::Value) -> Value {
        let kind = v[0].as_str().unwrap();
        match kind {
            "bool" => Value::Bool(v[1].as_bool().unwrap()),
            "text" => Value::Text(v[1].as_str().unwrap().into()),
            "long" => Value::Long(v[1].as_i64().unwrap()),
            "int" => Value::Int(i32::try_from(v[1].as_i64().unwrap()).unwrap()),
            "list" => Value::List(
                v[1].as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_str().unwrap().to_string())
                    .collect(),
            ),
            other => panic!("{other}"),
        }
    }

    fn fixture_bundle(v: &serde_json::Value) -> Bundle {
        v.as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, x)| (k.clone(), fixture_value(x)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 0.33.0's `Status::from_bundle`, word for word: how a 0.22.0 app reads a 0.34.0 app's `status`.
    fn status_033(b: &Bundle) -> Status {
        Status {
            joined: flag(b, "joined"),
            server: text(b, "server"),
            house: text(b, "house"),
            person: text(b, "person"),
            device: text(b, "device"),
            last_sync: match b.get("lastSync") {
                Some(Value::Long(n)) => *n,
                _ => 0,
            },
            problem: text(b, "problem"),
            can: match b.get("can") {
                Some(Value::List(l)) => l.clone(),
                _ => Vec::new(),
            },
            group: text(b, "group"),
            ..Status::default()
        }
    }

    #[test]
    fn old_and_new_apps_understand_each_other() {
        let fx: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/door-0.33.0.json")).unwrap();
        for case in fx["cases"].as_array().unwrap() {
            let door = match case["door"].as_str().unwrap() {
                "joined-can" => Fake {
                    joined: true,
                    can: true,
                    ..Fake::default()
                },
                "joined-cant" => Fake {
                    joined: true,
                    ..Fake::default()
                },
                _ => Fake::default(),
            };
            let method = case["method"].as_str().unwrap();
            let extras = fixture_bundle(&case["extras"]);
            let got = answer(
                &door,
                method,
                case["arg"].as_str(),
                &extras,
                "org.plentysoftware.todo",
            );
            if case["answer"].is_null() {
                assert!(got.is_none(), "{method}");
                continue;
            }
            let got = got.unwrap_or_else(|| panic!("no answer to {method}"));
            for (k, want) in fixture_bundle(&case["answer"]) {
                assert_eq!(got.get(&k), Some(&want), "{method}: {k} in {got:?}");
            }
            // and a 0.33.0 app reads it as it read 0.33.0's
            if method == "status" {
                let old = status_033(&fixture_bundle(&case["answer"]));
                assert_eq!(status_033(&got), old);
            }
            if method == "code" {
                let old = code_from(Some(&fixture_bundle(&case["answer"])));
                assert_eq!(code_from(Some(&got)).is_ok(), old.is_ok());
            }
            if matches!(method, "sync" | "resync" | "join" | "leave" | "interval") {
                assert_eq!(
                    said(Some(&got), "x"),
                    said(Some(&fixture_bundle(&case["answer"])), "x")
                );
            }
        }
        // a 0.33.0 app's status, read by 0.34.0: the new fields are their defaults
        let old = fixture_bundle(&fx["cases"][0]["answer"]);
        let s = Status::from_bundle(&old);
        assert!(s.joined && !s.syncing && !s.removed && s.checked == 0 && s.last_try == 0);
    }

    #[test]
    fn pair_once_as_the_kotlin() {
        let root = vec![7u8; 32];
        let id = plenty_crypto::pairing::pair_id(&root);
        let good = Pairing {
            id: id.clone(),
            name: "x".repeat(80),
            root: root.clone(),
            side: 1,
            created: 5,
        };
        let forged = Pairing {
            id: "someone-elses".into(),
            ..good.clone()
        };
        let mut b = Bundle::new();
        b.insert(
            "pairs".into(),
            Value::Text(pairs_json(&[good.clone(), forged, good.clone()])),
        );
        let mut seen = Vec::new();
        let got = offers_in("org.plentysoftware.notes", Some(&b), &[], &mut seen);
        // the forged id and the repeat are dropped; the name is cut to 60
        assert_eq!(got.len(), 1);
        assert_eq!(
            (
                got[0].pairing.name.chars().count(),
                got[0].pairing.side,
                got[0].from.as_str()
            ),
            (60, 1, "org.plentysoftware.notes")
        );
        // one this app already has isn't offered
        assert!(offers_in("p", Some(&b), &[id], &mut Vec::new()).is_empty());
        // the door: an app without pairings
        let f = Fake::default();
        assert_eq!(
            pair_answer(&f, "pairs", None).unwrap().get("pairs"),
            Some(&Value::Text("[]".into()))
        );
        assert_eq!(
            pair_answer(&f, "has", Some("x")).unwrap().get("has"),
            Some(&Value::Bool(false))
        );
        assert_eq!(
            pair_answer(&f, "unpair", Some("x")).unwrap().get("ok"),
            Some(&Value::Bool(false))
        );
        assert!(pair_answer(&f, "other", None).is_none());
    }

    #[test]
    fn status_and_its_round_trip() {
        let f = Fake {
            joined: true,
            can: true,
            ..Fake::default()
        };
        let b = answer(
            &f,
            "status",
            None,
            &Bundle::new(),
            "org.plentysoftware.todo",
        )
        .unwrap();
        let s = Status::from_bundle(&b);
        assert!(s.joined && s.house.as_deref() == Some("Home") && s.last_sync == 5);
        assert_eq!(s.can, vec![SYNC.to_string(), RESYNC.to_string()]);
        assert!(answer(&f, "nonsense", None, &Bundle::new(), "x").is_none());
    }

    #[test]
    fn sync_code_join_leave_interval_as_the_kotlin() {
        let not = Fake::default();
        assert_eq!(
            said(answer(&not, SYNC, None, &Bundle::new(), "p").as_ref(), "x").as_deref(),
            Some("This app isn't on Plenty Connect.")
        );
        assert_eq!(
            said(
                answer(&not, "code", None, &Bundle::new(), "p").as_ref(),
                "x"
            )
            .as_deref(),
            Some("not joined")
        );
        let cant = Fake {
            joined: true,
            ..Fake::default()
        };
        assert_eq!(
            said(
                answer(&cant, RESYNC, None, &Bundle::new(), "p").as_ref(),
                "x"
            )
            .as_deref(),
            Some("This app can't sync from here. Open it and sync from its settings.")
        );
        let f = Fake {
            joined: true,
            can: true,
            ..Fake::default()
        };
        assert_eq!(
            said(answer(&f, RESYNC, None, &Bundle::new(), "p").as_ref(), "x"),
            None
        );
        let b = answer(
            &f,
            "code",
            None,
            &Bundle::new(),
            "org.plentysoftware.todo.debug",
        )
        .unwrap();
        assert!(matches!(b.get("link"), Some(Value::Text(_))));
        // joined already: ok, already
        let b = answer(&f, "join", None, &Bundle::new(), "p").unwrap();
        assert!(flag(&b, "ok") && flag(&b, "already"));
        // a bad link, then a good one with a too-long name and an interval outside the list
        assert_eq!(
            said(
                answer(
                    &not,
                    "join",
                    None,
                    &join_extras("nonsense", "d", 15, None),
                    "p"
                )
                .as_ref(),
                "Couldn't join."
            )
            .as_deref(),
            Some("bad link")
        );
        assert_eq!(
            said(answer(&f, "leave", None, &Bundle::new(), "p").as_ref(), "x"),
            None
        );
        assert_eq!(
            said(
                answer(&f, "interval", Some("30"), &Bundle::new(), "p").as_ref(),
                "x"
            ),
            None
        );
        assert_eq!(
            said(None, "x").as_deref(),
            Some("This app needs updating first.")
        );
        let log = f.log.borrow().clone();
        assert_eq!(
            log,
            vec![
                "sync true",
                "code org.plentysoftware.todo",
                "leave",
                "interval 30"
            ]
        );
    }
}
