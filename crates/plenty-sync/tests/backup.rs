//! The backup copy on Plenty Connect: whole up to 8 MB, or as a file then named, with `backup-any-size`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, missing_docs)]

use std::sync::{Arc, Mutex};

use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use plenty_crypto::signing::DeviceKey;
use plenty_crypto::CryptoError;
use plenty_model::source::Ledger;
use plenty_store::Store;
use plenty_sync::http::{Body, Http, NetError, Request, Response};
use plenty_sync::{AppInfo, Client, SystemClock};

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

#[derive(Default)]
struct Seen(Mutex<Vec<(String, String, usize)>>);

impl Http for Seen {
    fn send(
        &self,
        r: Request<'_>,
        _sink: Option<&mut dyn std::io::Write>,
    ) -> Result<Response, NetError> {
        let n = match r.body {
            Body::Bytes(b) => b.len(),
            Body::Stream(_, n) => usize::try_from(n).unwrap(),
        };
        let path = r
            .url
            .split_once("://")
            .map(|(_, p)| p)
            .unwrap_or("")
            .to_string();
        let path = path
            .split_once('/')
            .map(|(_, p)| format!("/{p}"))
            .unwrap_or_default();
        self.0
            .lock()
            .unwrap()
            .push((r.method.to_string(), path.clone(), n));
        let body = if path.starts_with("/api/v1/files") {
            br#"{"hash":"abc"}"#.to_vec()
        } else {
            b"{}".to_vec()
        };
        Ok(Response {
            status: 200,
            body,
            ..Response::default()
        })
    }
}

fn client(seen: Arc<Seen>, joined: bool) -> (tempfile::TempDir, Client) {
    let d = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(d.path()).unwrap());
    if joined {
        for (k, v) in [
            ("connect.server", "srv_1"),
            ("connect.device", "dev_12345678"),
            ("connect.home", "http://192.168.1.2:8787"),
            ("connect.no_box", "1"),
            ("connect.box_tried", "99999999999999"),
        ] {
            Ledger::put(store.as_ref(), k, v).unwrap();
        }
    }
    let info = AppInfo {
        app: "clock".into(),
        version: "1".into(),
        group: None,
        install: "i".into(),
    };
    let key = TestKey(p256::SecretKey::random(&mut rand_core::OsRng));
    let c = Client::new(info, seen, Arc::new(key), store, Arc::new(SystemClock)).with_resolver(
        Arc::new(|_: &str| Some(vec!["192.168.1.2".parse().unwrap()])),
    );
    (d, c)
}

#[test]
fn a_backup_goes_whole_or_as_a_file() {
    let seen = Arc::new(Seen::default());
    let (_d, c) = client(seen.clone(), false);
    assert_eq!(
        c.send_backup("clock", "b.plenty", b"x", false)
            .unwrap_err()
            .code,
        "not-joined"
    );
    let (_d, c) = client(seen.clone(), true);
    c.send_backup(
        "clock",
        "plenty-alarms-2026.plenty.locked",
        b"locked bytes",
        false,
    )
    .unwrap();
    c.send_backup("clock", "big.plenty", b"locked bytes", true)
        .unwrap();
    let got = seen.0.lock().unwrap().clone();
    let paths: Vec<(String, String)> = got.iter().map(|(m, p, _)| (m.clone(), p.clone())).collect();
    assert!(paths.contains(&(
        "PUT".into(),
        "/api/v1/backups?app=clock&name=plenty-alarms-2026.plenty.locked".into()
    )));
    assert!(paths
        .iter()
        .any(|(m, p)| m == "PUT" && p.starts_with("/api/v1/files")));
    assert!(paths.contains(&("POST".into(), "/api/v1/backups/file".into())));
    let big = vec![0u8; 8 * 1024 * 1024 + 1];
    assert_eq!(
        c.send_backup("clock", "b", &big, false).unwrap_err().code,
        "too-big"
    );
}
