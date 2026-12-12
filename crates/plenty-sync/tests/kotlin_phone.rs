//! A Rust phone and today's Kotlin phone (the real plenty-apps sync code, tools/interop/kotlin-phone): pairing, a
//! round each way with records and a photo, and a shared folder. Skipped, saying so, when the Kotlin phone isn't built.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use plenty_crypto::keys::random_bytes;
use plenty_sync::phone::core::{Core, FileRef, Records, Store};
use plenty_sync::phone::folder::{round, DirFolder, Locking, Memory};
use plenty_sync::phone::ledger::{Ledger, REFS};
use plenty_sync::phone::wire::{initiate, pair_ask, respond, Link, PairOffer};
use serde_json::{json, Map, Value};

#[derive(Default)]
struct Phone {
    notes: Mutex<BTreeMap<String, Map<String, Value>>>,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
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
        let id = local
            .map(str::to_string)
            .unwrap_or_else(|| format!("in{}", self.notes.lock().unwrap().len()));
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

fn kotlin() -> Option<PathBuf> {
    let p = plenty_testkit::vectors_dir().join(
        "../tools/interop/kotlin-phone/build/install/plenty-kotlin-phone/bin/plenty-kotlin-phone",
    );
    if p.exists() {
        Some(p)
    } else {
        eprintln!("skipped: the Kotlin phone isn't built (../plenty-apps/gradlew -p tools/interop/kotlin-phone installDist)");
        None
    }
}

fn run(bin: &PathBuf, args: &[&str]) -> Child {
    let mut c = Command::new(bin);
    c.args(args).stdout(Stdio::piped()).stderr(Stdio::inherit());
    if let Ok(home) = std::env::var("HOME") {
        let jdk = format!("{home}/opt/jdk-17");
        if std::path::Path::new(&jdk).exists() {
            c.env("JAVA_HOME", jdk);
        }
    }
    c.spawn().unwrap()
}

fn lines(child: &mut Child) -> std::io::Lines<BufReader<std::process::ChildStdout>> {
    BufReader::new(child.stdout.take().unwrap()).lines()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn rust_phone() -> (Phone, String, Vec<u8>) {
    let photo: Vec<u8> = (0..1_700_000u32).map(|i| (i % 239) as u8).collect();
    let h = plenty_sync::files::sha256_of(&mut &photo[..]).unwrap();
    let p = Phone::default();
    p.notes.lock().unwrap().insert(
        "r1".into(),
        json!({ "title": "From Rust", "photo": h })
            .as_object()
            .unwrap()
            .clone(),
    );
    p.files.lock().unwrap().insert(h.clone(), photo.clone());
    (p, h, photo)
}

fn kotlin_photo_hash() -> String {
    let ph: Vec<u8> = (0..1_300_000u32).map(|i| (i % 241) as u8).collect();
    plenty_sync::files::sha256_of(&mut &ph[..]).unwrap()
}

#[test]
fn a_rust_phone_and_a_kotlin_phone_pair_and_sync() {
    let Some(bin) = kotlin() else { return };

    // pairing: the Kotlin phone shows the code, the Rust phone scans it
    let port = free_port();
    let secret = random_bytes(16);
    let mut show = run(
        &bin,
        &[
            "pair-show",
            &port.to_string(),
            &plenty_crypto::encoding::b64u(&secret),
        ],
    );
    let mut out = lines(&mut show);
    let link_text = out.next().unwrap().unwrap();
    let offer = PairOffer::parse(&link_text).expect("Rust reads the Kotlin phone's QR code");
    let s = TcpStream::connect(("127.0.0.1", offer.port)).unwrap();
    let (mut r, mut w) = (s.try_clone().unwrap(), s);
    let mut pairing = pair_ask(&mut r, &mut w, &offer, "rustPhone0001", "Rust phone").unwrap();
    assert!(pairing.confirm(true).unwrap());
    let theirs: Value = serde_json::from_str(&out.next().unwrap().unwrap()).unwrap();
    show.wait().unwrap();
    assert_eq!(theirs["ok"], true);
    assert_eq!(
        theirs["code"].as_str().unwrap(),
        pairing.code,
        "the same six digits on both phones"
    );
    assert_eq!(theirs["peer"], "rustPhone0001");
    assert_eq!(
        theirs["root"].as_str().unwrap(),
        plenty_crypto::encoding::b64u(pairing.root.bytes())
    );
    assert_eq!(pairing.peer, "kotlinPhone01");
    let app_key = plenty_crypto::pairing::app_key(pairing.root.bytes(), "notes")
        .bytes()
        .to_vec();
    let pair_id = plenty_crypto::pairing::pair_id(pairing.root.bytes());
    let link = Link {
        id: pair_id.clone(),
        app_key: app_key.clone(),
        gone: false,
    };
    let key_text = plenty_crypto::encoding::b64u(&app_key);

    // a round: the Kotlin phone listens, the Rust phone connects
    for rust_connects in [true, false] {
        let (phone, rh, photo) = rust_phone();
        let parts = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let mut core = Core::new(
            Ledger::new("rustPhone0001"),
            vec!["notes".into()],
            REFS.to_vec(),
            &phone,
            Some(parts.path().into()),
        );
        assert!(core.scan(now()));
        let port = free_port();
        let (rr, kotlin_said) = if rust_connects {
            let mut k = run(
                &bin,
                &[
                    "respond",
                    &port.to_string(),
                    &key_text,
                    &pair_id,
                    work.path().to_str().unwrap(),
                ],
            );
            let mut out = lines(&mut k);
            assert_eq!(out.next().unwrap().unwrap(), "ready");
            let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let (mut r, mut w) = (s.try_clone().unwrap(), s);
            let rr = initiate(&mut r, &mut w, &link, &mut core, i64::MAX, &now).unwrap();
            let said: Value = serde_json::from_str(&out.next().unwrap().unwrap()).unwrap();
            k.wait().unwrap();
            (rr, said)
        } else {
            let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
            let mut k = run(
                &bin,
                &[
                    "initiate",
                    &port.to_string(),
                    &key_text,
                    &pair_id,
                    work.path().to_str().unwrap(),
                ],
            );
            let (s, _) = listener.accept().unwrap();
            let (mut r, mut w) = (s.try_clone().unwrap(), s);
            let rr = respond(
                &mut r,
                &mut w,
                std::slice::from_ref(&link),
                &mut core,
                i64::MAX,
                &now,
            )
            .unwrap();
            let said: Value =
                serde_json::from_str(&lines(&mut k).next().unwrap().unwrap()).unwrap();
            k.wait().unwrap();
            (rr, said)
        };
        assert_eq!(
            (rr.sent, rr.received, rr.files),
            (1, 1, 1),
            "rust_connects {rust_connects}: {rr:?}"
        );
        assert!(
            phone
                .notes
                .lock()
                .unwrap()
                .values()
                .any(|n| n["title"] == "From Kotlin"),
            "Rust has the Kotlin phone's note"
        );
        assert!(
            phone
                .files
                .lock()
                .unwrap()
                .contains_key(&kotlin_photo_hash()),
            "and its photo"
        );
        let k_notes = kotlin_said["notes"].as_object().unwrap();
        assert!(
            k_notes.values().any(|n| n["title"] == "From Rust"),
            "Kotlin has the Rust phone's note: {kotlin_said}"
        );
        assert!(
            kotlin_said["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f == &json!(rh)),
            "and its photo"
        );
        assert_eq!(photo.len(), 1_700_000);
    }

    // a shared folder: Rust writes its file, the Kotlin phone reads it and writes its own, Rust reads that
    let (phone, _, _) = rust_phone();
    let parts = tempfile::tempdir().unwrap();
    let mut core = Core::new(
        Ledger::new("rustPhone0001"),
        vec!["notes".into()],
        REFS.to_vec(),
        &phone,
        Some(parts.path().into()),
    );
    assert!(core.scan(now()));
    let dir = tempfile::tempdir().unwrap();
    let folder = DirFolder(dir.path().into());
    let salt = random_bytes(16);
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
    let mut memory = Memory::default();
    assert!(
        round(
            &mut core,
            "notes",
            "Rust phone",
            &folder,
            &locking,
            &mut memory,
            now()
        )
        .wrote
    );
    let work = tempfile::tempdir().unwrap();
    let mut k = run(
        &bin,
        &[
            "folder",
            dir.path().to_str().unwrap(),
            "our folder password",
            work.path().to_str().unwrap(),
        ],
    );
    let said: Value = serde_json::from_str(&lines(&mut k).next().unwrap().unwrap()).unwrap();
    k.wait().unwrap();
    assert_eq!(
        said["read"], 1,
        "Kotlin read the Rust phone's locked folder file: {said}"
    );
    assert!(said["notes"]
        .as_object()
        .unwrap()
        .values()
        .any(|n| n["title"] == "From Rust"));
    let r = round(
        &mut core,
        "notes",
        "Rust phone",
        &folder,
        &locking,
        &mut memory,
        now(),
    );
    assert_eq!(
        r.read, 1,
        "Rust read the Kotlin phone's locked folder file: {r:?}"
    );
    assert!(phone
        .notes
        .lock()
        .unwrap()
        .values()
        .any(|n| n["title"] == "From Kotlin"));
}
