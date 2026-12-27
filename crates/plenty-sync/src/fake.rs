//! A Plenty Connect server in memory, and the small pieces around it, for tests of the round, the join runner and the
//! door (Plenty Core 0.34.0; the `testkit` feature, never in an app). It answers the routes the phone uses (box, join,
//! hello, sync, move, join codes, leave, backups) as the real server does for these cases, without encryption: a
//! test server with no key, as an older server on the home network.
//!
//! It keeps what the real server keeps that matters here: people, devices (removed or not, with their phone group),
//! records with revs and owners, and the "take back from" list (`restore`, with `samePhone`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    missing_docs
)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plenty_crypto::signing::DeviceKey;
use plenty_crypto::CryptoError;
use plenty_model::record::Record;
use plenty_model::source::{FileHash, Ledger, Pending, RestoreApp, SourceError, SyncSource};
use serde_json::{json, Value};

use crate::client::{AppInfo, Client};
use crate::http::{Body, Http, NetError, Request, Response};
use crate::link::JoinLink;
use crate::Clock;

/// The server's id in every link it makes.
pub const SERVER_ID: &str = "srv_AAAAAAAAAAAAAAAA";
/// Its home address.
pub const HOME: &str = "http://192.168.1.2:8787";

#[derive(Debug, Clone)]
pub struct Device {
    pub id: String,
    pub person: String,
    pub app: String,
    pub group: Option<String>,
    pub removed: bool,
    pub synced: i64,
}

#[derive(Debug, Clone)]
struct Kept {
    c: String,
    id: String,
    rev: i64,
    owner: String,
    deleted: bool,
    data: Value,
    /// Deleted from Plenty Connect only (Plenty Connect 0.35.5's `dropped` list): sent down only with `kept=1`.
    dropped: bool,
}

#[derive(Debug, Default)]
struct World {
    people: BTreeMap<String, String>,
    codes: BTreeMap<String, String>,
    devices: Vec<Device>,
    records: Vec<Kept>,
    rev: i64,
    backups: Vec<(String, String, String, Vec<u8>)>,
    asked: Vec<String>,
    /// Every sync fetch's path with its query, as asked.
    fetches: Vec<String>,
    /// Every record id sent up, once per send.
    sends: Vec<String>,
    sent_down: usize,
    next_device: u64,
    /// The brake's one hold (Plenty Connect 0.36.0): its kind, how many deletes it holds, and its state
    /// (`waiting`, `allowed` or `kept`).
    hold: Option<(String, usize, String)>,
}

/// The fake brake's hold id.
pub const HOLD: &str = "del_fake0001";

/// The server.
#[derive(Default)]
pub struct FakeServer {
    world: Mutex<World>,
    /// When set, nothing answers (no network, or the wrong address).
    pub down: AtomicBool,
    /// When set, a record whose data holds `"tooBig": true` is refused as too big.
    pub refuse_big: AtomicBool,
    /// When set, `backups-person` is in hello's features.
    pub backups_person: AtomicBool,
    /// When set, the server's brake holds every delete until the person answers (Plenty Connect 0.36.0's
    /// `delete-brake`, one hold for the whole test).
    pub brake: AtomicBool,
    /// When set, a change sent without lastWins on a copy that changed since is answered with the newer copy
    /// (`conflict`, with `current`), as Plenty Connect does (K8's sync clashes).
    pub clashes: AtomicBool,
}

fn answer(status: u16, v: Value) -> Response {
    Response {
        status,
        body: v.to_string().into_bytes(),
        ..Response::default()
    }
}

fn query(path: &str) -> BTreeMap<String, String> {
    path.split_once('?')
        .map(|(_, q)| q)
        .unwrap_or("")
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

impl FakeServer {
    /// A server with one person.
    pub fn new(person: &str) -> Arc<FakeServer> {
        let s = Arc::new(FakeServer::default());
        s.world
            .lock()
            .unwrap()
            .people
            .insert("p_1".into(), person.into());
        s
    }

    /// A one-use join link for the person.
    pub fn invite(&self) -> JoinLink {
        let mut w = self.world.lock().unwrap();
        let code = format!("CODE{:012}", w.codes.len() + 1);
        w.codes.insert(code.clone(), "p_1".into());
        JoinLink::parse(&format!(
            "plentyconnect://join?s={SERVER_ID}&c={code}&h=http%3A%2F%2F192.168.1.2%3A8787"
        ))
        .unwrap()
    }

    /// Every device, as the web page lists them.
    pub fn devices(&self) -> Vec<Device> {
        self.world.lock().unwrap().devices.clone()
    }

    /// Removes a device (the web page's Remove), and with `phone`, every app with the same phone group.
    pub fn remove(&self, device: &str, phone: bool) {
        let mut w = self.world.lock().unwrap();
        let group = w
            .devices
            .iter()
            .find(|d| d.id == device)
            .and_then(|d| d.group.clone());
        for d in &mut w.devices {
            if d.id == device || (phone && group.is_some() && d.group == group) {
                d.removed = true;
            }
        }
    }

    /// The records the server keeps in `c` (not deleted), as (id, data).
    pub fn records(&self, c: &str) -> Vec<(String, Value)> {
        self.world
            .lock()
            .unwrap()
            .records
            .iter()
            .filter(|r| r.c == c && !r.deleted)
            .map(|r| (r.id.clone(), r.data.clone()))
            .collect()
    }

    /// Puts a record straight on the server, as another phone of the person would have sent it.
    pub fn put(&self, c: &str, id: &str, data: Value) {
        let mut w = self.world.lock().unwrap();
        w.rev += 1;
        let rev = w.rev;
        w.records.retain(|r| !(r.c == c && r.id == id));
        w.records.push(Kept {
            c: c.into(),
            id: id.into(),
            rev,
            owner: "p_1".into(),
            deleted: false,
            data,
            dropped: false,
        });
    }

    /// Deletes a record from Plenty Connect only, as the web page does (Plenty Connect 0.35.5): it's sent down as
    /// `gone: "kept"` only to a phone that asks with `kept=1`, and a phone's later send of it is taken, not stored.
    pub fn delete_here_only(&self, c: &str, id: &str) {
        let mut w = self.world.lock().unwrap();
        w.rev += 1;
        let rev = w.rev;
        if let Some(k) = w.records.iter_mut().find(|k| k.c == c && k.id == id) {
            k.rev = rev;
            k.deleted = true;
            k.data = Value::Null;
            k.dropped = true;
        }
    }

    /// Every sync fetch's path with its query, as asked.
    pub fn fetches(&self) -> Vec<String> {
        self.world.lock().unwrap().fetches.clone()
    }

    /// How many times a record was sent to the server (each send of it, stored or not).
    pub fn sends_of(&self, id: &str) -> usize {
        self.world
            .lock()
            .unwrap()
            .sends
            .iter()
            .filter(|s| *s == id)
            .count()
    }

    /// Keeps a backup copy as `device` sent it.
    pub fn keep_backup(&self, device: &str, app: &str, bytes: &[u8]) -> String {
        let mut w = self.world.lock().unwrap();
        let id = format!("b_{}", w.backups.len() + 1);
        w.backups
            .push((id.clone(), device.into(), app.into(), bytes.to_vec()));
        id
    }

    /// The routes asked so far (method and path without the query).
    pub fn asked(&self) -> Vec<String> {
        self.world.lock().unwrap().asked.clone()
    }

    /// How many records the sync route has sent down so far, counting each time one is sent again.
    pub fn sent_down(&self) -> usize {
        self.world.lock().unwrap().sent_down
    }

    fn device_of(r: &Request<'_>) -> Option<String> {
        let auth = r
            .headers
            .iter()
            .find(|(k, _)| *k == "Authorization")?
            .1
            .clone();
        let d = auth.split("d=").nth(1)?;
        Some(d.split(',').next()?.trim().to_string())
    }

    fn restore_out(w: &World, me: &Device) -> Value {
        let mut out = Vec::new();
        for d in &w.devices {
            if d.id == me.id || !d.removed || d.person != me.person || d.app != me.app {
                continue;
            }
            let prefix = format!("{}.", d.id.chars().take(12).collect::<String>());
            let n = w
                .records
                .iter()
                .filter(|r| r.id.starts_with(&prefix) && !r.deleted)
                .count();
            if n > 0 {
                out.push(json!({"prefix": prefix, "name": "Old phone", "samePhone": d.group.is_some() && d.group == me.group, "records": n}));
            }
        }
        Value::Array(out)
    }

    fn handle(&self, r: &Request<'_>) -> Response {
        let body: Value = match &r.body {
            Body::Bytes(b) if !b.is_empty() => serde_json::from_slice(b).unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let path = r
            .url
            .split_once("://")
            .and_then(|(_, p)| p.split_once('/'))
            .map(|(_, p)| format!("/{p}"))
            .unwrap_or_default();
        let bare = path.split('?').next().unwrap_or("").to_string();
        let mut w = self.world.lock().unwrap();
        w.asked.push(format!("{} {bare}", r.method));
        if bare == "/api/v1/box" {
            return answer(404, json!({"error": "not-found"}));
        }
        if bare == "/api/v1/join" && r.method == "POST" {
            let code = body["code"].as_str().unwrap_or("").to_string();
            let Some(person) = w.codes.remove(&code) else {
                return answer(
                    400,
                    json!({"error": "bad-code", "message": "That code has been used or has run out. Make a new one on the server's web page."}),
                );
            };
            w.next_device += 1;
            let id = format!("dev_{:08}", w.next_device);
            let d = Device {
                id: id.clone(),
                person: person.clone(),
                app: body["device"]["app"].as_str().unwrap_or("").into(),
                group: body["device"]["group"].as_str().map(str::to_string),
                removed: false,
                synced: 0,
            };
            w.devices.push(d.clone());
            let restore = FakeServer::restore_out(&w, &d);
            let name = w.people.get(&person).cloned().unwrap_or_default();
            return answer(
                200,
                json!({"serverId": SERVER_ID, "deviceId": id, "house": "Home", "person": {"id": person, "name": name},
                       "addresses": {"home": HOME}, "deviceName": body["device"]["name"], "restore": restore}),
            );
        }
        // everything else is signed by a device
        let Some(me) =
            FakeServer::device_of(r).and_then(|id| w.devices.iter().find(|d| d.id == id).cloned())
        else {
            return answer(
                401,
                json!({"error": "auth", "message": "This server doesn't recognise this phone."}),
            );
        };
        if me.removed {
            return answer(
                401,
                json!({"error": "removed", "message": "This phone was removed from the server."}),
            );
        }
        let person = me.person.clone();
        match (r.method, bare.as_str()) {
            ("GET", "/api/v1/hello") => {
                let mut features = vec!["sync-report"];
                if self.backups_person.load(Ordering::SeqCst) {
                    features.push("backups-person");
                }
                let apps: Vec<Value> = w
                    .devices
                    .iter()
                    .filter(|d| !d.removed && d.group.is_some() && d.group == me.group)
                    .map(|d| json!({"app": d.app, "synced": d.synced, "got": 3, "sent": 1, "refused": 0}))
                    .collect();
                let name = w.people.get(&person).cloned().unwrap_or_default();
                answer(
                    200,
                    json!({"house": "Home", "features": features,
                           "you": {"person": {"id": person, "name": name}, "deviceName": "Pixel 9a", "apps": apps},
                           "people": [{"id": person, "name": name}], "restore": FakeServer::restore_out(&w, &me)}),
                )
            }
            ("POST", "/api/v1/sync") => {
                let mut results = Vec::new();
                for ch in body["changes"].as_array().cloned().unwrap_or_default() {
                    let id = ch["id"].as_str().unwrap_or("").to_string();
                    let c = ch["c"].as_str().unwrap_or("").to_string();
                    if self.refuse_big.load(Ordering::SeqCst) && ch["data"]["tooBig"] == true {
                        results.push(json!({"id": id, "ok": false, "error": "too-big"}));
                        continue;
                    }
                    w.sends.push(id.clone());
                    // two phones changed it (as Plenty Connect without lastWins): the newer copy comes back (K8)
                    if self.clashes.load(Ordering::SeqCst) && body["lastWins"] != true {
                        let base = ch["base"].as_i64().unwrap_or(0);
                        if let Some(k) = w
                            .records
                            .iter()
                            .find(|k| k.c == c && k.id == id && k.rev != base)
                        {
                            let data = if k.deleted {
                                Value::Null
                            } else {
                                k.data.clone()
                            };
                            results.push(json!({"c": c, "id": id, "conflict": true, "current":
                                {"rev": k.rev, "deleted": k.deleted, "share": "", "owner": k.owner, "data": data}}));
                            continue;
                        }
                    }
                    if self.brake.load(Ordering::SeqCst) && ch["deleted"] == true {
                        let state = w.hold.as_ref().map(|h| h.2.clone());
                        match state.as_deref() {
                            Some("allowed") => {}
                            Some("kept") => {
                                results.push(json!({"c": c, "id": id, "error": "kept", "hold": HOLD,
                                    "message": "You said to keep them: these stay on the server. Sync again to get them back."}));
                                continue;
                            }
                            _ => {
                                let n = w.hold.as_ref().map_or(0, |h| h.1) + 1;
                                w.hold = Some((c.clone(), n, "waiting".into()));
                                results
                                    .push(json!({"c": c, "id": id, "error": "held", "hold": HOLD,
                                    "message": "This phone wants to delete these. Go ahead?"}));
                                continue;
                            }
                        }
                    }
                    // deleted from Plenty Connect only: taken, not stored (Plenty Connect 0.35.5)
                    if let Some(k) = w
                        .records
                        .iter()
                        .find(|k| k.c == c && k.id == id && k.dropped)
                    {
                        let rev = k.rev;
                        results.push(json!({"id": id, "ok": true, "rev": rev, "dropped": true}));
                        continue;
                    }
                    w.rev += 1;
                    let rev = w.rev;
                    w.records.retain(|k| !(k.c == c && k.id == id));
                    w.records.push(Kept {
                        c,
                        id: id.clone(),
                        rev,
                        owner: person.clone(),
                        deleted: ch["deleted"] == true,
                        data: ch["data"].clone(),
                        dropped: false,
                    });
                    results.push(json!({"id": id, "ok": true, "rev": rev}));
                }
                let now = w.rev;
                if let Some(d) = w.devices.iter_mut().find(|d| d.id == me.id) {
                    d.synced = now;
                }
                answer(200, json!({"results": results}))
            }
            ("GET", "/api/v1/sync") => {
                let q = query(&path);
                let cols: Vec<String> = q
                    .get("c")
                    .map(|c| {
                        c.split(',')
                            .filter(|x| !x.is_empty())
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                // as the Plenty Connect server: an empty list is refused
                if cols.is_empty() {
                    return answer(
                        400,
                        json!({"error": "collections", "message": "Ask for at least one known collection."}),
                    );
                }
                let since: i64 = q.get("since").and_then(|s| s.parse().ok()).unwrap_or(0);
                let limit: usize = q.get("limit").and_then(|s| s.parse().ok()).unwrap_or(1000);
                // Plenty Connect 0.35.5: a delete from Plenty Connect only goes down only with kept=1; totals=1
                // counts every change from `since` on, this page included
                let kept = q.get("kept").map(String::as_str) == Some("1");
                let mut found: Vec<&Kept> = w
                    .records
                    .iter()
                    .filter(|k| k.rev > since && cols.contains(&k.c) && k.owner == person)
                    .filter(|k| kept || !k.dropped)
                    .collect();
                found.sort_by_key(|k| k.rev);
                let mut totals = serde_json::Map::new();
                for c in &cols {
                    let n = found.iter().filter(|k| k.c == *c).count();
                    totals.insert(c.clone(), json!(n));
                }
                let total = found.len();
                let more = found.len() > limit;
                found.truncate(limit);
                let until = found.last().map(|k| k.rev).unwrap_or(since);
                let changes: Vec<Value> = found
                    .iter()
                    .map(|k| {
                        let mut v = json!({"c": k.c, "id": k.id, "rev": k.rev, "owner": k.owner,
                                           "share": "private", "deleted": k.deleted, "data": k.data});
                        if k.dropped {
                            v["gone"] = json!("kept");
                        }
                        v
                    })
                    .collect();
                w.sent_down += changes.len();
                w.fetches.push(path.clone());
                let mut out = json!({"changes": changes, "until": until, "more": more});
                if q.get("totals").map(String::as_str) == Some("1") {
                    out["totals"] = Value::Object(totals);
                    out["total"] = json!(total);
                }
                answer(200, out)
            }
            ("POST", "/api/v1/move") => {
                let mut results = Vec::new();
                for m in body["moves"].as_array().cloned().unwrap_or_default() {
                    let (c, from, to) = (
                        m["c"].as_str().unwrap_or(""),
                        m["from"].as_str().unwrap_or(""),
                        m["to"].as_str().unwrap_or(""),
                    );
                    w.rev += 1;
                    let rev = w.rev;
                    match w
                        .records
                        .iter_mut()
                        .find(|k| k.c == c && k.id == from && k.owner == person)
                    {
                        Some(k) => {
                            k.id = to.to_string();
                            k.rev = rev;
                            results.push(json!({"ok": true, "rev": rev}));
                        }
                        None => results.push(json!({"ok": false, "error": "not-found"})),
                    }
                }
                answer(200, json!({"results": results}))
            }
            ("POST", "/api/v1/join-codes") => {
                let mut codes = serde_json::Map::new();
                for a in body["apps"].as_array().cloned().unwrap_or_default() {
                    let code = format!("CODE{:012}", w.codes.len() + 100);
                    w.codes.insert(code.clone(), person.clone());
                    codes.insert(
                        a.as_str().unwrap_or("").to_string(),
                        json!(format!("plentyconnect://join?s={SERVER_ID}&c={code}&h=http%3A%2F%2F192.168.1.2%3A8787")),
                    );
                }
                answer(200, json!({"codes": codes}))
            }
            ("GET", "/api/v1/mine/deletes/held") => {
                let held: Vec<Value> = w
                    .hold
                    .iter()
                    .map(|(c, n, state)| json!({"id": HOLD, "c": c, "count": n, "total": n + 5, "state": state, "device": me.id}))
                    .collect();
                answer(200, json!({"held": held}))
            }
            ("POST", p) if p == format!("/api/v1/mine/deletes/held/{HOLD}") => {
                let Some(go) = body["go"].as_bool() else {
                    return answer(400, json!({"error": "go"}));
                };
                let state = if go { "allowed" } else { "kept" };
                match w.hold.as_mut() {
                    Some(h) if h.2 == "waiting" => {
                        h.2 = state.into();
                        answer(200, json!({"ok": true, "state": state}))
                    }
                    _ => answer(404, json!({"error": "not-found"})),
                }
            }
            ("POST", "/api/v1/leave") => {
                for d in &mut w.devices {
                    if d.id == me.id || (body["everywhere"] == true && d.person == person) {
                        d.removed = true;
                    }
                }
                answer(200, json!({"ok": true}))
            }
            ("GET", "/api/v1/backups") => {
                let list: Vec<Value> = w
                    .backups
                    .iter()
                    .filter(|(_, dev, app, _)| {
                        *app == me.app
                            && w.devices.iter().any(|d| d.id == *dev && d.person == person)
                    })
                    .map(|(id, dev, _, b)| json!({"id": id, "device": "Old phone", "when": 1_000, "size": b.len(), "thisDevice": *dev == me.id}))
                    .collect();
                answer(200, json!({"backups": list}))
            }
            ("GET", p) if p.starts_with("/api/v1/backups/") => {
                let id = p.trim_start_matches("/api/v1/backups/");
                match w.backups.iter().find(|(b, dev, app, _)| {
                    b == id
                        && *app == me.app
                        && w.devices.iter().any(|d| d.id == *dev && d.person == person)
                }) {
                    Some((_, _, _, bytes)) => Response {
                        status: 200,
                        body: bytes.clone(),
                        ..Response::default()
                    },
                    None => answer(404, json!({"error": "not-found"})),
                }
            }
            _ => answer(404, json!({"error": "not-found"})),
        }
    }
}

impl Http for FakeServer {
    fn send(
        &self,
        request: Request<'_>,
        sink: Option<&mut dyn std::io::Write>,
    ) -> Result<Response, NetError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(NetError::Unreachable);
        }
        let mut r = self.handle(&request);
        if let Some(s) = sink {
            if (200..300).contains(&r.status) {
                s.write_all(&r.body).map_err(|_| NetError::Sink)?;
                r.streamed = r.body.len() as u64;
                r.body.clear();
            }
        }
        Ok(r)
    }
}

/// A key that signs with nothing (the fake server doesn't check).
pub struct NullKey;

impl DeviceKey for NullKey {
    fn public_spki(&self) -> Vec<u8> {
        vec![1, 2, 3]
    }
    fn sign(&self, _message: &[u8]) -> Result<Vec<u8>, CryptoError> {
        Ok(vec![4, 5, 6])
    }
}

/// A ledger in memory.
#[derive(Default)]
pub struct MemLedger(Mutex<BTreeMap<String, String>>);

impl Ledger for MemLedger {
    fn get(&self, key: &str) -> Result<Option<String>, SourceError> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    fn put(&self, key: &str, value: &str) -> Result<(), SourceError> {
        self.0.lock().unwrap().insert(key.into(), value.into());
        Ok(())
    }
    fn remove(&self, key: &str) -> Result<(), SourceError> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

/// A clock the test moves.
#[derive(Default)]
pub struct TestClock(pub AtomicI64);

impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    fn sleep_ms(&self, ms: u64) {
        self.0
            .fetch_add(i64::try_from(ms).unwrap_or(0), Ordering::SeqCst);
    }
}

/// A client for `app` on `server`, as on one phone (`group`: the phone).
pub fn client(server: &Arc<FakeServer>, app: &str, group: &str, clock: Arc<TestClock>) -> Client {
    client_kept(server, app, group, clock, Arc::new(MemLedger::default()))
}

/// The same, keeping its details in `ledger` (a cold start reads the same ledger again).
pub fn client_kept(
    server: &Arc<FakeServer>,
    app: &str,
    group: &str,
    clock: Arc<TestClock>,
    ledger: Arc<MemLedger>,
) -> Client {
    Client::new(
        AppInfo {
            app: app.into(),
            version: "1".into(),
            group: Some(group.into()),
            install: format!("{app}_{group}"),
        },
        server.clone(),
        Arc::new(NullKey),
        ledger,
        clock,
    )
    .with_resolver(Arc::new(|_: &str| {
        Some(vec![std::net::IpAddr::from([192, 168, 1, 2])])
    }))
}

#[derive(Debug, Clone)]
struct Thing {
    data: Value,
    rev: i64,
    deleted: bool,
    changed: u64,
    sent: u64,
}

/// An app's things in memory: what's waiting, what's sent, the server's copies.
#[derive(Default)]
pub struct MemSource {
    things: Mutex<BTreeMap<(String, String), Thing>>,
    mark: AtomicU64,
    collections: Vec<String>,
}

impl MemSource {
    /// A source for these collections.
    pub fn new(collections: &[&str]) -> MemSource {
        MemSource {
            collections: collections.iter().map(|c| (*c).to_string()).collect(),
            ..MemSource::default()
        }
    }

    /// A change made on the phone (waiting to be sent).
    pub fn put(&self, c: &str, id: &str, data: Value) {
        let mark = self.mark.fetch_add(1, Ordering::SeqCst) + 1;
        let mut t = self.things.lock().unwrap();
        let rev = t
            .get(&(c.to_string(), id.to_string()))
            .map(|x| x.rev)
            .unwrap_or(0);
        t.insert(
            (c.into(), id.into()),
            Thing {
                data,
                rev,
                deleted: false,
                changed: mark,
                sent: 0,
            },
        );
    }

    /// What's on the phone in `c` (not deleted), as (id, data).
    pub fn all(&self, c: &str) -> Vec<(String, Value)> {
        self.things
            .lock()
            .unwrap()
            .iter()
            .filter(|((cc, _), t)| cc == c && !t.deleted)
            .map(|((_, id), t)| (id.clone(), t.data.clone()))
            .collect()
    }

    /// One thing's data.
    pub fn get(&self, c: &str, id: &str) -> Option<Value> {
        self.things
            .lock()
            .unwrap()
            .get(&(c.to_string(), id.to_string()))
            .map(|t| t.data.clone())
    }

    /// Deletes a thing on the phone (to the bin), waiting to be sent (as `plenty_store::Store::delete`).
    pub fn delete(&self, c: &str, id: &str) {
        let mark = self.mark.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(t) = self
            .things
            .lock()
            .unwrap()
            .get_mut(&(c.to_string(), id.to_string()))
        {
            t.deleted = true;
            t.changed = mark;
        }
    }

    /// Takes a thing off the phone, telling nobody (as `plenty_store::Store::forget`).
    pub fn forget(&self, c: &str, id: &str) {
        self.things
            .lock()
            .unwrap()
            .remove(&(c.to_string(), id.to_string()));
    }

    /// Whether anything in `c` waits to be sent.
    pub fn waiting(&self, c: &str) -> usize {
        self.things
            .lock()
            .unwrap()
            .iter()
            .filter(|((cc, _), t)| cc == c && t.changed > t.sent)
            .count()
    }

    /// This source's restore under `prefix` (this install's).
    pub fn restore_for<'a>(&'a self, prefix: &str) -> MemRestore<'a> {
        MemRestore {
            source: self,
            prefix: prefix.to_string(),
        }
    }
}

impl SyncSource for MemSource {
    fn collections(&self) -> Vec<String> {
        self.collections.clone()
    }
    fn pending(&self, collection: &str) -> Result<Vec<Pending>, SourceError> {
        Ok(self
            .things
            .lock()
            .unwrap()
            .iter()
            .filter(|((c, _), t)| c == collection && t.changed > t.sent)
            .map(|((c, id), t)| Pending {
                change: plenty_model::record::Change {
                    c: c.clone(),
                    id: id.clone(),
                    base: Some(t.rev),
                    share: None,
                    deleted: t.deleted,
                    data: (!t.deleted).then(|| t.data.clone()),
                    owner: None,
                    other: serde_json::Map::new(),
                },
                mark: t.changed,
            })
            .collect())
    }
    fn sent(&self, collection: &str, id: &str, rev: i64, mark: u64) -> Result<(), SourceError> {
        if let Some(t) = self
            .things
            .lock()
            .unwrap()
            .get_mut(&(collection.to_string(), id.to_string()))
        {
            t.rev = rev;
            t.sent = t.sent.max(mark);
        }
        Ok(())
    }
    fn apply(&self, record: &Record) -> Result<(), SourceError> {
        let mut all = self.things.lock().unwrap();
        let key = (record.c.clone(), record.id.clone());
        match all.get_mut(&key) {
            Some(t) if t.changed > t.sent => t.rev = record.rev,
            Some(t) => {
                t.rev = record.rev;
                t.deleted = record.deleted;
                if !record.deleted {
                    t.data = record.data.clone();
                }
            }
            None => {
                all.insert(
                    key,
                    Thing {
                        data: record.data.clone(),
                        rev: record.rev,
                        deleted: record.deleted,
                        changed: 0,
                        sent: 0,
                    },
                );
            }
        }
        Ok(())
    }
    fn take(&self, record: &Record) -> Result<(), SourceError> {
        if let Some(t) = self
            .things
            .lock()
            .unwrap()
            .get_mut(&(record.c.clone(), record.id.clone()))
        {
            t.sent = t.changed;
        }
        self.apply(record)
    }
    fn open_file(&self, _hash: &FileHash) -> Result<Box<dyn std::io::Read + Send>, SourceError> {
        Err(SourceError("no files here".into()))
    }
    fn save_file(
        &self,
        _hash: &FileHash,
        _data: &mut dyn std::io::Read,
    ) -> Result<(), SourceError> {
        Err(SourceError("no files here".into()))
    }
    fn stays_here(&self, _change: &plenty_model::record::Change) -> bool {
        false
    }
}

/// A [`MemSource`]'s restore: each thing made again under this install's name, already on the server once moved.
pub struct MemRestore<'a> {
    source: &'a MemSource,
    prefix: String,
}

impl RestoreApp for MemRestore<'_> {
    fn restore_collections(&self) -> Vec<String> {
        self.source.collections.clone()
    }
    fn is_here(&self, record: &Record, _local_id: &str) -> bool {
        self.source
            .things
            .lock()
            .unwrap()
            .contains_key(&(record.c.clone(), record.id.clone()))
    }
    fn restore(&self, record: &Record) -> Option<String> {
        let local = record
            .id
            .split_once('.')
            .map(|(_, l)| l)
            .unwrap_or(&record.id)
            .to_string();
        self.source.things.lock().unwrap().insert(
            (record.c.clone(), format!("{}{local}", self.prefix)),
            Thing {
                data: record.data.clone(),
                rev: 0,
                deleted: false,
                changed: 0,
                sent: 0,
            },
        );
        Some(local)
    }
    fn moved(&self, collection: &str, id: &str, rev: i64) {
        if let Some(t) = self
            .source
            .things
            .lock()
            .unwrap()
            .get_mut(&(collection.to_string(), id.to_string()))
        {
            t.rev = rev;
        }
    }
    fn discard(&self, record: &Record, local_id: &str) {
        self.source
            .things
            .lock()
            .unwrap()
            .remove(&(record.c.clone(), format!("{}{local_id}", self.prefix)));
    }
}
