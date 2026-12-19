//! The Rust client against today's Node server, over the real network (test/blackbox/start-node.mjs in a
//! plenty-connect clone beside plenty-core). Skipped, saying so, when there's no clone or no Node.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use plenty_crypto::signing::DeviceKey;
use plenty_crypto::CryptoError;
use plenty_model::source::Ledger;
use plenty_store::Store;
use plenty_sync::http::UreqHttp;
use plenty_sync::link::JoinLink;
use plenty_sync::{AppInfo, Client, Engine, SystemClock};
use serde_json::{json, Value};

struct TestKey(p256::SecretKey);

impl DeviceKey for TestKey {
    fn public_spki(&self) -> Vec<u8> {
        plenty_crypto::keys::spki(&self.0.public_key())
    }
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let sig: Signature = SigningKey::from(&self.0).sign(message);
        Ok(sig.to_der().as_bytes().to_vec())
    }
}

struct Server {
    child: Child,
    base: String,
    host: String,
    cookie: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn web(
    agent: &ureq::Agent,
    method: &str,
    url: &str,
    body: Option<Value>,
    headers: &[(&str, &str)],
) -> (u16, Value, Option<String>) {
    let mut b = ureq::http::Request::builder()
        .method(method)
        .uri(url)
        .header("Content-Type", "application/json");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let bytes = body
        .map(|v| serde_json::to_vec(&v).unwrap())
        .unwrap_or_default();
    let mut r = agent.run(b.body(bytes).unwrap()).unwrap();
    let cookie = r
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let status = r.status().as_u16();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    (
        status,
        serde_json::from_str(&text).unwrap_or(Value::Null),
        cookie,
    )
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into()
}

fn start() -> Option<Server> {
    let connect = plenty_testkit::vectors_dir().join("../../plenty-connect");
    let script: PathBuf = connect.join("test/blackbox/start-node.mjs");
    if !script.exists() || Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipped: no plenty-connect clone beside plenty-core, or no Node");
        return None;
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut child = Command::new("node")
        .arg(&script)
        .arg(port.to_string())
        .current_dir(&connect)
        .env("PLENTY_TEST_FIXTURES", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening") {
        line.clear();
    }
    std::thread::spawn(move || {
        let mut sink = Vec::new();
        let _ = out.read_to_end(&mut sink);
    });
    let base = format!("http://127.0.0.1:{port}");
    let host = format!("127.0.0.1:{port}");
    let a = agent();
    assert_eq!(
        web(
            &a,
            "POST",
            &format!("{base}/__test/reset"),
            Some(json!({ "env": {} })),
            &[]
        )
        .0,
        200
    );
    let (status, body, cookie) = web(
        &a,
        "POST",
        &format!("{base}/api/v1/setup"),
        Some(
            json!({ "setupCode": "ABCD-EFGH-IJKL", "houseName": "Home", "yourName": "Alice", "passphrase": "correct horse battery staple" }),
        ),
        &[("Host", &host)],
    );
    assert_eq!(status, 200, "{body}");
    let s = Server {
        child,
        base,
        host,
        cookie: cookie.unwrap(),
    };
    let (status, body, _) = web(
        &a,
        "PUT",
        &format!("{}/api/v1/web/addresses", s.base),
        Some(json!({ "home": format!("http://{}", s.host) })),
        &[("Cookie", &s.cookie), ("Origin", &s.base)],
    );
    assert_eq!(status, 200, "{body}");
    Some(s)
}

fn invite(s: &Server) -> JoinLink {
    invite_for(s, None)
}

fn invite_for(s: &Server, person: Option<&str>) -> JoinLink {
    let req = match person {
        Some(p) => json!({ "person": p }),
        None => json!({}),
    };
    let (status, body, _) = web(
        &agent(),
        "POST",
        &format!("{}/api/v1/web/invite", s.base),
        Some(req),
        &[("Cookie", &s.cookie), ("Origin", &s.base)],
    );
    assert_eq!(status, 200, "{body}");
    JoinLink::parse(body["link"].as_str().unwrap()).expect("the server's join link reads")
}

fn phone(app: &str, dir: &std::path::Path) -> (Client, Arc<Store>) {
    phone_in(app, dir, None)
}

fn phone_in(app: &str, dir: &std::path::Path, group: Option<&str>) -> (Client, Arc<Store>) {
    let store = Arc::new(Store::open(dir).unwrap());
    let install: String = plenty_crypto::keys::random_bytes(8)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let info = AppInfo {
        app: app.into(),
        version: "1.0.0".into(),
        group: group.map(str::to_string),
        install: format!("inst_{install}"),
    };
    let client = Client::new(
        info,
        Arc::new(UreqHttp::new()),
        Arc::new(TestKey(plenty_crypto::keys::new_secret())),
        store.clone(),
        Arc::new(SystemClock),
    );
    (client, store)
}

#[test]
fn join_sync_share_files_and_leave_against_the_node_server() {
    let Some(server) = start() else { return };
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());

    // Alice's phone joins as the admin's own person (a code made for her), Bob's as a new person
    let (alice, a_store) = phone_in("notes", da.path(), Some("phone-group-alice"));
    let link = invite(&server);
    assert!(
        link.fingerprint.is_some(),
        "the QR code carries the server key's fingerprint"
    );
    assert!(alice.preview(&link).unwrap().is_some());
    alice
        .join(&link, "Alice's phone", Some("Alice two"))
        .unwrap();
    assert!(alice.is_joined() && alice.is_encrypted() && alice.is_key_checked());
    let hello = alice.hello().unwrap();
    assert!(
        alice.signs_v2(),
        "the server takes signing version 2: {}",
        hello["signing"]
    );
    assert!(hello["features"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == "settings-copy"));

    let (bob, b_store) = phone("notes", db.path());
    bob.join(&invite(&server), "Bob's phone", Some("Bob"))
        .unwrap();
    bob.hello().unwrap();
    assert!(bob.people().len() >= 2);

    // Alice writes a note, shares it with the household; Bob's phone gets it
    let id = format!("{}n1", alice.prefix().unwrap());
    a_store
        .put(
            "notes",
            &id,
            json!({ "title": "Shopping", "text": "eggs", "from_the_future": [1] }),
            0,
        )
        .unwrap();
    a_store.set_share("notes", &id, "household").unwrap();
    let r = Engine::new(&alice, a_store.as_ref()).sync().unwrap();
    assert_eq!((r.sent, r.failed), (1, 0), "{r:?}");
    assert!(a_store.get("notes", &id).unwrap().unwrap().rev > 0);
    b_store
        .put("notes", "placeholder-for-collections", json!({}), 0)
        .unwrap();
    b_store
        .set_here_only("notes", "placeholder-for-collections", true)
        .unwrap();
    let r = Engine::new(&bob, b_store.as_ref()).sync().unwrap();
    assert!(r.received >= 1, "{r:?}");
    let got = b_store
        .get("notes", &id)
        .unwrap()
        .expect("Bob's phone has Alice's note");
    assert_eq!(got.data["title"], "Shopping");
    assert_eq!(
        got.data["from_the_future"],
        json!([1]),
        "fields this version doesn't know arrive untouched"
    );
    assert_eq!(got.share, "household");

    // Bob changes it; Alice's phone gets the change
    b_store
        .update(
            "notes",
            &id,
            json!({ "text": "eggs, milk" }).as_object().unwrap(),
            0,
        )
        .unwrap();
    assert_eq!(Engine::new(&bob, b_store.as_ref()).sync().unwrap().sent, 1);
    Engine::new(&alice, a_store.as_ref()).sync().unwrap();
    assert_eq!(
        a_store.get("notes", &id).unwrap().unwrap().data["text"],
        "eggs, milk"
    );

    // Bob may not make a record in Alice's phone's name: refused with plain words, and it stays waiting
    let theirs = format!("{}stolen", alice.prefix().unwrap());
    b_store
        .put("notes", &theirs, json!({ "title": "x" }), 0)
        .unwrap();
    let r = Engine::new(&bob, b_store.as_ref()).sync().unwrap();
    assert_eq!(r.failed, 1, "{r:?}");
    assert_eq!(r.problems[0].code, "taken");
    assert!(r.problems[0].words().contains(' '));
    assert!(
        plenty_model::source::SyncSource::pending(b_store.as_ref(), "notes")
            .unwrap()
            .iter()
            .any(|p| p.change.id == theirs)
    );
    b_store.delete("notes", &theirs, 0).unwrap();
    b_store.empty_bin(0, true).unwrap();

    // Alice deletes it: it goes to Bob's recycle bin
    a_store.delete("notes", &id, 1).unwrap();
    assert_eq!(
        Engine::new(&alice, a_store.as_ref())
            .sync()
            .unwrap()
            .deleted,
        1
    );
    Engine::new(&bob, b_store.as_ref()).sync().unwrap();
    assert!(b_store.bin("notes").unwrap().iter().any(|s| s.id == id));

    // files: a small one in one go, a big one in pieces, both back exactly
    for size in [1000usize, 9 * 1024 * 1024 + 123] {
        let bytes: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
        let b2 = bytes.clone();
        let opener = move || -> std::io::Result<Box<dyn Read + Send>> {
            Ok(Box::new(std::io::Cursor::new(b2.clone())))
        };
        let hash = alice
            .upload_file(
                &opener,
                size as u64,
                "application/octet-stream",
                &mut |_, _| {},
            )
            .unwrap();
        let mut back = Vec::new();
        alice
            .download_file(&hash, &mut back, &mut |_, _| {})
            .unwrap();
        assert_eq!(back.len(), size);
        assert!(back == bytes, "file of {size} came back the same");
    }

    // an answer for someone it wasn't for: a wrong hash is refused before anything is asked
    assert_eq!(
        alice
            .download_file("../../etc/passwd", &mut Vec::new(), &mut |_, _| {})
            .unwrap_err()
            .code,
        "hash"
    );

    // leaving forgets the server on this phone
    bob.leave(false).unwrap();
    assert!(!bob.is_joined());
    assert!(Ledger::get(b_store.as_ref(), "connect.box_key")
        .unwrap()
        .is_none());
    assert_eq!(bob.hello().unwrap_err().code, "not-joined");

    // Alice's settings go up as her copy
    let settings = Prefs(std::sync::Mutex::new(
        json!({ "Prefs": { "grid": { "t": "b", "v": true } } }),
    ));
    assert_eq!(
        alice.settings_copy(&settings).unwrap(),
        plenty_sync::settings_copy::Step::SendOurs
    );
    assert_eq!(
        alice.settings_copy(&settings).unwrap(),
        plenty_sync::settings_copy::Step::Nothing
    );

    // a note Alice keeps, then the app is reinstalled on her phone: a new install, a new key, her things come back
    let keep = format!("{}n2", alice.prefix().unwrap());
    a_store
        .put("notes", &keep, json!({ "title": "Recipes" }), 0)
        .unwrap();
    Engine::new(&alice, a_store.as_ref()).sync().unwrap();
    let dc = tempfile::tempdir().unwrap();
    let (again, c_store) = phone_in("notes", dc.path(), Some("phone-group-alice"));
    again
        .join(
            &invite_for(&server, alice.person_id().as_deref()),
            "Alice's phone",
            None,
        )
        .unwrap();
    again.hello().unwrap();
    assert!(
        !again.restore_sources().is_empty(),
        "the old install is somewhere to take things back from"
    );
    let app = plenty_store::StoreRestore {
        store: c_store.as_ref(),
        prefix: again.prefix().unwrap(),
        collections: vec!["notes".into()],
    };
    let r = again.restore(&app).unwrap();
    assert!(r.restored >= 1 && r.failed == 0, "{r:?}");
    let back = format!("{}n2", again.prefix().unwrap());
    assert_eq!(
        c_store.get("notes", &back).unwrap().unwrap().data["title"],
        "Recipes"
    );
    assert!(
        plenty_model::source::SyncSource::pending(c_store.as_ref(), "notes")
            .unwrap()
            .is_empty(),
        "already on the server: nothing to send"
    );
    assert!(!again.restore_needed(&app));
    // and the reinstalled app takes her settings back
    let fresh = Prefs(std::sync::Mutex::new(json!({ "Prefs": {} })));
    assert_eq!(
        again.settings_copy(&fresh).unwrap(),
        plenty_sync::settings_copy::Step::TakeTheirs
    );
    assert_eq!(fresh.0.lock().unwrap()["Prefs"]["grid"]["v"], true);
}

struct Prefs(std::sync::Mutex<Value>);

impl plenty_sync::settings_copy::SettingsFile for Prefs {
    fn settings_json(&self) -> Value {
        self.0.lock().unwrap().clone()
    }
    fn take_copy(&self, settings: &Value) {
        *self.0.lock().unwrap() = settings.clone();
    }
}

#[test]
fn add_to_calendar_against_the_node_server() {
    use plenty_sync::calendar_bridge::{add, calendars, pick_calendar, Event, Zone};
    struct Utc;
    impl Zone for Utc {
        fn id(&self) -> String {
            "UTC".into()
        }
        fn offset(&self, _at: i64) -> i64 {
            0
        }
    }
    let Some(server) = start() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (cal, _store) = phone("calendar", dir.path());
    cal.join(&invite(&server), "Calendar phone", Some("Cal"))
        .unwrap();
    let event = Event {
        title: "Passport runs out".into(),
        start: 1_800_000_000_000,
        end: 1_800_000_000_000,
        all_day: true,
        reminder_minutes: Some(20160),
        ..Event::default()
    };
    // no private Plenty Calendar calendar yet: the app falls back to Android's chooser
    assert!(!add(&cal, &event, &Utc, None));
    // Plenty Calendar makes its first calendar, then the bridge finds it and adds the event
    let device = cal.device_id().unwrap();
    let first = format!("{}.1", device.chars().take(12).collect::<String>());
    let change = serde_json::json!({"c": "calendars", "id": first, "base": 0, "share": "private", "deleted": false, "data": {"kind": "own", "name": "Personal"}});
    let r = cal
        .call_unchecked(
            "POST",
            "/api/v1/sync",
            Some(&serde_json::json!({ "changes": [change] })),
        )
        .unwrap();
    assert_eq!(r["results"][0]["ok"], true, "{r}");
    let me = cal.person_id().unwrap();
    assert_eq!(
        pick_calendar(&calendars(&cal).unwrap(), &me),
        Some(first.clone())
    );
    assert!(add(&cal, &event, &Utc, None));
    let got = cal
        .call_unchecked("GET", "/api/v1/sync?c=events&since=0&limit=100", None)
        .unwrap();
    let ev = got["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["data"]["title"] == "Passport runs out")
        .expect("the event is on the server");
    assert_eq!(
        (
            ev["data"]["calendar"].as_str(),
            ev["data"]["allDay"].as_bool()
        ),
        (Some(first.as_str()), Some(true))
    );
    assert_eq!(ev["data"]["reminders"], serde_json::json!([20160]));
}
