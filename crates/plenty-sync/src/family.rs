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
/// SHA-256 of the Plenty Apps release certificate (Plenty Connect 0.21.3's APK).
pub const PLENTY_KEY: &str = "1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b";
/// SHA-256 of Restock's release certificate (Restock 1.3.1's APK).
pub const RESTOCK_KEY: &str = "5e107467758d87fe3db0a26c2ec069f763a5c642a872ce3bb25b6d393a64bbe3";
/// Restock: its own brand and key, trusted by name and key.
pub const RESTOCK: &str = "org.plentysoftware.restock";
/// The Plenty Connect app.
pub const CONNECT: &str = "org.plentysoftware.connect";
/// The Plenty apps that sync (the Kotlin `PlentyApps.SYNCING`, in its order).
pub const SYNCING: &[&str] = &[
    "org.plentysoftware.talk",
    "org.plentysoftware.phone",
    "org.plentysoftware.messages",
    "org.plentysoftware.contacts",
    "org.plentysoftware.calendar",
    "org.plentysoftware.notes",
    "org.plentysoftware.todo",
    RESTOCK,
    "org.plentysoftware.budget",
    "org.plentysoftware.maps",
    "org.plentysoftware.clock",
    "org.plentysoftware.recorder",
    "org.plentysoftware.wallet",
    "org.plentysoftware.music",
    "org.plentysoftware.recipes",
    "org.plentysoftware.files",
    "org.plentysoftware.warranty",
    "org.plentysoftware.gallery",
    "org.plentysoftware.plants",
    "org.plentysoftware.mail",
    "org.plentysoftware.weather",
    "org.plentysoftware.pricetracker",
];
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
        }
    }
}

/// What the app behind the door does (its Plenty Connect client and sync).
pub trait Door {
    /// Its status (`can` is filled in by [`answer`]).
    fn status(&self) -> Status;
    /// Whether it can sync from here, without being opened.
    fn can_sync_now(&self) -> bool;
    /// Syncs now; with `resync`, everything again first.
    fn sync(&self, resync: bool);
    /// A one-time join link for `app` (an app id), or what went wrong.
    fn code(&self, app: &str) -> Result<Option<String>, String>;
    /// Joins with `link` as `device`, then sets the interval (if one) and schedules syncing.
    fn join(&self, link: &JoinLink, device: &str, interval: Option<i32>) -> Result<(), String>;
    /// Leaves and forgets the server.
    fn leave(&self);
    /// Sets the sync interval (minutes).
    fn interval(&self, minutes: i32);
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
                door.sync(method == RESYNC);
                ok()
            }
        }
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
        fn sync(&self, resync: bool) {
            self.log.borrow_mut().push(format!("sync {resync}"));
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
