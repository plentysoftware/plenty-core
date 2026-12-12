//! Two phones, both Rust: pairing over a real socket (the six digits match on both), a round that carries records
//! and a file both ways, then a shared folder.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::collections::BTreeMap;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;

use plenty_crypto::keys::{new_secret, random_bytes, spki};
use plenty_sync::phone::core::{Core, FileRef, Records, Store};
use plenty_sync::phone::folder::{round, DirFolder, Locking, Memory};
use plenty_sync::phone::ledger::{Ledger, REFS};
use plenty_sync::phone::wire::{initiate, pair_answer, pair_ask, respond, Link, PairOffer};
use serde_json::{json, Map, Value};

#[derive(Default)]
struct Phone {
    notes: Mutex<BTreeMap<String, Map<String, Value>>>,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    next: Mutex<u32>,
}

impl Store for Phone {
    fn records(&self, _c: &str) -> Result<Records, String> {
        Ok(self
            .notes
            .lock()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect())
    }
    fn write(
        &self,
        _c: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        let id = match local {
            Some(l) => l.to_string(),
            None => {
                let mut n = self.next.lock().unwrap();
                *n += 1;
                format!("in{n}")
            }
        };
        self.notes.lock().unwrap().insert(id.clone(), data.clone());
        Ok(Some(id))
    }
    fn delete(&self, _c: &str, local: &str) -> Result<(), String> {
        self.notes.lock().unwrap().remove(local);
        Ok(())
    }
    fn files(&self, _c: &str, data: &Map<String, Value>) -> Vec<FileRef> {
        data.get("photo")
            .and_then(Value::as_str)
            .map(|h| {
                vec![FileRef {
                    hash: h.into(),
                    size: -1,
                    name: h.into(),
                }]
            })
            .unwrap_or_default()
    }
    fn open_file(&self, _c: &str, f: &FileRef) -> Option<Box<dyn Read>> {
        self.files
            .lock()
            .unwrap()
            .get(&f.hash)
            .cloned()
            .map(|b| Box::new(std::io::Cursor::new(b)) as Box<dyn Read>)
    }
    fn save_file(&self, _c: &str, f: &FileRef, path: &std::path::Path) -> bool {
        self.files
            .lock()
            .unwrap()
            .insert(f.hash.clone(), std::fs::read(path).unwrap());
        true
    }
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn hash(b: &[u8]) -> String {
    plenty_sync::files::sha256_of(&mut &b[..]).unwrap()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

#[test]
fn pair_then_sync_records_and_files_then_a_folder() {
    // pairing: phone A shows the code, phone B scans it
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let shower_key = new_secret();
    let offer = PairOffer {
        host: "192.168.1.20".into(),
        port,
        secret: random_bytes(16),
        key: spki(&shower_key.public_key()),
        app: "notes".into(),
        name: "Alice's phone".into(),
    };
    let scanned = PairOffer::parse(&offer.link()).expect("the QR code reads back");
    assert_eq!(scanned, offer);
    let o2 = offer.clone();
    let shower = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        let (mut r, mut w) = (s.try_clone().unwrap(), s);
        let mut p = pair_answer(
            &mut r,
            &mut w,
            &o2,
            &shower_key,
            "phoneAAAA01",
            "Alice's phone",
        )
        .unwrap();
        let code = p.code.clone();
        let ok = p.confirm(true).unwrap();
        (code, ok, p.root.bytes().to_vec(), p.peer.clone())
    });
    let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let (mut r, mut w) = (s.try_clone().unwrap(), s);
    let mut p = pair_ask(&mut r, &mut w, &offer, "phoneBBBB02", "Bob's phone").unwrap();
    let b_code = p.code.clone();
    assert!(p.confirm(true).unwrap());
    let (a_code, a_ok, a_root, a_peer) = shower.join().unwrap();
    assert!(a_ok);
    assert_eq!(a_code, b_code, "the same six digits on both phones");
    assert_eq!(a_code.len(), 6);
    assert_eq!(a_root, p.root.bytes());
    assert_eq!(
        (a_peer.as_str(), p.peer.as_str(), p.peer_name.as_str()),
        ("phoneBBBB02", "phoneAAAA01", "Alice's phone")
    );
    let app_key = plenty_crypto::pairing::app_key(&a_root, "notes")
        .bytes()
        .to_vec();
    let pair_id = plenty_crypto::pairing::pair_id(&a_root);
    let link = Link {
        id: pair_id,
        app_key,
        gone: false,
    };

    // the two phones' things: A has a note with a photo, B a note of its own
    let photo: Vec<u8> = (0..2_500_000u32).map(|i| (i % 249) as u8).collect();
    let ph = hash(&photo);
    let a = Phone::default();
    a.notes
        .lock()
        .unwrap()
        .insert("1".into(), obj(json!({ "title": "Holiday", "photo": ph })));
    a.files.lock().unwrap().insert(ph.clone(), photo.clone());
    let b = Phone::default();
    b.notes
        .lock()
        .unwrap()
        .insert("x".into(), obj(json!({ "title": "Bins on Tuesday" })));
    let (pa, pb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut ca = Core::new(
        Ledger::new("phoneAAAA01"),
        vec!["notes".into()],
        REFS.to_vec(),
        &a,
        Some(pa.path().into()),
    );
    let mut cb = Core::new(
        Ledger::new("phoneBBBB02"),
        vec!["notes".into()],
        REFS.to_vec(),
        &b,
        Some(pb.path().into()),
    );
    assert!(ca.scan(now()) && cb.scan(now()));

    // a round over a socket: B listens, A connects
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let l2 = link.clone();
    let res = std::thread::scope(|sc| {
        let h = sc.spawn(|| {
            let (s, _) = listener.accept().unwrap();
            let (mut r, mut w) = (s.try_clone().unwrap(), s);
            respond(
                &mut r,
                &mut w,
                std::slice::from_ref(&l2),
                &mut cb,
                i64::MAX,
                &now,
            )
            .unwrap()
        });
        let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let (mut r, mut w) = (s.try_clone().unwrap(), s);
        let ra = initiate(&mut r, &mut w, &link, &mut ca, i64::MAX, &now).unwrap();
        (ra, h.join().unwrap())
    });
    let (ra, rb) = res;
    assert_eq!(
        (ra.sent, ra.received, rb.sent, rb.received),
        (1, 1, 1, 1),
        "{ra:?} {rb:?}"
    );
    assert_eq!(rb.files, 1, "the photo came across");
    assert_eq!(b.files.lock().unwrap().get(&ph).unwrap().len(), photo.len());
    assert!(b
        .notes
        .lock()
        .unwrap()
        .values()
        .any(|n| n["title"] == "Holiday"));
    assert!(a
        .notes
        .lock()
        .unwrap()
        .values()
        .any(|n| n["title"] == "Bins on Tuesday"));

    // an unpaired phone (a wrong key) is refused
    let stranger = Link {
        id: "x".into(),
        app_key: random_bytes(32),
        gone: false,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let refused = std::thread::scope(|sc| {
        let h = sc.spawn(|| {
            let (s, _) = listener.accept().unwrap();
            let (mut r, mut w) = (s.try_clone().unwrap(), s);
            respond(
                &mut r,
                &mut w,
                std::slice::from_ref(&link),
                &mut cb,
                i64::MAX,
                &now,
            )
            .is_err()
        });
        let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let (mut r, mut w) = (s.try_clone().unwrap(), s);
        let _ = initiate(&mut r, &mut w, &stranger, &mut ca, i64::MAX, &now);
        h.join().unwrap()
    });
    assert!(refused);

    // the ledgers save and read back as the Kotlin ledger's JSON
    let back = Ledger::from_json(&ca.ledger.to_json()).unwrap();
    assert_eq!(back.to_json(), ca.ledger.to_json());

    // a shared folder: A changes its note, both do a round, B has the change
    a.notes
        .lock()
        .unwrap()
        .get_mut("1")
        .unwrap()
        .insert("title".into(), json!("Holiday 2027"));
    assert!(ca.scan(now() + 10));
    let dir = tempfile::tempdir().unwrap();
    let folder = DirFolder(dir.path().into());
    let salt = [7u8; 16];
    let key = plenty_crypto::locked::password_key("our folder password", &salt, 10_000);
    let key_for = |s: &[u8], r: u32| {
        Some(plenty_crypto::locked::password_key(
            "our folder password",
            s,
            r,
        ))
    };
    let locking = Locking {
        own: Some(plenty_crypto::folder::Lock {
            key: &key,
            salt: &salt,
            rounds: 10_000,
        }),
        key_for: &key_for,
    };
    let (mut ma, mut mb) = (Memory::default(), Memory::default());
    let r1 = round(
        &mut ca,
        "notes",
        "Alice's phone",
        &folder,
        &locking,
        &mut ma,
        now(),
    );
    assert!(r1.wrote && r1.problem.is_none(), "{r1:?}");
    assert!(cb.scan(now()));
    let r2 = round(
        &mut cb,
        "notes",
        "Bob's phone",
        &folder,
        &locking,
        &mut mb,
        now(),
    );
    assert_eq!(r2.read, 1, "{r2:?}");
    assert!(b
        .notes
        .lock()
        .unwrap()
        .values()
        .any(|n| n["title"] == "Holiday 2027"));
    assert!(
        std::fs::read_dir(dir.path().join("notes-files"))
            .unwrap()
            .count()
            >= 1,
        "the photo went in the files folder"
    );
}
