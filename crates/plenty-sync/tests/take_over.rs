//! A Rust app over a joined Kotlin app: the join details come across from the Kotlin `plenty_connect` preferences
//! and the client reads them as joined.
#![allow(clippy::unwrap_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;

use plenty_model::source::Ledger;
use plenty_store::Store;

const PREFS: &str = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <string name="server">srv_abc</string>
    <string name="device">dev_123</string>
    <string name="house">Home</string>
    <string name="apps_here">notes,connect</string>
    <string name="box_key">AAAA</string>
    <boolean name="box_checked" value="true" />
    <boolean name="signs_v2" value="true" />
    <long name="heard" value="1797134700000" />
    <long name="box_tried" value="0" />
    <string name="not_the_clients">x</string>
</map>"#;

fn old() -> BTreeMap<String, serde_json::Value> {
    plenty_store::takeover::read_prefs(PREFS)
        .unwrap()
        .into_iter()
        .map(|(k, v)| (k, v.plain()))
        .collect()
}

#[test]
fn a_joined_kotlin_app_stays_joined() {
    let d = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(d.path()).unwrap());
    assert_eq!(
        plenty_sync::client::take_over(store.as_ref(), &old()).unwrap(),
        9
    );
    let get = |k: &str| Ledger::get(store.as_ref(), k).unwrap();
    assert_eq!(get("connect.server").as_deref(), Some("srv_abc"));
    assert_eq!(get("connect.box_checked").as_deref(), Some("1"));
    assert_eq!(get("connect.heard").as_deref(), Some("1797134700000"));
    assert_eq!(get("connect.not_the_clients"), None);
    // and once there's a server, it never writes over it
    Ledger::put(store.as_ref(), "connect.server", "srv_new").unwrap();
    assert_eq!(
        plenty_sync::client::take_over(store.as_ref(), &old()).unwrap(),
        0
    );
    assert_eq!(get("connect.server").as_deref(), Some("srv_new"));
}

#[test]
fn restore_notes_and_the_pull_mark_come_across() {
    let d = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(d.path()).unwrap());
    let xml = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <boolean name="own_dev_123_alarms" value="true" />
    <set name="done_dev_123_alarms"><string>dev_old.</string></set>
    <int name="tries_done_dev_123_alarms_dev_x." value="2" />
</map>"#;
    let old: BTreeMap<String, serde_json::Value> = plenty_store::takeover::read_prefs(xml)
        .unwrap()
        .into_iter()
        .map(|(k, v)| (k, v.plain()))
        .collect();
    assert_eq!(
        plenty_sync::restore::take_over(store.as_ref(), &old).unwrap(),
        2
    );
    let get = |k: &str| Ledger::get(store.as_ref(), k).unwrap();
    assert_eq!(
        get("connect.restore.own_dev_123_alarms").as_deref(),
        Some("1")
    );
    assert_eq!(
        get("connect.restore.done_dev_123_alarms").as_deref(),
        Some(r#"["dev_old."]"#)
    );
    assert_eq!(
        plenty_sync::engine::pull_key(&["alarms".to_string()]),
        "connect.pull.alarms"
    );
}
