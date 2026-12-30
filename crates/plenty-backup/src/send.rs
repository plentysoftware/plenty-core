//! Send my settings (Plenty Core 0.35.2; feature C14, the redesign's page 23): an app's settings only, group by
//! group, to another of the person's phones (through Plenty Connect), to someone at home (who chooses whether to use
//! them), or to a file. Contacts, calls, texts and every other thing stay here.
//!
//! - **What goes:** only the ticked groups' settings ([`Group::keys`]), as the same typed JSON an Export everything
//!   file carries ([`crate::settings::file_json`]). Secrets never go (PINs, passwords, keys, server addresses:
//!   [`crate::settings::is_secret`]), nor anything about this phone only, nor the data key (it isn't a setting).
//! - **Privacy groups start unticked** ([`Group::private`]); the person ticks them on purpose.
//! - **What's taken:** on the other side, only the groups chosen there, each setting through the same rules a
//!   settings file meets ([`crate::settings::accept`]): a crafted pack can't set a secret, a this-phone-only setting,
//!   a wrong kind, or turn a privacy switch off.
//!
//! ```
//! use plenty_backup::send::{pack, unpack, Group};
//! use plenty_backup::settings::Setting;
//! use std::collections::BTreeMap;
//! let groups = vec![Group::new("look", "Look and feel", "Theme, colours, text size", &["theme", "font_size"])];
//! let mine = BTreeMap::from([
//!     ("theme".to_string(), Setting::Text("dark".into())),
//!     ("app_lock_pin".to_string(), Setting::Text("123456".into())),
//! ]);
//! let p = pack("org.plentysoftware.talk", &mine, &groups, &["look".to_string()], &|_| false);
//! let text = p.to_string();
//! assert!(text.contains("dark") && !text.contains("123456"));
//! assert_eq!(unpack(&p, "org.plentysoftware.talk").unwrap().groups[0].title, "Look and feel");
//! ```

use std::collections::BTreeMap;

use serde_json::{json, Map, Value as Json};

use crate::settings::{accept, file_json, is_secret, typed_value, Rules, Setting, Value};

/// What a settings pack says it is.
pub const KIND: &str = "plenty-settings";
/// The pack's version.
pub const VERSION: i64 = 1;
/// The most groups a pack may carry.
pub const MAX_GROUPS: usize = 40;

/// One group of an app's settings, as Send my settings lists it ("Look and feel · Theme, colours, text size").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The app's own id for it (`look`).
    pub id: String,
    /// Its name ("Look and feel").
    pub title: String,
    /// The line under it ("Theme, colours, text size").
    pub line: String,
    /// The settings in it, by key. A key ending in `*` takes every key starting with what comes before it.
    pub keys: Vec<String>,
    /// A privacy or security group ("Privacy and security · Never your PIN"): unticked to start.
    pub private: bool,
}

impl Group {
    /// A group, ticked to start.
    pub fn new(id: &str, title: &str, line: &str, keys: &[&str]) -> Group {
        Group {
            id: id.into(),
            title: title.into(),
            line: line.into(),
            keys: keys.iter().map(|k| (*k).to_string()).collect(),
            private: false,
        }
    }

    /// The same group as a privacy one: unticked to start.
    pub fn private(mut self) -> Group {
        self.private = true;
        self
    }

    /// Whether `key` is one of this group's settings.
    pub fn has(&self, key: &str) -> bool {
        self.keys.iter().any(|k| match k.strip_suffix('*') {
            Some(start) => key.starts_with(start),
            None => k == key,
        })
    }
}

/// Where the settings go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendTo {
    /// Another of my phones, through Plenty Connect.
    MyPhone,
    /// Someone at home: they choose whether to use them.
    SomeoneAtHome,
    /// A file.
    File,
}

/// The groups ticked to start: every one but the private ones.
pub fn ticked_to_start(groups: &[Group]) -> Vec<String> {
    groups
        .iter()
        .filter(|g| !g.private)
        .map(|g| g.id.clone())
        .collect()
}

/// The main button's words: "Copy 1 group", "Copy 2 groups"; with nothing ticked, "Choose a group".
pub fn button_words(ticked: usize) -> String {
    match ticked {
        0 => "Choose a group".into(),
        1 => "Copy 1 group".into(),
        n => format!("Copy {n} groups"),
    }
}

/// A file's name for an app's settings: "Plenty Talk settings.json".
pub fn file_name(app_name: &str) -> String {
    let clean: String = app_name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "Plenty settings.json".into()
    } else {
        format!("{clean} settings.json")
    }
}

/// The pack: the `chosen` groups' settings from `settings`, leaving out secrets and what `stays_here` says is this
/// phone's own. A group with nothing to send is left out.
pub fn pack(
    app: &str,
    settings: &BTreeMap<String, Setting>,
    groups: &[Group],
    chosen: &[String],
    stays_here: &dyn Fn(&str) -> bool,
) -> Json {
    let mut out = Vec::new();
    for g in groups
        .iter()
        .filter(|g| chosen.contains(&g.id))
        .take(MAX_GROUPS)
    {
        let mine: BTreeMap<String, Setting> = settings
            .iter()
            .filter(|(k, _)| g.has(k) && !is_secret(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let typed = file_json(&mine, stays_here);
        if typed.is_empty() {
            continue;
        }
        out.push(json!({ "id": g.id, "title": g.title, "settings": typed }));
    }
    json!({ "kind": KIND, "version": VERSION, "app": app, "groups": out })
}

/// A pack as it came in: its groups, each with its settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    /// The app it's for.
    pub app: String,
    /// Its groups, in the order they came.
    pub groups: Vec<ReceivedGroup>,
}

/// One group of a pack that came in.
#[derive(Debug, Clone, PartialEq)]
pub struct ReceivedGroup {
    /// Its id.
    pub id: String,
    /// Its name, as the sender's app called it.
    pub title: String,
    /// Its settings, as they came.
    pub settings: Vec<(String, Value)>,
}

/// Why a pack can't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    /// It isn't a settings pack.
    #[error("that isn't a Plenty settings file")]
    NotAPack,
    /// It's a newer pack than this app reads.
    #[error("that settings file is from a newer app: update this one first")]
    Newer,
    /// It's for another app.
    #[error("those are another app's settings")]
    OtherApp,
}

/// Reads a pack for `app`. Groups and settings that aren't the right shape are skipped; secrets are dropped here
/// already.
pub fn unpack(pack: &Json, app: &str) -> Result<Received, PackError> {
    if pack.get("kind").and_then(Json::as_str) != Some(KIND) {
        return Err(PackError::NotAPack);
    }
    if pack.get("version").and_then(Json::as_i64).unwrap_or(0) > VERSION {
        return Err(PackError::Newer);
    }
    if pack.get("app").and_then(Json::as_str) != Some(app) {
        return Err(PackError::OtherApp);
    }
    let empty = Vec::new();
    let mut groups = Vec::new();
    for g in pack
        .get("groups")
        .and_then(Json::as_array)
        .unwrap_or(&empty)
        .iter()
        .take(MAX_GROUPS)
    {
        let (Some(id), Some(title), Some(set)) = (
            g.get("id").and_then(Json::as_str),
            g.get("title").and_then(Json::as_str),
            g.get("settings").and_then(Json::as_object),
        ) else {
            continue;
        };
        groups.push(ReceivedGroup {
            id: id.into(),
            title: title.chars().take(80).collect(),
            settings: typed_settings(set),
        });
    }
    Ok(Received {
        app: app.into(),
        groups,
    })
}

fn typed_settings(set: &Map<String, Json>) -> Vec<(String, Value)> {
    set.iter()
        .filter(|(k, _)| !is_secret(k))
        .filter_map(|(k, v)| typed_value(v).map(|t| (k.clone(), t)))
        .collect()
}

/// What this phone writes from a pack: the `chosen` groups' settings, each through the settings file rules
/// (`rules`, the app's own; `current`, its settings now), and only settings in this app's own groups (`groups`):
/// a pack can't add settings the app doesn't list.
pub fn take(
    received: &Received,
    chosen: &[String],
    groups: &[Group],
    current: &BTreeMap<String, Setting>,
    rules: &Rules,
) -> Vec<(String, Setting)> {
    let incoming: Vec<(String, Value)> = received
        .groups
        .iter()
        .filter(|g| chosen.contains(&g.id))
        .filter_map(|g| {
            let mine = groups.iter().find(|m| m.id == g.id)?;
            Some(
                g.settings
                    .iter()
                    .filter(|(k, _)| mine.has(k))
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    accept(current, &incoming, rules)
}

/// The collection a pack goes through Plenty Connect in, to another of the person's phones or to someone at home.
pub const COLL: &str = "settings-sent";

/// A pack ready to go through Plenty Connect: the app puts `data` in [`COLL`] under `id` and sets `share`.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    /// The record's id: the sending phone's and the moment.
    pub id: String,
    /// Who sees it: the person's own phones only (`private`), or one person at home (`people:<id>=view`).
    pub share: String,
    /// The record: the pack, who sent it and when, and which phone it came from.
    pub data: Json,
}

/// A pack for another of my phones: private, so only the person's own phones see it; the phone it came from
/// doesn't offer it to itself.
pub fn to_my_phone(pack: &Json, from_device: &str, from_name: &str, now_ms: i64) -> Outgoing {
    Outgoing {
        id: format!("{from_device}.{now_ms}"),
        share: "private".into(),
        data: json!({ "pack": pack, "from": from_name, "device": from_device, "sent": now_ms }),
    }
}

/// A pack for someone at home: shared with that one person, view only; they choose whether to use it.
pub fn to_someone(
    pack: &Json,
    person: &str,
    from_device: &str,
    from_name: &str,
    now_ms: i64,
) -> Outgoing {
    Outgoing {
        id: format!("{from_device}.{now_ms}"),
        share: format!("people:{person}=view"),
        data: json!({ "pack": pack, "from": from_name, "device": from_device, "sent": now_ms }),
    }
}

/// A pack that came through Plenty Connect, for this phone to offer ("Alex sent you Talk's settings: use them?"):
/// who sent it and the pack, or `None` when it's this phone's own or isn't one.
pub fn incoming(data: &Json, this_device: &str) -> Option<(String, Json)> {
    if data.get("device").and_then(Json::as_str) == Some(this_device) {
        return None;
    }
    let pack = data.get("pack")?;
    if pack.get("kind").and_then(Json::as_str) != Some(KIND) {
        return None;
    }
    let from: String = data
        .get("from")
        .and_then(Json::as_str)
        .unwrap_or("")
        .chars()
        .take(80)
        .collect();
    Some((from, pack.clone()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn groups() -> Vec<Group> {
        vec![
            Group::new(
                "look",
                "Look and feel",
                "Theme, colours, text size",
                &["theme", "font_size", "colour_*"],
            ),
            Group::new(
                "calls",
                "Calls and texts",
                "Quick replies, blocking, sounds",
                &["quick_replies", "ring_sound"],
            ),
            Group::new(
                "privacy",
                "Privacy and security",
                "Never your PIN",
                &["plenty_share_privately", "app_lock_pin"],
            )
            .private(),
        ]
    }

    fn mine() -> BTreeMap<String, Setting> {
        BTreeMap::from([
            ("theme".to_string(), Setting::Text("light".into())),
            ("font_size".to_string(), Setting::Int(2)),
            ("colour_accent".to_string(), Setting::Int(0x0B6E4F)),
            (
                "quick_replies".to_string(),
                Setting::Texts(vec!["On my way".into()]),
            ),
            ("app_lock_pin".to_string(), Setting::Text("482913".into())),
            ("plenty_share_privately".to_string(), Setting::Bool(true)),
            (
                "server_url".to_string(),
                Setting::Text("https://home.example".into()),
            ),
            ("not_in_a_group".to_string(), Setting::Bool(true)),
        ])
    }

    #[test]
    fn privacy_starts_unticked_and_the_button_counts() {
        assert_eq!(ticked_to_start(&groups()), vec!["look", "calls"]);
        assert_eq!(button_words(0), "Choose a group");
        assert_eq!(button_words(1), "Copy 1 group");
        assert_eq!(button_words(2), "Copy 2 groups");
        assert_eq!(file_name("Plenty Talk"), "Plenty Talk settings.json");
        assert_eq!(file_name("../.."), "Plenty settings.json");
    }

    #[test]
    fn only_the_ticked_groups_go_and_never_a_secret() {
        let all: Vec<String> = groups().iter().map(|g| g.id.clone()).collect();
        let p = pack("org.plentysoftware.talk", &mine(), &groups(), &all, &|_| {
            false
        });
        let text = p.to_string();
        assert!(!text.contains("482913"), "a PIN never travels");
        assert!(!text.contains("home.example"), "nor a server's address");
        assert!(!text.contains("not_in_a_group"), "only what's in a group");
        assert!(
            text.contains("colour_accent"),
            "a group's * takes every key it starts"
        );
        let r = unpack(&p, "org.plentysoftware.talk").unwrap();
        assert_eq!(r.groups.len(), 3);
        // just one group
        let p = pack(
            "org.plentysoftware.talk",
            &mine(),
            &groups(),
            &["calls".into()],
            &|_| false,
        );
        let r = unpack(&p, "org.plentysoftware.talk").unwrap();
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.groups[0].settings.len(), 1);
        // this phone's own settings stay
        let p = pack(
            "org.plentysoftware.talk",
            &mine(),
            &groups(),
            &["look".into()],
            &|k| k == "theme",
        );
        assert!(!p.to_string().contains("light"));
    }

    #[test]
    fn the_other_side_takes_only_what_it_chooses_through_the_rules() {
        let all: Vec<String> = groups().iter().map(|g| g.id.clone()).collect();
        let p = pack("org.plentysoftware.talk", &mine(), &groups(), &all, &|_| {
            false
        });
        let r = unpack(&p, "org.plentysoftware.talk").unwrap();
        let theirs = BTreeMap::from([
            ("theme".to_string(), Setting::Text("dark".into())),
            ("plenty_share_privately".to_string(), Setting::Bool(false)),
        ]);
        let got = take(&r, &["look".into()], &groups(), &theirs, &Rules::default());
        assert!(got.contains(&("theme".to_string(), Setting::Text("light".into()))));
        assert!(
            got.iter().all(|(k, _)| k != "quick_replies"),
            "calls wasn't chosen"
        );
        // a privacy switch may only be turned on by what comes in
        let got = take(
            &r,
            &["privacy".into()],
            &groups(),
            &theirs,
            &Rules::default(),
        );
        assert!(got.contains(&("plenty_share_privately".to_string(), Setting::Bool(true))));
    }

    #[test]
    fn packs_go_to_my_phones_privately_and_to_someone_by_name() {
        let p = pack(
            "org.plentysoftware.talk",
            &mine(),
            &groups(),
            &["look".into()],
            &|_| false,
        );
        let o = to_my_phone(&p, "dev_pixel01", "Alex", 1_000);
        assert_eq!(o.share, "private");
        assert_eq!(o.id, "dev_pixel01.1000");
        assert!(
            incoming(&o.data, "dev_pixel01").is_none(),
            "not offered back to the phone it came from"
        );
        let (from, back) = incoming(&o.data, "dev_tablet1").unwrap();
        assert_eq!(from, "Alex");
        assert_eq!(back, p);
        let o = to_someone(&p, "per_sam00001", "dev_pixel01", "Alex", 2_000);
        assert_eq!(o.share, "people:per_sam00001=view");
        assert!(incoming(&json!({ "pack": { "kind": "other" } }), "x").is_none());
    }

    #[test]
    fn a_crafted_pack_sets_nothing_it_mustnt() {
        let crafted = json!({
            "kind": KIND, "version": 1, "app": "org.plentysoftware.talk",
            "groups": [{ "id": "look", "title": "Look", "settings": {
                "app_lock_pin": { "t": "s", "v": "0000" },
                "server_url": { "t": "s", "v": "https://elsewhere.example" },
                "made_up": { "t": "b", "v": true },
                "plenty_share_privately": { "t": "b", "v": false },
                "theme": { "t": "s", "v": "dark" }
            }}]
        });
        let r = unpack(&crafted, "org.plentysoftware.talk").unwrap();
        let theirs = BTreeMap::from([
            ("plenty_share_privately".to_string(), Setting::Bool(true)),
            ("theme".to_string(), Setting::Text("light".into())),
        ]);
        let got = take(&r, &["look".into()], &groups(), &theirs, &Rules::default());
        assert_eq!(
            got,
            vec![("theme".to_string(), Setting::Text("dark".into()))]
        );
        assert_eq!(
            unpack(&json!({ "kind": "x" }), "a"),
            Err(PackError::NotAPack)
        );
        assert_eq!(
            unpack(&json!({ "kind": KIND, "version": 9, "app": "a" }), "a"),
            Err(PackError::Newer)
        );
        assert_eq!(
            unpack(&json!({ "kind": KIND, "version": 1, "app": "b" }), "a"),
            Err(PackError::OtherApp)
        );
    }
}
