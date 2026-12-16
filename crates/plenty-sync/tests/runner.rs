//! Other ways to sync run for an app: two phones (on this computer) pair through the runner, keep the pair, sync
//! records both ways in one round each, honour the app's `include` (a kind turned off stays put), unpair and tell the
//! other phone; then two phones sync through a locked folder.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use plenty_sync::phone::core::{Records, Store};
use plenty_sync::phone::folder::{DirFolder, Folder};
use plenty_sync::phone::keep::{Keep, Lock, Sealer};
use plenty_sync::phone::runner::{self, App, Nearby, PairProblem};
use serde_json::{json, Map, Value};

struct Seal;
impl Sealer for Seal {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = vec![1u8; 12];
        out.extend(plain.iter().map(|b| b ^ 0x33));
        out.extend([0u8; 16]);
        Ok(out)
    }
    fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        Some(
            sealed
                .get(12..sealed.len() - 16)?
                .iter()
                .map(|b| b ^ 0x33)
                .collect(),
        )
    }
}

/// The Wi-Fi of this computer: who is advertised where (Android's network service discovery).
type Wifi = Arc<Mutex<Vec<(String, u16)>>>;

/// This computer as the Wi-Fi. Phones advertise the port they listen on and find each other by name, as on real
/// phones, so it doesn't matter which port each got: both phones share this computer's address, and the app's
/// port may be taken (it lies in the range Linux hands out for connections, and an earlier test's closed
/// connection can hold it for a minute). `looked` tells the test when this phone has looked for the others: from
/// then on it is listening and only waits to be found.
#[derive(Default)]
struct Here {
    wifi: Wifi,
    looked: Option<Sender<()>>,
}

/// An advertisement, gone when the round drops it.
struct Advert {
    wifi: Wifi,
    names: Vec<String>,
}
impl Drop for Advert {
    fn drop(&mut self) {
        if let Ok(mut w) = self.wifi.lock() {
            w.retain(|(n, _)| !self.names.contains(n));
        }
    }
}

impl Nearby for Here {
    fn local_address(&self) -> Option<Ipv4Addr> {
        Some(Ipv4Addr::LOCALHOST)
    }
    fn advertise(&self, names: &[String], port: u16) -> Box<dyn Send> {
        self.wifi
            .lock()
            .unwrap()
            .extend(names.iter().map(|n| (n.clone(), port)));
        Box::new(Advert {
            wifi: self.wifi.clone(),
            names: names.to_vec(),
        })
    }
    fn look(&self, names: &[String], _wait_ms: i64) -> Vec<(String, SocketAddr)> {
        let found = self
            .wifi
            .lock()
            .unwrap()
            .iter()
            .filter(|(n, _)| names.contains(n))
            .map(|(n, port)| {
                (
                    n.clone(),
                    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), *port),
                )
            })
            .collect();
        if let Some(tx) = &self.looked {
            let _ = tx.send(());
        }
        found
    }
    fn allows(&self, ip: IpAddr) -> bool {
        ip.is_loopback()
    }
}

/// How long the test waits for something that should happen at once: generous, as GitHub's computers can be slow.
const GENEROUS: Duration = Duration::from_secs(60);

/// A round's time to find the other phone: generous, as the round ends as soon as they have synced.
const ROUND_MS: i64 = 30_000;

/// Both phones run a round at the same time. A starts first; B starts once A is listening and has looked for it
/// (an event, not a wait), so B is the one that connects: to where A advertised, or to the address pairing noted.
fn round_together<'k>(
    ka: &Keep,
    a: &App<'k>,
    kb: &Keep,
    b: &App<'k>,
    manual: bool,
) -> (runner::Ran, runner::Ran) {
    let wifi = Wifi::default();
    let (looked_tx, looked_rx) = std::sync::mpsc::channel::<()>();
    let here_a = Here {
        wifi: wifi.clone(),
        looked: Some(looked_tx),
    };
    let here_b = Here { wifi, looked: None };
    std::thread::scope(|s| {
        let ta =
            s.spawn(|| runner::run(ka, a, &here_a, &no_folder, &|| None, ROUND_MS, manual, &now));
        looked_rx
            .recv_timeout(GENEROUS)
            .expect("A's round started listening");
        let tb =
            s.spawn(|| runner::run(kb, b, &here_b, &no_folder, &|| None, ROUND_MS, manual, &now));
        (ta.join().unwrap(), tb.join().unwrap())
    })
}

#[derive(Default)]
struct Things {
    items: Mutex<BTreeMap<String, Map<String, Value>>>,
    /// Timers aren't sent (the app's send kind turned off).
    no_timers: bool,
}

impl Store for Things {
    fn records(&self, _c: &str) -> Result<Records, String> {
        Ok(self
            .items
            .lock()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect())
    }
    fn include(&self, _c: &str, _l: &str, d: &Map<String, Value>) -> bool {
        !(self.no_timers && d.get("kind") == Some(&json!("timer")))
    }
    fn shared_id_of(&self, _c: &str, local: &str, _d: &Map<String, Value>) -> Option<String> {
        Some(local.to_string())
    }
    fn write(
        &self,
        _c: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        let id = local
            .map(str::to_string)
            .unwrap_or_else(|| format!("new{}", self.items.lock().unwrap().len()));
        self.items.lock().unwrap().insert(id.clone(), data.clone());
        Ok(Some(id))
    }
    fn delete(&self, _c: &str, local: &str) -> Result<(), String> {
        self.items.lock().unwrap().remove(local);
        Ok(())
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn has(t: &Things, time: &str) -> bool {
    t.items
        .lock()
        .unwrap()
        .values()
        .any(|v| v.get("time") == Some(&json!(time)) || v.get("secs") == Some(&json!(time)))
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn app<'a>(key: &'a str, name: &'a str, store: &'a Things) -> App<'a> {
    App {
        app: key,
        name,
        collections: vec!["alarms".into()],
        store,
        phone: true,
        folder: true,
        files: false,
    }
}

fn no_folder(_: &str) -> Option<Box<dyn Folder + 'static>> {
    None
}

#[test]
fn two_phones_pair_sync_and_unpair() {
    let d = tempfile::tempdir().unwrap();
    let ka = Arc::new(Keep::new(d.path().join("a"), Box::new(Seal)));
    let kb = Arc::new(Keep::new(d.path().join("b"), Box::new(Seal)));
    // a key of its own, so its port is free while other tests run
    let key = "clocktest";

    // pairing: A shows the code, B scans it; both people see the same six digits and say yes
    let (link_tx, link_rx) = std::sync::mpsc::channel::<String>();
    let codes = Arc::new(Mutex::new(Vec::<String>::new()));
    let (ka2, codes2) = (ka.clone(), codes.clone());
    let shower = std::thread::spawn(move || {
        let stop = AtomicBool::new(false);
        runner::pair_show(
            &ka2,
            key,
            "Alice's phone",
            &Here::default(),
            &|l| link_tx.send(l.to_string()).unwrap(),
            &|_, code| {
                codes2.lock().unwrap().push(code.to_string());
                true
            },
            &stop,
            &now,
        )
    });
    let link = link_rx.recv_timeout(GENEROUS).expect("A showed the code");
    assert!(matches!(
        runner::pair_scan(
            &kb,
            "notes",
            "Bob",
            &Here::default(),
            &link,
            &|_, _| true,
            &now
        ),
        Err(PairProblem::OtherApp(_))
    ));
    let got = runner::pair_scan(
        &kb,
        key,
        "Bob's phone",
        &Here::default(),
        &link,
        &|_, code| {
            codes.lock().unwrap().push(code.to_string());
            true
        },
        &now,
    );
    assert_eq!(got.unwrap(), "Alice's phone");
    assert_eq!(shower.join().unwrap().unwrap(), "Bob's phone");
    let c = codes.lock().unwrap().clone();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0], c[1], "both phones show the same six digits");
    let (pa, pb) = (ka.pairs(now()), kb.pairs(now()));
    assert_eq!((pa.len(), pb.len()), (1, 1));
    assert_eq!(pa[0].id, pb[0].id);
    assert_eq!((pa[0].side, pb[0].side), (0, 1));

    // A has an alarm and a timer; B has an alarm. A doesn't send timers.
    let a = Things {
        no_timers: true,
        ..Things::default()
    };
    a.items.lock().unwrap().insert(
        "alarm-1".into(),
        obj(json!({"kind": "alarm", "time": "06:30", "changed": 10})),
    );
    a.items.lock().unwrap().insert(
        "timer-1".into(),
        obj(json!({"kind": "timer", "secs": 300, "changed": 10})),
    );
    let b = Things::default();
    b.items.lock().unwrap().insert(
        "alarm-2".into(),
        obj(json!({"kind": "alarm", "time": "07:00", "changed": 11})),
    );

    // both run a round at the same time (each listens where it can; B finds A where it advertised, or at the
    // address pairing noted)
    let (ra, rb) = round_together(
        &ka,
        &app(key, "Alice's phone", &a),
        &kb,
        &app(key, "Bob's phone", &b),
        true,
    );
    assert_eq!(ra.problem, None);
    assert_eq!(rb.problem, None);
    assert!(has(&a, "07:00"));
    assert!(has(&b, "06:30"));
    assert!(
        b.items.lock().unwrap().len() == 2,
        "a kind turned off isn't sent"
    );
    assert!(ka.status().pair_sync.contains_key(&pa[0].id));
    assert!(kb.status().pair_sync.contains_key(&pb[0].id));

    // A unpairs; at the next contact B hears and forgets the pair too
    ka.remove_pair(&pa[0].id, true, now());
    assert!(ka.pairs(now()).is_empty());
    let (ra, rb) = round_together(&ka, &app(key, "A", &a), &kb, &app(key, "B", &b), false);
    assert_eq!(ra.problem, None);
    assert_eq!(rb.problem, None);
    assert!(kb.pairs(now()).is_empty(), "the other phone was told");
    assert!(
        ka.unpaired(now()).is_empty(),
        "and the note to tell it went"
    );
}

#[test]
fn two_phones_sync_through_a_locked_folder() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("Nextcloud");
    std::fs::create_dir_all(&shared).unwrap();
    let ka = Keep::new(d.path().join("a"), Box::new(Seal));
    let kb = Keep::new(d.path().join("b"), Box::new(Seal));
    for k in [&ka, &kb] {
        k.set_folder(Some("tree"), Some("Nextcloud"));
        k.set_lock(Lock::Own);
        k.set_folder_password(Some("same on both")).unwrap();
    }
    let a = Things::default();
    a.items.lock().unwrap().insert(
        "alarm-1".into(),
        obj(json!({"kind": "alarm", "time": "06:30", "changed": 10})),
    );
    let b = Things::default();
    let open = |_: &str| Some(Box::new(DirFolder(shared.clone())) as Box<dyn Folder>);
    let r = runner::run(
        &ka,
        &app("clock", "A", &a),
        &Here::default(),
        &open,
        &|| None,
        1_000,
        true,
        &now,
    );
    assert_eq!(r.problem, None);
    let r = runner::run(
        &kb,
        &app("clock", "B", &b),
        &Here::default(),
        &open,
        &|| None,
        1_000,
        true,
        &now,
    );
    assert_eq!(r.problem, None);
    assert_eq!(r.changed, 1);
    assert!(has(&b, "06:30"));
    assert!(kb.status().folder_sync > 0);
    // the files are locked: nothing readable in them
    for f in std::fs::read_dir(&shared).unwrap() {
        let bytes = std::fs::read(f.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("06:30"));
    }
    // a phone with another password can't read them, and says so
    let kc = Keep::new(d.path().join("c"), Box::new(Seal));
    kc.set_folder(Some("tree"), None);
    kc.set_lock(Lock::Own);
    kc.set_folder_password(Some("a different one")).unwrap();
    let c = Things::default();
    let r = runner::run(
        &kc,
        &app("clock", "C", &c),
        &Here::default(),
        &open,
        &|| None,
        1_000,
        true,
        &now,
    );
    assert!(r.problem.unwrap().contains("same password"));
    // the backup password not set: said plainly
    kc.set_lock(Lock::Backup);
    let r = runner::run(
        &kc,
        &app("clock", "C", &c),
        &Here::default(),
        &open,
        &|| None,
        1_000,
        true,
        &now,
    );
    assert!(r.problem.unwrap().contains("backup password"));
    // stopping takes this phone's file out of the folder
    runner::stop_folder(&ka, "clock", Some(&DirFolder(shared.clone())));
    assert!(ka.status().folder.is_none());
    let names: Vec<String> = std::fs::read_dir(&shared)
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!names.contains(&format!("clock-{}.plentysync", ka.me())));
}
