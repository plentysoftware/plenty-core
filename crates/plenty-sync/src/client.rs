//! Talks to a Plenty Connect server (the Kotlin `ConnectClient`): joins with a QR code, then signs and encrypts every
//! request. Tries the home address first (2 second wait) and then the away address, and remembers which worked so the
//! next call starts there. Blocking: call it from a background thread, never the screen's.
//!
//! Its details are kept in the app's [`Ledger`] under `connect.*`, the same names the Kotlin app keeps in its
//! `plenty_connect` preferences, so a takeover reader can bring them across as they are.

use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use plenty_crypto::boxv1::{self, PhoneBox};
use plenty_crypto::signing::{self, DeviceKey};
use plenty_model::source::Ledger;
use rand_core::{OsRng, RngCore};
use serde_json::{json, Map, Value};

use crate::error::SyncError;
use crate::http::{Body, Http, NetError, Request, Response, AWAY_TIMEOUT, HOME_TIMEOUT};
use crate::link::{address_order, form_encode, JoinLink};
use crate::net::{safe_to_connect, Resolver};
use crate::Clock;

/// Which app this is.
#[derive(Debug, Clone)]
pub struct AppInfo {
    /// The app's short name (`notes`, `talk`...).
    pub app: String,
    /// Its version.
    pub version: String,
    /// The phone's group (the Android ID every app with the Plenty key shares), if known.
    pub group: Option<String>,
    /// This install's own id (a reinstall is a new one).
    pub install: String,
}

/// Before joining: who the code is for and the household's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// The household's name.
    pub house: String,
    /// The person the code was made for, if it was.
    pub person: Option<String>,
    /// The home address.
    pub home: Option<String>,
    /// The away address.
    pub away: Option<String>,
}

/// Where this app can take its things back from (0.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreSource {
    /// The old install's record id start (`dev_xxxxxxxx.`).
    pub prefix: String,
    /// Its phone's name.
    pub name: String,
    /// Whether it was on this phone.
    pub same_phone: bool,
    /// How many records it has.
    pub records: i64,
}

pub(crate) mod keys {
    pub const SERVER: &str = "connect.server";
    pub const DEVICE: &str = "connect.device";
    pub const HOUSE: &str = "connect.house";
    pub const PERSON: &str = "connect.person";
    pub const PERSON_NAME: &str = "connect.person_name";
    pub const HOME: &str = "connect.home";
    pub const AWAY: &str = "connect.away";
    pub const LAST: &str = "connect.last_worked";
    pub const BOX: &str = "connect.box_key";
    pub const BOX_TRIED: &str = "connect.box_tried";
    pub const DEVICE_NAME: &str = "connect.device_name";
    pub const APPS_HERE: &str = "connect.apps_here";
    pub const HEARD: &str = "connect.heard";
    pub const PEOPLE: &str = "connect.people";
    pub const RESTORE: &str = "connect.restore";
    pub const BOX_CHECKED: &str = "connect.box_checked";
    pub const REJOIN: &str = "connect.rejoin";
    pub const NO_BOX: &str = "connect.no_box";
    pub const SIGNS_V2: &str = "connect.signs_v2";
    /// The features the server's last hello listed (Plenty Core 0.34.0; not a Kotlin key, so not in ALL).
    pub const FEATURES: &str = "connect.features";
    /// The collections the server's last hello listed (Plenty Core 0.34.3; not a Kotlin key, so not in ALL).
    pub const COLLECTIONS: &str = "connect.collections";
    /// The home server's own certificate's SHA-256, pinned for the home address (Plenty Core 0.35.0, SEC-09; not a
    /// Kotlin key, so not in ALL).
    pub const HOME_CERT: &str = "connect.home_cert";
    pub const ALL: &[&str] = &[
        SERVER,
        DEVICE,
        HOUSE,
        PERSON,
        PERSON_NAME,
        HOME,
        AWAY,
        LAST,
        BOX,
        BOX_TRIED,
        DEVICE_NAME,
        APPS_HERE,
        HEARD,
        PEOPLE,
        RESTORE,
        BOX_CHECKED,
        REJOIN,
        NO_BOX,
        SIGNS_V2,
    ];
}
use keys as k;

/// Every name the client keeps its details under (`connect.server`, `connect.box_key`...).
pub const KEYS: &[&str] = k::ALL;

/// Brings a Kotlin app's join details across when a Rust app replaces it, so a joined phone stays joined. `old` is
/// the Kotlin app's `plenty_connect` preferences, each as `plenty_store::takeover::Pref::plain` gives it; each of the
/// client's names is put under `connect.` as the client reads it (text as it is, yes/no as "1"/"0", whole numbers as
/// digits), and anything else in the file is left. Does nothing when this app already has a server, so it never
/// writes over newer details. Returns how many came across.
pub fn take_over(
    ledger: &dyn Ledger,
    old: &std::collections::BTreeMap<String, Value>,
) -> Result<usize, SyncError> {
    if ledger.get(k::SERVER).map_err(SyncError::store)?.is_some() {
        return Ok(0);
    }
    let mut n = 0;
    for key in k::ALL {
        let Some(v) = key.strip_prefix("connect.").and_then(|name| old.get(name)) else {
            continue;
        };
        let text = match v {
            Value::String(t) => t.clone(),
            Value::Bool(b) => if *b { "1" } else { "0" }.to_string(),
            Value::Number(x) if x.is_i64() => x.to_string(),
            _ => continue,
        };
        ledger.put(key, &text).map_err(SyncError::store)?;
        n += 1;
    }
    Ok(n)
}

/// A day: how long before asking an old server for a key again.
const BOX_RETRY: i64 = 24 * 60 * 60 * 1000;

struct BoxInfo {
    key: String,
    checked: bool,
    signing: Option<Vec<i64>>,
}

enum Attempt {
    Net,
    Answer(SyncError),
}

/// What [Client::exchange] sends.
pub(crate) struct Outgoing<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub body: Body<'a>,
    pub plain_for_signing: &'a [u8],
    pub content_type: &'a str,
    pub signed: bool,
    /// The body's hash to sign instead of the body's (a streamed upload's `X-Content-SHA256`).
    pub body_hash: Option<&'a str>,
}

/// A Plenty Connect client for one app.
pub struct Client {
    info: AppInfo,
    http: Arc<dyn Http>,
    key: Arc<dyn DeviceKey>,
    ledger: Arc<dyn Ledger>,
    clock: Arc<dyn Clock>,
    resolve: Arc<Resolver>,
}

/// Pins a join link's home certificate before its first call (preview, the box key, the join), so even the first
/// answer comes only from the household's own server (SEC-09).
fn pin_link(link: &JoinLink) {
    if let (Some(home), Some(cert)) = (&link.home, &link.home_cert) {
        crate::pin::set(home, Some(cert));
    }
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn versions(v: Option<&Value>) -> Option<Vec<i64>> {
    v.and_then(Value::as_array).map(|a| {
        a.iter()
            .filter_map(|x| {
                x.as_i64()
                    .or_else(|| x.as_str().and_then(|t| t.parse().ok()))
            })
            .collect()
    })
}

fn signs_v2(v: &Option<Vec<i64>>) -> bool {
    v.as_ref().is_some_and(|l| l.contains(&2))
}

/// Whether `path` is one of the sync paths only the round may use.
pub(crate) fn is_sync_path(path: &str) -> bool {
    let bare = path.split('?').next().unwrap_or(path).trim_end_matches('/');
    bare == "/api/v1/sync" || bare == "/api/v1/changes"
}

/// An address as the person reads it: the host and port, without `http://` and the path ("192.168.1.20:8787").
pub fn shown_address(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

/// Whether an address is this phone itself (`127.0.0.1`, `localhost`, `::1`): a server there is never the household's
/// (a test address left on the phone; the 9a's Plenty Connect, 20 Dec).
pub fn is_this_phone(url: &str) -> bool {
    let shown = shown_address(url).to_ascii_lowercase();
    let host = if let Some(inner) = shown.strip_prefix('[') {
        inner.split(']').next().unwrap_or("").to_string()
    } else {
        match shown.rsplit_once(':') {
            Some((h, _)) => h.to_string(),
            None => shown.clone(),
        }
    };
    host == "localhost" || host.starts_with("127.") || host == "::1" || host == "0.0.0.0"
}

/// Whether leaving goes ahead on the phone after this error: the server couldn't be reached, no longer knows this
/// phone, or this phone must join again anyway.
pub(crate) fn leaves_anyway(e: &SyncError) -> bool {
    e.status == 0
        || matches!(
            e.code.as_str(),
            "removed" | "replaced" | "auth" | "rejoin" | "unreachable"
        )
}

/// One app's last sync as the server saw it (hello's `you.apps[]` with the `sync-report` feature, Plenty Connect
/// 0.35.0): the Connect app draws every app's line from these without waking each app's door (CONN-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppReport {
    /// The app's short name (`notes`).
    pub app: String,
    /// When it last synced (ms; 0 never).
    pub synced: i64,
    /// Records in its last fetch.
    pub got: i64,
    /// Records in its last send.
    pub sent: i64,
    /// Records the server refused in its last send.
    pub refused: i64,
}

/// The features a hello answer lists (`sync-report`, `backups-person`…).
pub fn features(hello: &Value) -> Vec<String> {
    hello
        .get("features")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The collections a hello answer lists (as names, or as `{"name": ...}`).
///
/// ```
/// let h = serde_json::json!({"collections": ["notes", {"name": "talk-extras"}]});
/// assert_eq!(plenty_sync::client::collections(&h), ["notes", "talk-extras"]);
/// ```
pub fn collections(hello: &Value) -> Vec<String> {
    hello
        .get("collections")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().or_else(|| x.get("name").and_then(Value::as_str)))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Every app's report in a hello answer; empty when the server doesn't have `sync-report` (then the Connect app asks
/// each app's door, as before).
///
/// ```
/// let h = serde_json::json!({"features": ["sync-report"], "you": {"apps": [{"app": "notes", "synced": 5, "got": 14, "sent": 1, "refused": 0}]}});
/// let r = plenty_sync::client::app_reports(&h);
/// assert_eq!((r[0].app.as_str(), r[0].got), ("notes", 14));
/// assert!(plenty_sync::client::app_reports(&serde_json::json!({"you": {"apps": [{"app": "notes"}]}})).is_empty());
/// ```
pub fn app_reports(hello: &Value) -> Vec<AppReport> {
    if !features(hello).iter().any(|f| f == "sync-report") {
        return Vec::new();
    }
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    hello
        .get("you")
        .and_then(|y| y.get("apps"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(AppReport {
                        app: s(x, "app")?,
                        synced: n(x, "synced"),
                        got: n(x, "got"),
                        sent: n(x, "sent"),
                        refused: n(x, "refused"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What leaving did ([`Client::leave_server`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Left {
    /// The server was told. When it couldn't be reached, this phone left anyway and the server still lists it until
    /// it's removed on the web page.
    pub told: bool,
    /// When the server deletes your data (ms), when it was told to and said.
    pub delete_at: Option<i64>,
}

impl Client {
    /// A client for `info`'s app, signing with `key`, keeping its details in `ledger`.
    pub fn new(
        info: AppInfo,
        http: Arc<dyn Http>,
        key: Arc<dyn DeviceKey>,
        ledger: Arc<dyn Ledger>,
        clock: Arc<dyn Clock>,
    ) -> Client {
        let c = Client {
            info,
            http,
            key,
            ledger,
            clock,
            resolve: Arc::new(crate::net::system_resolve),
        };
        // the home certificate pinned at join holds from the start (SEC-09)
        if let Some(home) = c.home() {
            crate::pin::set(&home, c.home_cert().as_deref());
        }
        c
    }

    /// The same with its own name lookup (for tests).
    pub fn with_resolver(mut self, resolve: Arc<Resolver>) -> Client {
        self.resolve = resolve;
        self
    }

    /// This app's short name (`notes`).
    pub fn app(&self) -> &str {
        &self.info.app
    }

    /// The clock this client uses.
    pub fn clock(&self) -> &dyn Clock {
        self.clock.as_ref()
    }

    pub(crate) fn ledger(&self) -> &dyn Ledger {
        self.ledger.as_ref()
    }

    fn get(&self, key: &str) -> Option<String> {
        self.ledger.get(key).ok().flatten()
    }

    fn flag(&self, key: &str) -> bool {
        self.get(key).as_deref() == Some("1")
    }

    fn num(&self, key: &str) -> i64 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    fn put(&self, key: &str, value: &str) -> Result<(), SyncError> {
        self.ledger.put(key, value).map_err(SyncError::store)
    }

    fn put_opt(&self, key: &str, value: Option<String>) -> Result<(), SyncError> {
        match value {
            Some(v) => self.put(key, &v),
            None => self.ledger.remove(key).map_err(SyncError::store),
        }
    }

    fn put_flag(&self, key: &str, on: bool) -> Result<(), SyncError> {
        self.put(key, if on { "1" } else { "0" })
    }

    /// Forgets everything about the server on this phone.
    pub(crate) fn clear(&self) -> Result<(), SyncError> {
        if let Some(home) = self.home() {
            crate::pin::set(&home, None);
        }
        self.ledger.remove(k::HOME_CERT).map_err(SyncError::store)?;
        for key in k::ALL {
            self.ledger.remove(key).map_err(SyncError::store)?;
        }
        self.ledger.remove(k::FEATURES).map_err(SyncError::store)?;
        self.ledger
            .remove(k::COLLECTIONS)
            .map_err(SyncError::store)?;
        Ok(())
    }

    /// Whether this app has joined a server.
    pub fn is_joined(&self) -> bool {
        self.get(k::DEVICE).is_some()
    }

    /// The household's name.
    pub fn server_name(&self) -> Option<String> {
        self.get(k::HOUSE)
    }

    /// Your name on the server.
    pub fn person_name(&self) -> Option<String> {
        self.get(k::PERSON_NAME)
    }

    /// Your person id.
    pub fn person_id(&self) -> Option<String> {
        self.get(k::PERSON)
    }

    /// This app's device id on the server.
    pub fn device_id(&self) -> Option<String> {
        self.get(k::DEVICE)
    }

    /// The server's id.
    pub fn server_id(&self) -> Option<String> {
        self.get(k::SERVER)
    }

    /// What the server calls this phone.
    pub fn device_name(&self) -> Option<String> {
        self.get(k::DEVICE_NAME)
    }

    /// The home server's own certificate's SHA-256 fingerprint, pinned for the home address (Plenty Core 0.35.0,
    /// SEC-09), if the join link or the server gave one.
    pub fn home_cert(&self) -> Option<String> {
        self.get(k::HOME_CERT)
    }

    /// Keeps the home address and its certificate's pin together: the old home's pin goes, the new one's is set
    /// (or none). `cert` is what the server or the link said.
    fn put_home(&self, home: Option<String>, cert: Option<String>) -> Result<(), SyncError> {
        if let Some(old) = self.home() {
            crate::pin::set(&old, None);
        }
        let cert = cert.and_then(|c| crate::pin::normalise(&c));
        if let Some(h) = &home {
            crate::pin::set(h, cert.as_deref());
        }
        self.put_opt(k::HOME, home)?;
        self.put_opt(k::HOME_CERT, cert)
    }

    /// The home address.
    pub fn home(&self) -> Option<String> {
        self.get(k::HOME)
    }

    /// The away address.
    pub fn away(&self) -> Option<String> {
        self.get(k::AWAY)
    }

    /// The address that worked last.
    pub fn last_worked(&self) -> Option<String> {
        self.get(k::LAST)
    }

    /// When this app last heard from the server (ms), or 0.
    pub fn last_heard(&self) -> i64 {
        self.num(k::HEARD)
    }

    /// The server's key for the encrypted link (SPKI, base64url), once known.
    pub fn box_key(&self) -> Option<String> {
        self.get(k::BOX)
    }

    /// Whether this phone's requests are encrypted.
    pub fn is_encrypted(&self) -> bool {
        self.box_key().is_some()
    }

    /// Whether this phone signs with version 2 (never turned off once on).
    pub fn signs_v2(&self) -> bool {
        self.flag(k::SIGNS_V2)
    }

    /// The start of the ids of this phone's own records (`dev_abcdefgh.`).
    ///
    /// A device id is `dev_` and 8 characters; the Kotlin takes its first 12 characters, so does this.
    pub fn prefix(&self) -> Option<String> {
        self.device_id()
            .map(|d| format!("{}.", d.chars().take(12).collect::<String>()))
    }

    /// The Plenty apps on this phone that are joined, as the server last said.
    pub fn apps_here(&self) -> Vec<String> {
        self.get(k::APPS_HERE)
            .map(|v| {
                v.split(',')
                    .filter(|a| !a.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Everyone on the server (id and name), as last heard in hello: who things can be shared with.
    pub fn people(&self) -> Vec<(String, String)> {
        let list: Value = self
            .get(k::PEOPLE)
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        list.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        Some((
                            s(p, "id")?,
                            s(p, "name").unwrap_or_else(|| "Someone".to_string()),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Where this app can take its things back from, as the server last said.
    pub fn restore_sources(&self) -> Vec<RestoreSource> {
        let list: Value = self
            .get(k::RESTORE)
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        list.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|o| {
                        Some(RestoreSource {
                            prefix: s(o, "prefix")?,
                            name: s(o, "name").unwrap_or_default(),
                            same_phone: o.get("samePhone").is_some_and(|v| {
                                v.as_bool() == Some(true) || v.as_str() == Some("true")
                            }),
                            records: o.get("records").and_then(Value::as_i64).unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn learned_unchecked(&self) -> bool {
        self.get(k::BOX).is_some()
            && self.get(k::BOX_CHECKED).is_none()
            && self.num(k::BOX_TRIED) > 0
    }

    /// Whether this phone must join again: it joined before encryption and the server's key couldn't be checked.
    pub fn needs_rejoin(&self) -> bool {
        self.is_joined() && (self.flag(k::REJOIN) || self.learned_unchecked())
    }

    /// Whether the server's key was checked (against the QR code, or over https).
    pub fn is_key_checked(&self) -> bool {
        self.box_key().is_some()
            && self
                .get(k::BOX_CHECKED)
                .map(|v| v == "1")
                .unwrap_or(self.num(k::BOX_TRIED) == 0)
    }

    fn rejoin_error(&self) -> SyncError {
        let name = self
            .server_name()
            .unwrap_or_else(|| "your Plenty Connect server".to_string());
        SyncError::new(
            "rejoin",
            format!("This phone joined {name} before its link was encrypted. To keep syncing, join again: on the server's web page, make a QR code for this phone, then scan it in Settings, Plenty Connect."),
        )
    }

    fn learn_signing(&self, versions: &Option<Vec<i64>>) -> Result<(), SyncError> {
        if signs_v2(versions) && !self.signs_v2() {
            self.put_flag(k::SIGNS_V2, true)?;
        }
        Ok(())
    }

    fn order(&self) -> Vec<String> {
        // on the phone, by the connection (Plenty Core 0.34.9, `addresses`): home first on Wi-Fi, away only on
        // mobile data; chosen again on every call, so a network change or a failed call is followed at once
        match crate::addresses::network_now() {
            crate::addresses::Network::Unknown => address_order(
                self.home().as_deref(),
                self.away().as_deref(),
                self.last_worked().as_deref(),
            ),
            network => {
                crate::addresses::order(self.home().as_deref(), self.away().as_deref(), network)
            }
        }
    }

    fn fetch_box_key(
        &self,
        addresses: &[String],
        server_id: Option<&str>,
        fingerprint: Option<&str>,
    ) -> Result<Option<BoxInfo>, SyncError> {
        let raw = match self.send_raw(
            "GET",
            "/api/v1/box",
            &[],
            addresses,
            false,
            "application/json",
            None,
        ) {
            Ok(r) => r,
            Err(e) if e.status == 404 && fingerprint.is_none() => return Ok(None),
            Err(e) => return Err(e),
        };
        let via_https = self
            .last_worked()
            .is_some_and(|l| l.to_ascii_lowercase().starts_with("https://"));
        let o: Value = serde_json::from_slice(&raw).map_err(|_| SyncError::unreadable())?;
        let Some(key) = s(&o, "key") else {
            return Ok(None);
        };
        if let Some(want) = server_id {
            if s(&o, "serverId").as_deref() != Some(want) {
                return Err(SyncError::new(
                    "box",
                    "That isn't your Plenty Connect server. Check the address on its web page.",
                ));
            }
        }
        if let Some(fp) = fingerprint {
            let spki = URL_SAFE_NO_PAD.decode(&key).unwrap_or_default();
            if boxv1::fingerprint(&spki) != fp {
                return Err(SyncError::new("box", "The server's key doesn't match the QR code, so this phone didn't send anything. Show a new QR code and try again."));
            }
        }
        Ok(Some(BoxInfo {
            key,
            checked: fingerprint.is_some() || via_https,
            signing: versions(o.get("signing")),
        }))
    }

    /// The server's key for the next request. See the Kotlin `boxFor`: an old join without a key learns one only over
    /// https; over http it must join again.
    fn box_for(&self, addresses: &[String]) -> Result<Option<Vec<u8>>, SyncError> {
        if self.needs_rejoin() {
            if !self.flag(k::REJOIN) {
                self.put_flag(k::REJOIN, true)?;
            }
            return Err(self.rejoin_error());
        }
        if let Some(key) = self.box_key() {
            return Ok(Some(
                URL_SAFE_NO_PAD
                    .decode(key)
                    .map_err(|_| self.rejoin_error())?,
            ));
        }
        let now = self.clock.now_ms();
        if self.flag(k::NO_BOX) && now - self.num(k::BOX_TRIED) < BOX_RETRY {
            return Ok(None);
        }
        self.put(k::BOX_TRIED, &now.to_string())?;
        let server = self.server_id();
        let Some(found) = self.fetch_box_key(addresses, server.as_deref(), None)? else {
            self.put_flag(k::NO_BOX, true)?;
            return Ok(None);
        };
        if !found.checked {
            self.put_flag(k::REJOIN, true)?;
            return Err(self.rejoin_error());
        }
        self.put(k::BOX, &found.key)?;
        self.put_flag(k::BOX_CHECKED, true)?;
        self.ledger.remove(k::NO_BOX).map_err(SyncError::store)?;
        self.learn_signing(&found.signing)?;
        Ok(Some(
            URL_SAFE_NO_PAD
                .decode(&found.key)
                .map_err(|_| self.rejoin_error())?,
        ))
    }

    fn authorize(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        box_header: Option<&str>,
        body_hash: Option<&str>,
    ) -> Result<String, SyncError> {
        let t = self.clock.now_ms().to_string();
        let mut nonce = [0u8; 18];
        OsRng.fill_bytes(&mut nonce);
        let n = URL_SAFE_NO_PAD.encode(nonce);
        let device = self.device_id().unwrap_or_default();
        let sign = |text: String| {
            self.key.sign(text.as_bytes()).map_err(|_| SyncError::new("key", "This phone's key couldn't sign the request. Join the server again if this keeps happening."))
        };
        if self.signs_v2() {
            let sig = sign(signing::signing_string_v2(
                method, path, &t, &n, body, body_hash, box_header,
            ))?;
            Ok(signing::authorization_v2(&device, &t, &n, &sig))
        } else {
            let sig = sign(signing::signing_string_v1(
                method, path, &t, &n, body, body_hash,
            ))?;
            Ok(format!(
                "PlentyConnect1 d={device}, t={t}, n={n}, s={}",
                URL_SAFE_NO_PAD.encode(sig)
            ))
        }
    }

    /// Can't reach the server, naming every address tried (the 9a, 20 Dec: "Can't reach the server" hid that the
    /// phone was trying 127.0.0.1:8787, itself).
    fn unreachable(&self, tried: &[String]) -> SyncError {
        let shown: Vec<String> = tried.iter().map(|a| shown_address(a.as_str())).collect();
        let at = shown.join(" or ");
        let mut words = if self.away().is_none() {
            format!("Can't reach the server at {at}. Plenty Connect only works at home until an away-from-home address is set on its web page.")
        } else {
            format!("Can't reach the server at {at}. Check you have signal, and that the server is running.")
        };
        if tried.iter().any(|a| is_this_phone(a)) {
            words.push_str(" That address is this phone itself, not your server: join again with a QR code from your server's web page.");
        }
        SyncError::new("unreachable", words)
    }

    /// One try at one address.
    fn once(
        &self,
        base: &str,
        out: &mut Outgoing<'_>,
        timeout_home: bool,
        server_key: Option<&[u8]>,
        sink: Option<&mut dyn std::io::Write>,
    ) -> Result<(Response, Vec<u8>), Attempt> {
        let url = format!("{}{}", base.trim_end_matches('/'), out.path);
        if server_key.is_none() && !safe_to_connect(&url, self.resolve.as_ref()) {
            return Err(Attempt::Answer(SyncError::new(
                "insecure",
                "This server's away-from-home address isn't encrypted (http). Use an https address, or update the server, so nothing is sent in the open.",
            )));
        }
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err(Attempt::Answer(SyncError::new(
                "address",
                "That isn't a web address.",
            )));
        }
        let phone_box = match server_key {
            Some(key) => {
                Some(PhoneBox::new(key).map_err(|_| Attempt::Answer(self.rejoin_error()))?)
            }
            None => None,
        };
        let mut headers: Vec<(&'static str, String)> = vec![
            ("Accept", "application/json".to_string()),
            (
                "X-Plenty-App",
                format!("{}/{}", self.info.app, self.info.version),
            ),
        ];
        if out.signed {
            let auth = self
                .authorize(
                    out.method,
                    out.path,
                    out.plain_for_signing,
                    phone_box.as_ref().map(|b| b.header.as_str()),
                    out.body_hash,
                )
                .map_err(Attempt::Answer)?;
            headers.push(("Authorization", auth));
        }
        if let Some(h) = out.body_hash {
            headers.push(("X-Content-SHA256", h.to_string()));
        }
        let sealed;
        let body = match (&phone_box, &mut out.body) {
            (Some(b), Body::Bytes(plain)) => {
                headers.push(("X-Plenty-Box", b.header.clone()));
                headers.push(("X-Plenty-Type", out.content_type.to_string()));
                sealed = if plain.is_empty() {
                    Vec::new()
                } else {
                    boxv1::seal(&b.keys.request, plain).map_err(|_| {
                        Attempt::Answer(SyncError::new(
                            "box",
                            "This phone couldn't lock the request, so it wasn't sent. Try again.",
                        ))
                    })?
                };
                if !sealed.is_empty() {
                    headers.push(("Content-Type", "application/octet-stream".to_string()));
                }
                Body::Bytes(&sealed)
            }
            (_, Body::Bytes(plain)) => {
                if !plain.is_empty() {
                    headers.push(("Content-Type", out.content_type.to_string()));
                }
                Body::Bytes(plain)
            }
            (_, Body::Stream(reader, len)) => {
                headers.push(("Content-Type", out.content_type.to_string()));
                Body::Stream(&mut **reader, *len)
            }
        };
        let resp = self
            .http
            .send(
                Request {
                    method: out.method,
                    url: url.clone(),
                    headers,
                    body,
                    connect_timeout: if timeout_home {
                        HOME_TIMEOUT
                    } else {
                        AWAY_TIMEOUT
                    },
                },
                sink,
            )
            .map_err(|e| match e {
                NetError::TooBig => Attempt::Answer(SyncError::new(
                    "too-big",
                    "The server's answer was too big, so it was ignored.",
                )),
                NetError::Broken | NetError::Sink => Attempt::Answer(SyncError::new(
                    "unreachable",
                    "The download stopped part of the way. Try again.",
                )),
                NetError::Unreachable => Attempt::Net,
            })?;
        let ok = (200..300).contains(&resp.status);
        let bytes = match &phone_box {
            None => resp.body.clone(),
            Some(b) if resp.box_header.as_deref() == Some("v1") => {
                if resp.body.is_empty() {
                    Vec::new()
                } else {
                    boxv1::open(&b.keys.answer, &resp.body).map_err(|_| {
                        Attempt::Answer(SyncError::new("box", "The server's answer couldn't be opened, so it was ignored. Join the server again if this keeps happening.").with_status(resp.status))
                    })?
                }
            }
            Some(_) => {
                return Err(Attempt::Answer(SyncError::new("box", "Something other than your server answered, so nothing was used. Check the server's address.").with_status(resp.status)));
            }
        };
        if !ok {
            let err: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            let code = s(&err, "error").unwrap_or_else(|| "server".to_string());
            let message = s(&err, "message")
                .unwrap_or_else(|| format!("The server answered {}.", resp.status));
            // taken off the server, or a newer install took over: only believed when the answer is surely the server's
            if (code == "removed" || code == "replaced")
                && (phone_box.is_some() || lower.starts_with("https://"))
            {
                let _ = self.clear();
            }
            if code == "box"
                && resp.status == 400
                && phone_box.is_none()
                && self.is_joined()
                && self.box_key().is_none()
            {
                let _ = self.put_flag(k::REJOIN, true);
            }
            return Err(Attempt::Answer(SyncError {
                code,
                message,
                status: resp.status,
            }));
        }
        Ok((resp, bytes))
    }

    /// Tries each address in turn until one answers.
    pub(crate) fn exchange(
        &self,
        mut out: Outgoing<'_>,
        addresses: &[String],
        server_key: Option<&[u8]>,
        mut sink: Option<&mut dyn std::io::Write>,
    ) -> Result<(Response, Vec<u8>), SyncError> {
        if addresses.is_empty() {
            return Err(SyncError::new(
                "address",
                "This server has no address set. Add one on its web page under Settings.",
            ));
        }
        let home = self.home();
        let streaming = matches!(out.body, Body::Stream(..));
        for (i, base) in addresses.iter().enumerate() {
            let is_home = home.as_deref() == Some(base.as_str()) && addresses.len() > 1 && i == 0;
            match self.once(
                base,
                &mut out,
                is_home,
                server_key,
                sink.as_mut().map(|s| &mut **s as &mut dyn std::io::Write),
            ) {
                Ok(done) => {
                    let _ = self.put(k::LAST, base);
                    let _ = self.put(k::HEARD, &self.clock.now_ms().to_string());
                    return Ok(done);
                }
                Err(Attempt::Answer(e)) => return Err(e),
                // a stream can't be read twice: one address only
                Err(Attempt::Net) if streaming => {
                    return Err(self.unreachable(addresses.get(..=i).unwrap_or(addresses)))
                }
                Err(Attempt::Net) => {}
            }
        }
        Err(self.unreachable(addresses))
    }

    #[allow(clippy::too_many_arguments)]
    fn send_raw(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        addresses: &[String],
        signed: bool,
        content_type: &str,
        server_key: Option<&[u8]>,
    ) -> Result<Vec<u8>, SyncError> {
        let out = Outgoing {
            method,
            path,
            body: Body::Bytes(body),
            plain_for_signing: body,
            content_type,
            signed,
            body_hash: None,
        };
        Ok(self.exchange(out, addresses, server_key, None)?.1)
    }

    fn send_json(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        addresses: &[String],
        signed: bool,
        server_key: Option<&[u8]>,
    ) -> Result<Value, SyncError> {
        let raw = self.send_raw(
            method,
            path,
            body,
            addresses,
            signed,
            "application/json",
            server_key,
        )?;
        if raw.is_empty() {
            return Ok(Value::Object(Map::new()));
        }
        serde_json::from_slice(&raw).map_err(|_| SyncError::unreadable())
    }

    /// Before joining: who the code is for and the household's name, without using the code up. `None` from a server
    /// older than 0.6.
    pub fn preview(&self, link: &JoinLink) -> Result<Option<Preview>, SyncError> {
        pin_link(link);
        let order = address_order(link.home.as_deref(), link.away.as_deref(), None);
        let key = self
            .fetch_box_key(&order, Some(&link.server_id), link.fingerprint.as_deref())?
            .map(|b| URL_SAFE_NO_PAD.decode(b.key).unwrap_or_default());
        let body = serde_json::to_vec(&json!({ "code": link.code }))
            .map_err(|_| SyncError::unreadable())?;
        let o = match self.send_json(
            "POST",
            "/api/v1/join/preview",
            &body,
            &order,
            false,
            key.as_deref(),
        ) {
            Ok(o) => o,
            Err(e) if e.status == 404 => return Ok(None),
            Err(e) => return Err(e),
        };
        let a = o.get("addresses").cloned().unwrap_or(Value::Null);
        Ok(Some(Preview {
            house: s(&o, "house").unwrap_or_default(),
            person: o.get("person").and_then(|p| s(p, "name")),
            home: s(&a, "home").or_else(|| link.home.clone()),
            away: s(&a, "away").or_else(|| link.away.clone()),
        }))
    }

    /// Joins with what a QR code held. `name` is used if the code wasn't made for a particular person.
    pub fn join(
        &self,
        link: &JoinLink,
        device_name: &str,
        name: Option<&str>,
    ) -> Result<Value, SyncError> {
        let mut device = Map::new();
        device.insert("name".into(), json!(device_name));
        device.insert(
            "pub".into(),
            json!(URL_SAFE_NO_PAD.encode(self.key.public_spki())),
        );
        device.insert("app".into(), json!(self.info.app));
        device.insert("version".into(), json!(self.info.version));
        if let Some(g) = &self.info.group {
            device.insert("group".into(), json!(g));
        }
        device.insert("install".into(), json!(self.info.install));
        let mut body = Map::new();
        body.insert("code".into(), json!(link.code));
        if let Some(n) = name {
            body.insert("name".into(), json!(n));
        }
        body.insert("device".into(), Value::Object(device));
        pin_link(link);
        let order = address_order(link.home.as_deref(), link.away.as_deref(), None);
        let found =
            self.fetch_box_key(&order, Some(&link.server_id), link.fingerprint.as_deref())?;
        let key = found
            .as_ref()
            .map(|b| URL_SAFE_NO_PAD.decode(&b.key).unwrap_or_default());
        let bytes =
            serde_json::to_vec(&Value::Object(body)).map_err(|_| SyncError::unreadable())?;
        let o = self.send_json(
            "POST",
            "/api/v1/join",
            &bytes,
            &order,
            false,
            key.as_deref(),
        )?;
        let a = o.get("addresses").cloned().unwrap_or(Value::Null);
        // joining again (a phone that joined before encryption): start afresh
        self.clear()?;
        self.put_opt(k::SERVER, s(&o, "serverId"))?;
        self.put_opt(k::DEVICE, s(&o, "deviceId"))?;
        self.put_opt(k::HOUSE, s(&o, "house"))?;
        self.put_opt(k::PERSON, o.get("person").and_then(|p| s(p, "id")))?;
        self.put_opt(k::PERSON_NAME, o.get("person").and_then(|p| s(p, "name")))?;
        self.put_home(
            s(&a, "home").or_else(|| link.home.clone()),
            s(&a, "homeCert").or_else(|| link.home_cert.clone()),
        )?;
        self.put_opt(k::AWAY, s(&a, "away").or_else(|| link.away.clone()))?;
        self.put_opt(k::BOX, found.as_ref().map(|b| b.key.clone()))?;
        self.put_flag(k::BOX_CHECKED, found.as_ref().is_some_and(|b| b.checked))?;
        self.put_flag(
            k::SIGNS_V2,
            signs_v2(&found.as_ref().and_then(|b| b.signing.clone())),
        )?;
        self.put_flag(k::NO_BOX, found.is_none())?;
        self.put(
            k::DEVICE_NAME,
            &s(&o, "deviceName").unwrap_or_else(|| device_name.to_string()),
        )?;
        self.put_opt(
            k::RESTORE,
            o.get("restore")
                .filter(|r| r.is_array())
                .map(Value::to_string),
        )?;
        self.put(k::HEARD, &self.clock.now_ms().to_string())?;
        Ok(o)
    }

    /// Says hello: which app and version this is, and which phone. Learns the household's name, yours, this phone's
    /// name, the other apps joined on it, the people, and what can be taken back.
    pub fn hello(&self) -> Result<Value, SyncError> {
        let mut q = format!(
            "app={}&version={}",
            self.info.app,
            form_encode(&self.info.version)
        );
        if let Some(g) = &self.info.group {
            q.push_str(&format!("&group={g}"));
        }
        q.push_str(&format!("&install={}", self.info.install));
        let o = self.call("GET", &format!("/api/v1/hello?{q}"), None)?;
        // signed and encrypted, so trusted: from then on, always version 2
        self.learn_signing(&versions(o.get("signing").and_then(|v| v.get("versions"))))?;
        let you = o.get("you").cloned().unwrap_or(Value::Null);
        self.put_opt(k::HOUSE, s(&o, "house").or_else(|| self.server_name()))?;
        self.put_opt(
            k::PERSON_NAME,
            you.get("person")
                .and_then(|p| s(p, "name"))
                .or_else(|| self.person_name()),
        )?;
        self.put_opt(
            k::DEVICE_NAME,
            s(&you, "deviceName").or_else(|| self.device_name()),
        )?;
        self.put_opt(
            k::APPS_HERE,
            you.get("apps").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(|x| s(x, "app"))
                    .collect::<Vec<_>>()
                    .join(",")
            }),
        )?;
        self.put_opt(
            k::PEOPLE,
            o.get("people")
                .filter(|p| p.is_array())
                .map(Value::to_string)
                .or_else(|| self.get(k::PEOPLE)),
        )?;
        self.put_opt(
            k::RESTORE,
            o.get("restore")
                .filter(|p| p.is_array())
                .map(Value::to_string)
                .or_else(|| self.get(k::RESTORE)),
        )?;
        self.put(k::FEATURES, &features(&o).join(","))?;
        self.put(k::COLLECTIONS, &collections(&o).join(","))?;
        Ok(o)
    }

    /// Whether the server's last hello listed `feature` (`backups-person`, `sync-report`), without asking it again
    /// (`Client::has_feature` asks now).
    pub fn heard_feature(&self, feature: &str) -> bool {
        self.get(k::FEATURES)
            .is_some_and(|f| f.split(',').any(|x| x == feature))
    }

    /// Whether the server's last hello listed the collection `name` (Plenty Core 0.34.3: a family store's
    /// `talk-extras`), without asking it again. False before any hello.
    pub fn heard_collection(&self, name: &str) -> bool {
        self.get(k::COLLECTIONS)
            .is_some_and(|c| c.split(',').any(|x| x == name))
    }

    /// A signed, encrypted call with a JSON body; the answer's JSON. The sync paths (`/api/v1/sync`,
    /// `/api/v1/changes`) are refused with `use-round` (Plenty Core 0.34.0): an app's records go up and down only
    /// through [`crate::round::run`], so every app restores, holds and reports the same way.
    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, SyncError> {
        if is_sync_path(path) {
            return Err(SyncError::new(
                "use-round",
                "An app's records sync only through Plenty Core's round (plenty_sync::round::run).",
            ));
        }
        self.call_sync(method, path, body)
    }

    /// The same for the sync paths too: for the round and Core's own pieces only. Tests (and the `testkit` feature)
    /// reach it as [`Client::call_unchecked`].
    pub(crate) fn call_sync(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        let bytes = match body {
            Some(b) => serde_json::to_vec(b).map_err(|_| SyncError::unreadable())?,
            None => Vec::new(),
        };
        let order = self.order();
        let key = self.box_for(&order)?;
        let answer = self.send_json(method, path, &bytes, &order, true, key.as_deref())?;
        // the server may have new addresses for itself
        if let Some(a) = answer.get("addresses").filter(|a| a.is_object()) {
            // the pin follows the server's word: a server that knows `home-cert` and sends none has had it taken off
            let cert = match s(a, "homeCert") {
                Some(c) => Some(c),
                None if self.heard_feature("home-cert") => None,
                None => self.home_cert(),
            };
            self.put_home(s(a, "home").or_else(|| self.home()), cert)?;
            self.put_opt(k::AWAY, s(a, "away").or_else(|| self.away()))?;
        }
        Ok(answer)
    }

    /// [`Client::call`] without the sync paths' refusal, for tests that talk to a server directly.
    #[cfg(any(test, feature = "testkit"))]
    pub fn call_unchecked(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, SyncError> {
        self.call_sync(method, path, body)
    }

    /// Raw bytes up (a picture, a backup file), through the encrypted link; the answer's JSON.
    pub fn upload(&self, path: &str, bytes: &[u8], content_type: &str) -> Result<Value, SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        let order = self.order();
        let key = self.box_for(&order)?;
        let raw = self.send_raw(
            "PUT",
            path,
            bytes,
            &order,
            true,
            content_type,
            key.as_deref(),
        )?;
        if raw.is_empty() {
            return Ok(Value::Object(Map::new()));
        }
        serde_json::from_slice(&raw).map_err(|_| SyncError::unreadable())
    }

    /// Raw bytes down (a picture, a backup file), through the encrypted link.
    pub fn download(&self, path: &str) -> Result<Vec<u8>, SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        let order = self.order();
        let key = self.box_for(&order)?;
        self.send_raw(
            "GET",
            path,
            &[],
            &order,
            true,
            "application/json",
            key.as_deref(),
        )
    }

    /// Addresses safe to use without the encrypted link (https, or your own network), in order.
    pub(crate) fn open_addresses(&self, path: &str) -> Vec<String> {
        self.order()
            .into_iter()
            .filter(|b| {
                safe_to_connect(
                    &format!("{}{}", b.trim_end_matches('/'), path),
                    self.resolve.as_ref(),
                )
            })
            .collect()
    }

    /// Join-once codes for the other Plenty apps on this phone (by package id), each joining as you.
    pub fn join_codes(&self, apps: &[&str]) -> Result<Vec<(String, String)>, SyncError> {
        let o = self.call("POST", "/api/v1/join-codes", Some(&json!({ "apps": apps })))?;
        Ok(o.get("codes")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Leaves the server (tells it, if it can) and forgets everything about it on this phone. `all`: every Plenty
    /// app on this phone leaves. The phone's key is forgotten too.
    pub fn leave(&self, all: bool) -> Result<(), SyncError> {
        if self.is_joined() {
            let body = all.then(|| json!({ "all": true }));
            // still leave on this phone if the server can't be told: it can be removed from the web page
            let _ = self.call("POST", "/api/v1/leave", body.as_ref());
        }
        self.clear()?;
        self.key.forget();
        Ok(())
    }

    /// Leaves the server altogether (every phone of yours, off the household). With `delete_data`, your data goes in
    /// 30 days. Leaving always works on the phone (Plenty Core 0.34.0; the 9a, 20 Dec: Leave did nothing while the
    /// server couldn't be reached): when the server can't be reached, or no longer knows this phone, this phone
    /// forgets it anyway and [`Left::told`] is false, so the app can say the server wasn't told. Only a server that
    /// answers and says no (its own words) keeps the phone joined.
    pub fn leave_server(&self, delete_data: bool) -> Result<Left, SyncError> {
        let out = self.call(
            "POST",
            "/api/v1/leave",
            Some(&json!({ "everywhere": true, "deleteData": delete_data })),
        );
        let left = match out {
            Ok(o) => Left {
                told: true,
                delete_at: o.get("deleteAt").and_then(Value::as_i64),
            },
            Err(e) if leaves_anyway(&e) => Left {
                told: false,
                delete_at: None,
            },
            Err(e) => return Err(e),
        };
        self.clear()?;
        self.key.forget();
        Ok(left)
    }
}
