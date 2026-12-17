//! Engine::ready_to_push and Engine::sync_restoring (Plenty Core 0.32.0) on a phone that hasn't joined: nothing goes
//! out, the rekey isn't run, and the words say why. With a server they're covered by each app's Household check.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::Cell;
use std::sync::Arc;

use plenty_store::{Store, StoreRestore};
use plenty_sync::http::UreqHttp;
use plenty_sync::{AppInfo, Client, Engine, SystemClock};

struct NoKey;

impl plenty_crypto::signing::DeviceKey for NoKey {
    fn public_spki(&self) -> Vec<u8> {
        Vec::new()
    }
    fn sign(&self, _message: &[u8]) -> Result<Vec<u8>, plenty_crypto::CryptoError> {
        Ok(Vec::new())
    }
}

fn phone(dir: &std::path::Path) -> (Client, Arc<Store>) {
    let store = Arc::new(Store::open(dir).unwrap());
    let client = Client::new(
        AppInfo {
            app: "notes".into(),
            version: "1.0.0".into(),
            group: None,
            install: "inst_0123456789abcdef".into(),
        },
        Arc::new(UreqHttp::new()),
        Arc::new(NoKey),
        store.clone(),
        Arc::new(SystemClock),
    );
    (client, store)
}

#[test]
fn nothing_is_pulled_or_rekeyed_unless_its_due() {
    let dir = tempfile::tempdir().unwrap();
    let (client, store) = phone(dir.path());
    store
        .put(
            "notes",
            "n1",
            serde_json::json!({ "title": "Made before joining" }),
            1,
        )
        .unwrap();
    let engine = Engine::new(&client, store.as_ref());
    let ran = Cell::new(false);
    engine
        .ready_to_push(false, || {
            ran.set(true);
            Ok(())
        })
        .unwrap();
    assert!(!ran.get(), "not due: the rekey isn't run");
    // due, but not joined: the pull says so and the rekey still waits
    let e = engine
        .ready_to_push(true, || {
            ran.set(true);
            Ok(())
        })
        .unwrap_err();
    assert_eq!(e.code, "not-joined");
    assert!(!ran.get());
}

#[test]
fn a_restoring_sync_needs_a_server_too() {
    let dir = tempfile::tempdir().unwrap();
    let (client, store) = phone(dir.path());
    let restore = StoreRestore::new(store.as_ref(), "dev_abcdefgh.", &["notes"]);
    assert_eq!(restore.collections, vec!["notes".to_string()]);
    let e = Engine::new(&client, store.as_ref())
        .sync_restoring(&restore)
        .unwrap_err();
    assert_eq!(e.code, "not-joined");
}
