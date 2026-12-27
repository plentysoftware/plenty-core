//! Sync clashes (Plenty Core 0.35.0, K8), on a phone's store against the fake server: a thing changed on another
//! phone while this one was offline is kept as a clash with both versions, this phone's goes on top as before, and
//! Keep mine, Keep theirs and Keep both each settle it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::atomic::Ordering;
use std::sync::Arc;

use plenty_store::Store;
use plenty_sync::clash::{self, Keep};
use plenty_sync::fake::{client, FakeServer, TestClock};
use plenty_sync::{Client, Engine};
use serde_json::json;

fn joined() -> (Arc<FakeServer>, Client, Store, tempfile::TempDir) {
    let server = FakeServer::new("Alex");
    server.clashes.store(true, Ordering::SeqCst);
    let c = client(&server, "talk", "phone1", Arc::new(TestClock::default()));
    c.join(&server.invite(), "Alex's phone", None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for id in ["nan", "sam"] {
        store
            .put(
                "contacts",
                id,
                json!({ "name": id, "mobile": "0400 000 001" }),
                0,
            )
            .unwrap();
    }
    assert_eq!(Engine::new(&c, &store).sync().unwrap().sent, 2);
    (server, c, store, dir)
}

/// Nan's contact changed on another phone and on this one, then this one syncs.
fn clash_on_nan(server: &FakeServer, c: &Client, store: &Store) -> clash::Clash {
    let theirs = json!({ "name": "nan", "mobile": "0400 000 002", "address": "4 Example St" });
    server.put("contacts", "nan", theirs.clone());
    let mine = json!({ "name": "nan", "mobile": "0400 000 003" });
    store.put("contacts", "nan", mine.clone(), 0).unwrap();
    let engine = Engine::new(c, store);
    engine.watch_clashes(&["contacts".to_string()]);
    let r = engine.sync().unwrap();
    assert_eq!(
        (r.sent, r.failed),
        (1, 0),
        "this phone's change still goes, on top"
    );
    let all = clash::all(c);
    assert_eq!(all.len(), 1);
    let found = all[0].clone();
    assert_eq!((found.c.as_str(), found.id.as_str()), ("contacts", "nan"));
    assert_eq!((&found.mine, &found.theirs), (&mine, &theirs));
    assert_eq!(found.differences(), vec!["mobile", "address"]);
    let on_server = server.records("contacts");
    let nan = on_server.iter().find(|(id, _)| id == "nan").unwrap();
    assert_eq!(
        nan.1, mine,
        "the household has this phone's until the person chooses"
    );
    found
}

#[test]
fn a_change_from_two_phones_is_kept_as_a_clash_and_keep_mine_ends_it() {
    let (server, c, store, _d) = joined();
    let found = clash_on_nan(&server, &c, &store);
    assert_eq!(clash::settle(&c, &store, &found, Keep::Mine).unwrap(), None);
    assert!(clash::all(&c).is_empty());
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!(r.sent, 0, "nothing more to send");
}

#[test]
fn keep_theirs_writes_the_other_version_back_and_sends_it() {
    let (server, c, store, _d) = joined();
    let found = clash_on_nan(&server, &c, &store);
    clash::settle(&c, &store, &found, Keep::Theirs).unwrap();
    assert!(clash::all(&c).is_empty());
    assert_eq!(
        store.get("contacts", "nan").unwrap().unwrap().data,
        found.theirs
    );
    assert_eq!(Engine::new(&c, &store).sync().unwrap().sent, 1);
    let on_server = server.records("contacts");
    assert_eq!(
        on_server.iter().find(|(id, _)| id == "nan").unwrap().1,
        found.theirs
    );
}

#[test]
fn keep_both_makes_a_copy_beside_it() {
    let (server, c, store, _d) = joined();
    let found = clash_on_nan(&server, &c, &store);
    let copy = clash::settle(&c, &store, &found, Keep::Both)
        .unwrap()
        .expect("a new id");
    assert!(copy.starts_with(&c.prefix().unwrap()), "{copy}");
    assert_eq!(
        store.get("contacts", &copy).unwrap().unwrap().data,
        found.theirs
    );
    assert_eq!(
        store.get("contacts", "nan").unwrap().unwrap().data,
        found.mine
    );
    assert_eq!(Engine::new(&c, &store).sync().unwrap().sent, 1);
    assert_eq!(server.records("contacts").len(), 3);
}

#[test]
fn an_unwatched_collection_still_goes_on_top_without_asking() {
    let (server, c, store, _d) = joined();
    server.put(
        "contacts",
        "sam",
        json!({ "name": "sam", "mobile": "0400 000 009" }),
    );
    store
        .put(
            "contacts",
            "sam",
            json!({ "name": "sam", "mobile": "0400 000 008" }),
            0,
        )
        .unwrap();
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!((r.sent, r.failed), (1, 0));
    assert!(clash::all(&c).is_empty(), "lastWins, as before");
}
