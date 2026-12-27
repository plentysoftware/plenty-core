//! The brake on mass deletes (Plenty Core 0.35.0, ENG-10), on a phone's store against the fake server: this phone's
//! own brake holds back most of a kind deleted at once, Keep them brings the things back, Go ahead sends them; the
//! server's brake (`held`, then `kept`) is kept waiting, never counted as failed, and answered once.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::atomic::Ordering;
use std::sync::Arc;

use plenty_model::source::SyncSource;
use plenty_store::Store;
use plenty_sync::brake::{self, Held};
use plenty_sync::fake::{client, FakeServer, TestClock, HOLD};
use plenty_sync::{Client, Engine};
use serde_json::json;

fn joined() -> (Arc<FakeServer>, Client, Store, tempfile::TempDir) {
    let server = FakeServer::new("Alex");
    let c = client(&server, "talk", "phone1", Arc::new(TestClock::default()));
    c.join(&server.invite(), "Alex's phone", None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for i in 0..60 {
        store
            .put(
                "contacts",
                &format!("c{i:02}"),
                json!({ "name": format!("Sam {i}") }),
                0,
            )
            .unwrap();
    }
    assert_eq!(Engine::new(&c, &store).sync().unwrap().sent, 60);
    (server, c, store, dir)
}

fn delete(store: &Store, n: usize) {
    for i in 0..n {
        store
            .delete("contacts", &format!("c{i:02}"), 1_000)
            .unwrap();
    }
}

#[test]
fn this_phone_holds_most_of_a_kind_back_until_asked() {
    let (server, c, store, _d) = joined();
    delete(&store, 55);
    let r = Engine::new(&c, &store).sync().unwrap();
    let held = Held {
        c: "contacts".into(),
        count: 55,
        total: 60,
        hold: None,
    };
    assert_eq!(r.held, vec![held.clone()]);
    assert_eq!((r.deleted, r.failed), (0, 0), "held, not failed");
    assert_eq!(
        server.records("contacts").len(),
        60,
        "nothing deleted on the server"
    );
    assert_eq!(brake::waiting(&c), vec![held.clone()]);

    // Keep them: everything comes back here, nothing waits
    assert_eq!(brake::keep_them(&c, &store, &held).unwrap(), 55);
    assert_eq!(store.count("contacts"), Some(60));
    assert!(brake::waiting(&c).is_empty());
    assert_eq!(Engine::new(&c, &store).sync().unwrap().deleted, 0);

    // asked again, Go ahead: they go
    delete(&store, 55);
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!(r.held.len(), 1);
    brake::go_ahead(&c, &r.held[0]).unwrap();
    assert!(brake::waiting(&c).is_empty());
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!((r.deleted, r.held.len()), (55, 0));
    assert_eq!(server.records("contacts").len(), 5);
}

#[test]
fn a_few_deletes_never_stop() {
    let (server, c, store, _d) = joined();
    delete(&store, 10);
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!((r.deleted, r.held.len()), (10, 0));
    assert_eq!(server.records("contacts").len(), 50);
}

#[test]
fn the_servers_hold_waits_here_and_keep_them_brings_them_back() {
    let (server, c, store, _d) = joined();
    server.brake.store(true, Ordering::SeqCst);
    delete(&store, 3);
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!((r.deleted, r.failed), (0, 0));
    assert_eq!(r.held.len(), 1);
    assert_eq!(r.held[0].hold.as_deref(), Some(HOLD));
    assert_eq!(r.held[0].count, 3);
    // still waiting here: sent again next round, held again
    assert_eq!(store.pending("contacts").unwrap().len(), 3);
    let again = Engine::new(&c, &store).sync().unwrap();
    assert_eq!(again.held.len(), 1);
    let on_server = brake::server_held(&c).unwrap();
    assert_eq!(on_server.len(), 1);
    assert_eq!(on_server[0].hold.as_deref(), Some(HOLD));
    // Keep them: the server is told, the things come back here
    assert_eq!(brake::keep_them(&c, &store, &r.held[0]).unwrap(), 3);
    assert_eq!(store.count("contacts"), Some(60));
    assert!(brake::server_held(&c).unwrap().is_empty());
    // a delete the server keeps (`kept`) comes back by itself
    delete(&store, 1);
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!((r.kept_back, r.deleted, r.failed), (1, 0, 0));
    assert_eq!(store.count("contacts"), Some(60));
    assert_eq!(server.records("contacts").len(), 60);
}

#[test]
fn a_go_ahead_here_answers_the_server_too() {
    let (server, c, store, _d) = joined();
    server.brake.store(true, Ordering::SeqCst);
    delete(&store, 55);
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!(r.held[0].hold, None, "this phone's own brake first");
    brake::go_ahead(&c, &r.held[0]).unwrap();
    // the server holds them too: this phone already has the person's answer, so it says Go ahead and sends again
    let r = Engine::new(&c, &store).sync().unwrap();
    assert_eq!((r.deleted, r.held.len(), r.failed), (55, 0, 0));
    assert_eq!(server.records("contacts").len(), 5);
}

#[test]
fn a_hold_id_that_isnt_one_is_refused_before_it_goes() {
    let (_server, c, _store, _d) = joined();
    assert!(brake::answer(&c, "../../web", true).is_err());
}
