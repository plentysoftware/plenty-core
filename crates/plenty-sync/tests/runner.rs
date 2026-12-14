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
use std::sync::{Arc, Mutex};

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

/// This computer as the Wi-Fi: no service discovery, so phones find each other by the address that worked.
struct Here;
impl Nearby for Here {
    fn local_address(&self) -> Option<Ipv4Addr> {
        Some(Ipv4Addr::LOCALHOST)
    }
    fn advertise(&self, _names: &[String], _port: u16) -> Box<dyn Send> {
        Box::new(())
    }
    fn look(&self, _names: &[String], _wait_ms: i64) -> Vec<(String, SocketAddr)> {
        Vec::new()
    }
    fn allows(&self, ip: IpAddr) -> bool {
        ip.is_loopback()
    }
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
            &Here,
            &|l| link_tx.send(l.to_string()).unwrap(),
            &|_, code| {
                codes2.lock().unwrap().push(code.to_string());
                true
            },
            &stop,
            &now,
        )
    });
    let link = link_rx.recv().unwrap();
    assert!(matches!(
        runner::pair_scan(&kb, "notes", "Bob", &Here, &link, &|_, _| true, &now),
        Err(PairProblem::OtherApp(_))
    ));
    let got = runner::pair_scan(
        &kb,
        key,
        "Bob's phone",
        &Here,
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

    // both run a round at the same time (B listens on another port; A finds it at the address pairing noted)
    std::thread::scope(|s| {
        let ta = s.spawn(|| {
            runner::run(
                &ka,
                &app(key, "Alice's phone", &a),
                &Here,
                &no_folder,
                &|| None,
                8_000,
                true,
                &now,
            )
        });
        let tb = s.spawn(|| {
            runner::run(
                &kb,
                &app(key, "Bob's phone", &b),
                &Here,
                &no_folder,
                &|| None,
                8_000,
                true,
                &now,
            )
        });
        let (ra, rb) = (ta.join().unwrap(), tb.join().unwrap());
        assert_eq!(ra.problem, None);
        assert_eq!(rb.problem, None);
    });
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
    std::thread::scope(|s| {
        let ta = s.spawn(|| {
            runner::run(
                &ka,
                &app(key, "A", &a),
                &Here,
                &no_folder,
                &|| None,
                6_000,
                false,
                &now,
            )
        });
        let tb = s.spawn(|| {
            runner::run(
                &kb,
                &app(key, "B", &b),
                &Here,
                &no_folder,
                &|| None,
                6_000,
                false,
                &now,
            )
        });
        ta.join().unwrap();
        tb.join().unwrap();
    });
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
        &Here,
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
        &Here,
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
        &Here,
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
        &Here,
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
