//! Contacts shared with you (the Kotlin `FamilyContacts`, 0.20.4): the household's (made on the Plenty Connect web
//! page, or by an admin), kept in a "Family" group, and the contact groups people share with you ("Footy · Emily"),
//! kept as private contacts on this phone.
//!
//! Change one you can edit and the change goes back to the server (on top of the rev it was made on, the last change
//! winning), and from there to everyone it's shared with. Add a contact to a group shared with you that you can edit
//! and it's added for everyone. One shared view only can be seen and called here, and a change made to it anyway is
//! put back to the server's copy.
//!
//! The app's own contacts (yours, even when someone you share a group with changed one) stay with the app's own sync:
//! [`handles`] says which records come here instead, so the app's engine leaves them alone.
//!
//! What's known is kept in the client's ledger in the Kotlin's shapes, and [`take_over`] brings a Kotlin app's across,
//! so nothing comes down twice and the same private contacts stay in step.
//!
//! ```
//! use plenty_sync::shared_contacts::{print, Card};
//! let c = Card { given: "Sam".into(), phones: vec!["0400 111 222".into()], ..Card::default() };
//! // Java's hashCode of the Kotlin's fingerprint, so a taken-over map still matches
//! assert_eq!(print(&c), print(&c.clone()));
//! ```

use std::collections::BTreeMap;

use plenty_model::record::Record;
use plenty_model::share::{Right, Share};
use plenty_model::source::Ledger;
use plenty_protocol::problem::RecordProblem;
use rand_core::RngCore;
use serde_json::{json, Map, Value};

use crate::client::Client;
use crate::error::SyncError;

/// The collection.
pub const CONTACTS: &str = "contacts";
/// The group the household's contacts are kept in.
pub const GROUP: &str = "Family";
/// The Kotlin `ConnectPull`'s name for this pull (its mark in `plenty_connect_pull`).
pub const KOTLIN_PULL: &str = "shared-contacts-v07";
/// The Kotlin's preferences file.
pub const KOTLIN_PREFS: &str = "plenty_family_contacts";
/// The Kotlin `ConnectPull`'s preferences file.
pub const KOTLIN_PULL_PREFS: &str = "plenty_connect_pull";

const HOUSEHOLD: &str = "household";
const MAP: &str = "connect.shared_contacts.map";
const GROUPS: &str = "connect.shared_contacts.groups";
const ADMIN: &str = "connect.shared_contacts.admin";
const PROBLEMS: &str = "connect.shared_contacts.problems";
const SINCE: &str = "connect.shared_contacts.since";
const MAX_PAGES: usize = 50;

/// A contact as far as this sync goes (the fields the Kotlin read and wrote): the rest of a contact is the app's,
/// left as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    /// First name.
    pub given: String,
    /// Surname.
    pub family: String,
    /// Numbers.
    pub phones: Vec<String>,
    /// Email addresses.
    pub emails: Vec<String>,
    /// Notes.
    pub notes: String,
    /// The groups it's in, by name.
    pub groups: Vec<String>,
}

/// The app's private contacts (kept on this phone, never in an account), by the app's own id.
pub trait ContactBook {
    /// The contact, or `None` when it's gone.
    fn get(&self, local: &str) -> Option<Card>;
    /// Every private contact.
    fn all(&self) -> Vec<(String, Card)>;
    /// Writes a contact (a new one when `local` is `None`), keeping whatever else it has; its id.
    fn put(&self, local: Option<&str>, card: &Card) -> Option<String>;
    /// Deletes a contact.
    fn delete(&self, local: &str);
    /// Renames a group on every contact in it.
    fn rename_group(&self, from: &str, to: &str);
}

/// A shared contact known here: record id → this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// The private contact's id ("" when it's gone here).
    pub local: String,
    /// The server's rev last seen or sent.
    pub rev: i64,
    /// The contact's [`print`] then.
    pub print: String,
    /// Whether this person can change it.
    pub edit: bool,
    /// Its share.
    pub share: String,
    /// Whose it is.
    pub owner: String,
    /// The group record it's in.
    pub group: Option<String>,
    /// The server's copy (JSON text), so what this phone doesn't show is kept.
    pub data: String,
}

/// A contact group shared with you.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mirror {
    /// The group's name here ("Footy · Emily").
    pub title: String,
    /// Whose it is.
    pub owner: String,
    /// Its own name ("Footy").
    pub name: String,
    /// Whether this person can add to it.
    pub edit: bool,
}

/// The Kotlin's fingerprint of a contact: Java's `hashCode` of its name, numbers, emails and notes.
pub fn print(c: &Card) -> String {
    let text = [
        c.given.clone(),
        c.family.clone(),
        c.phones.join(", "),
        c.emails.join(", "),
        c.notes.clone(),
    ]
    .join("\u{0}");
    let h = text
        .encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)));
    h.to_string()
}

/// Can `me` change a record `owner` owns, shared this way (the Kotlin `Sharing.canEdit`)?
pub fn can_edit(share: &str, owner: &str, me: &str) -> bool {
    owner == me || Share::parse(Some(share)).right_of(me) == Some(Right::Edit)
}

fn text(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn load_map(l: &dyn Ledger) -> BTreeMap<String, Known> {
    let v: Value = l
        .get(MAP)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    known_from_json(&v)
}

/// The Kotlin's map (`{id: {l, r, p, e, s, o, g, d}}`) read.
fn known_from_json(v: &Value) -> BTreeMap<String, Known> {
    let Some(o) = v.as_object() else {
        return BTreeMap::new();
    };
    o.iter()
        .map(|(id, k)| {
            let local = text(k, "l");
            let local = if local.parse::<i64>().is_ok_and(|n| n < 0) {
                String::new()
            } else {
                local
            };
            let share = text(k, "s");
            let owner = text(k, "o");
            (
                id.clone(),
                Known {
                    local,
                    rev: k.get("r").and_then(Value::as_i64).unwrap_or(0),
                    print: text(k, "p"),
                    edit: k.get("e").and_then(Value::as_bool).unwrap_or(false),
                    share: if share.is_empty() {
                        "household:view".into()
                    } else {
                        share
                    },
                    owner: if owner.is_empty() {
                        HOUSEHOLD.into()
                    } else {
                        owner
                    },
                    group: Some(text(k, "g")).filter(|g| !g.is_empty()),
                    data: text(k, "d"),
                },
            )
        })
        .collect()
}

fn save_map(l: &dyn Ledger, m: &BTreeMap<String, Known>) -> Result<(), SyncError> {
    let o: Map<String, Value> = m
        .iter()
        .map(|(id, k)| {
            (
                id.clone(),
                json!({"l": k.local, "r": k.rev, "p": k.print, "e": k.edit, "s": k.share, "o": k.owner,
                       "g": k.group.clone().unwrap_or_default(), "d": k.data}),
            )
        })
        .collect();
    l.put(MAP, &Value::Object(o).to_string())
        .map_err(SyncError::store)
}

fn groups_from_json(v: &Value) -> BTreeMap<String, Mirror> {
    let Some(o) = v.as_object() else {
        return BTreeMap::new();
    };
    o.iter()
        .map(|(id, g)| {
            (
                id.clone(),
                Mirror {
                    title: text(g, "t"),
                    owner: text(g, "o"),
                    name: text(g, "n"),
                    edit: g.get("e").and_then(Value::as_bool).unwrap_or(false),
                },
            )
        })
        .collect()
}

fn load_groups(l: &dyn Ledger) -> BTreeMap<String, Mirror> {
    let v: Value = l
        .get(GROUPS)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    groups_from_json(&v)
}

fn save_groups(l: &dyn Ledger, m: &BTreeMap<String, Mirror>) -> Result<(), SyncError> {
    let o: Map<String, Value> = m
        .iter()
        .map(|(id, g)| {
            (
                id.clone(),
                json!({"t": g.title, "o": g.owner, "n": g.name, "e": g.edit}),
            )
        })
        .collect();
    l.put(GROUPS, &Value::Object(o).to_string())
        .map_err(SyncError::store)
}

/// Brings a Kotlin app's shared contacts across: `family` is its `plenty_family_contacts` preferences and `pull` its
/// `plenty_connect_pull` ones, each value as `plenty_store::takeover::Pref::plain` gives it. The private contacts'
/// ids stay the same (the app takes them over with their ids). Does nothing once this app has its own. How many
/// shared contacts came across.
pub fn take_over(
    ledger: &dyn Ledger,
    family: &BTreeMap<String, Value>,
    pull: &BTreeMap<String, Value>,
) -> Result<usize, SyncError> {
    if ledger.get(MAP).map_err(SyncError::store)?.is_some() {
        return Ok(0);
    }
    let parse = |k: &str| -> Value {
        family
            .get(k)
            .and_then(Value::as_str)
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or(Value::Null)
    };
    let map = known_from_json(&parse("map"));
    let groups = groups_from_json(&parse("groups"));
    if map.is_empty() && groups.is_empty() {
        return Ok(0);
    }
    save_map(ledger, &map)?;
    save_groups(ledger, &groups)?;
    if let Some(admin) = family.get("admin").and_then(Value::as_bool) {
        ledger
            .put(ADMIN, if admin { "1" } else { "0" })
            .map_err(SyncError::store)?;
    }
    if let Some(since) = pull.get(KOTLIN_PULL).and_then(Value::as_i64) {
        ledger
            .put(SINCE, &since.to_string())
            .map_err(SyncError::store)?;
    }
    Ok(map.len())
}

/// Whether a contacts record pulled by the app's own engine is one of these (someone else's, or one known here
/// as shared), so the engine leaves it to [`sync`].
pub fn handles(client: &Client, record: &Record) -> bool {
    if record.c != CONTACTS {
        return false;
    }
    let me = client.person_id().unwrap_or_default();
    record.owner != me || load_map(client.ledger()).contains_key(&record.id)
}

/// What the server didn't keep in the last [`sync`] (a change to a shared contact that was refused, say), with its
/// reason, so the app can tell the person.
pub fn problems(client: &Client) -> Vec<RecordProblem> {
    client
        .ledger()
        .get(PROBLEMS)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
        .unwrap_or_default()
        .iter()
        .map(|p| {
            let id = text(p, "id");
            RecordProblem {
                collection: CONTACTS.into(),
                id: id.clone(),
                local_id: id,
                code: Some(text(p, "code"))
                    .filter(|c| !c.is_empty())
                    .unwrap_or_else(|| "unknown".into()),
                message: Some(text(p, "message")).filter(|m| !m.is_empty()),
            }
        })
        .collect()
}

/// The private contacts that are shared contacts (never sent as the person's own).
pub fn local_ids(client: &Client) -> Vec<String> {
    load_map(client.ledger())
        .into_values()
        .map(|k| k.local)
        .filter(|l| !l.is_empty())
        .collect()
}

/// Is this private contact a shared one the person can only view?
pub fn view_only(client: &Client, local: &str) -> bool {
    load_map(client.ledger())
        .values()
        .any(|k| k.local == local && !k.edit)
}

/// Left the server: the shared contacts stay on this phone as ordinary private contacts; nothing is in step any more.
pub fn forget(client: &Client) -> Result<(), SyncError> {
    for k in [MAP, GROUPS, ADMIN, PROBLEMS, SINCE] {
        client.ledger().remove(k).map_err(SyncError::store)?;
    }
    Ok(())
}

/// A record's data as a card (the Kotlin `fill`): a name as one string or its parts; numbers and emails as strings
/// or objects. `group` is added to the card's groups.
pub fn fill(card: &mut Card, d: &Value, group: Option<&str>) {
    let (given, family) = match d.get("name") {
        Some(Value::String(n)) => {
            let n = n.trim();
            match n.rsplit_once(' ') {
                Some((a, b)) => (a.to_string(), b.to_string()),
                None => (n.to_string(), String::new()),
            }
        }
        Some(o @ Value::Object(_)) => (text(o, "given"), text(o, "family")),
        _ => (String::new(), String::new()),
    };
    card.given = given;
    card.family = family;
    let strings = |key: &str, field: &str| -> Vec<String> {
        d.get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|e| match e {
                        Value::String(s) => Some(s.clone()),
                        Value::Object(_) => {
                            e.get(field).and_then(Value::as_str).map(str::to_string)
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    card.phones = strings("phones", "number");
    card.emails = strings("emails", "address");
    card.notes = text(d, "notes");
    if let Some(g) = group {
        if !card.groups.iter().any(|x| x == g) {
            card.groups.push(g.to_string());
        }
    }
}

/// What to send (the Kotlin `dataOf`): the server's copy, so what this phone doesn't show (addresses) is kept, with
/// what changed.
pub fn data_of(c: &Card, theirs: Option<&Value>, family: bool) -> Value {
    let mut m = Map::new();
    if let Some(Value::Object(o)) = theirs {
        for (k, v) in o {
            if !matches!(k.as_str(), "name" | "phones" | "emails" | "notes") {
                m.insert(k.clone(), v.clone());
            }
        }
    }
    let display: Vec<&str> = [c.given.as_str(), c.family.as_str()]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect();
    m.insert(
        "name".into(),
        json!({"given": c.given, "family": c.family, "display": display.join(" ")}),
    );
    m.insert(
        "phones".into(),
        Value::Array(
            c.phones
                .iter()
                .map(|n| json!({"type": "mobile", "number": n}))
                .collect(),
        ),
    );
    m.insert(
        "emails".into(),
        Value::Array(
            c.emails
                .iter()
                .map(|a| json!({"type": "home", "address": a}))
                .collect(),
        ),
    );
    m.insert("notes".into(), json!(c.notes));
    if family {
        m.insert("family".into(), json!(true));
    }
    Value::Object(m)
}

fn put_field(v: &mut Value, k: &str, x: Value) {
    if let Value::Object(m) = v {
        m.insert(k.to_string(), x);
    }
}

fn new_id() -> String {
    let mut b = [0u8; 8];
    rand_core::OsRng.fill_bytes(&mut b);
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("ct_{hex}")
}

/// What to do with a change's answer.
enum After {
    /// A delete: forgotten when kept, else left to try again.
    Deleted(String, Known),
    /// A change: the new rev, print and copy when kept.
    Changed(String, Known),
    /// A new one in a shared group.
    Added(String, Known),
}

/// The changes to send (the Kotlin's step 1): shared contacts changed or deleted here that the person can edit, and
/// new ones in groups shared with them that they can add to. View-only ones changed here are marked to be put back
/// (the second value: pull everything again).
fn plan_up(
    known: &mut BTreeMap<String, Known>,
    groups: &BTreeMap<String, Mirror>,
    book: &dyn ContactBook,
) -> (Vec<Value>, Vec<After>, bool) {
    let mut changes = Vec::new();
    let mut after = Vec::new();
    let mut again = false;
    for (id, k) in known.clone() {
        let local = Some(k.local.as_str())
            .filter(|l| !l.is_empty())
            .and_then(|l| book.get(l));
        let Some(local) = local else {
            if k.edit {
                changes.push(json!({"c": CONTACTS, "id": id, "base": k.rev, "deleted": true}));
                after.push(After::Deleted(id, k));
            }
            continue;
        };
        if print(&local) == k.print {
            continue;
        }
        if !k.edit {
            // view only: back to the server's copy, from the start of the pull
            known.insert(
                id,
                Known {
                    rev: 0,
                    print: String::new(),
                    ..k
                },
            );
            again = true;
            continue;
        }
        let theirs: Option<Value> = serde_json::from_str(&k.data).ok();
        let data = data_of(&local, theirs.as_ref(), k.owner == HOUSEHOLD);
        let data_text = data.to_string();
        let mut ch = json!({"c": CONTACTS, "id": id, "base": k.rev, "data": data});
        if k.owner == HOUSEHOLD {
            put_field(&mut ch, "owner", json!(HOUSEHOLD));
        }
        changes.push(ch);
        after.push(After::Changed(
            id,
            Known {
                print: print(&local),
                data: data_text,
                ..k
            },
        ));
    }
    let known_local: Vec<String> = known.values().map(|k| k.local.clone()).collect();
    let all = book.all();
    for (gid, g) in groups.iter().filter(|(_, g)| g.edit) {
        for (lid, c) in all
            .iter()
            .filter(|(l, c)| c.groups.contains(&g.title) && !known_local.contains(l))
        {
            let id = new_id();
            let mut data = data_of(c, None, false);
            put_field(&mut data, "group", json!(gid));
            put_field(&mut data, "groupName", json!(g.name));
            let data_text = data.to_string();
            changes.push(json!({"c": CONTACTS, "id": id, "data": data}));
            after.push(After::Added(
                id,
                Known {
                    local: lid.clone(),
                    rev: 0,
                    print: print(c),
                    edit: true,
                    share: "private".into(),
                    owner: g.owner.clone(),
                    group: Some(gid.clone()),
                    data: data_text,
                },
            ));
        }
    }
    (changes, after, again)
}

fn answered(known: &mut BTreeMap<String, Known>, after: After, r: &Value) {
    let ok = r.get("ok").and_then(Value::as_bool) == Some(true);
    let rev = r.get("rev").and_then(Value::as_i64).unwrap_or(0);
    match after {
        After::Deleted(id, k) => {
            if ok {
                known.remove(&id);
            } else {
                known.insert(
                    id,
                    Known {
                        local: String::new(),
                        rev: 0,
                        print: String::new(),
                        ..k
                    },
                );
            }
        }
        After::Changed(id, k) => {
            if ok {
                known.insert(id, Known { rev, ..k });
            }
        }
        After::Added(id, k) => {
            if ok {
                let share = Some(text(r, "share"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or(k.share.clone());
                known.insert(id, Known { rev, share, ..k });
            }
        }
    }
}

/// Who's doing the pulling.
pub struct Me<'a> {
    /// The person's id.
    pub id: &'a str,
    /// A household admin (who can change the household's own records).
    pub admin: bool,
    /// Everyone's names by id.
    pub people: &'a BTreeMap<String, String>,
}

impl Me<'_> {
    fn name_of(&self, owner: &str) -> String {
        self.people
            .get(owner)
            .cloned()
            .unwrap_or_else(|| "?".into())
    }
    fn can_edit(&self, share: &str, owner: &str) -> bool {
        can_edit(share, owner, self.id) || (owner == HOUSEHOLD && self.admin)
    }
}

/// One pulled page applied (the Kotlin's step 2): groups shared with the person, and contacts shared with them.
/// The person's own records are the app's own sync's.
pub fn apply_down(
    known: &mut BTreeMap<String, Known>,
    groups: &mut BTreeMap<String, Mirror>,
    book: &dyn ContactBook,
    me: &Me<'_>,
    list: &[Record],
) {
    for ch in list.iter().filter(|c| c.c == CONTACTS) {
        let d = &ch.data;
        let gone = ch.deleted || !d.is_object() || ch.gone.is_some();
        let is_group = d.get("kind").and_then(Value::as_str) == Some("group")
            || (gone && groups.contains_key(&ch.id));
        if is_group {
            if ch.owner == me.id {
                continue; // the person's own groups
            }
            if gone {
                groups.remove(&ch.id);
                continue;
            }
            let name = Some(text(d, "name"))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Group".into());
            let whose = if ch.owner == HOUSEHOLD {
                GROUP.to_string()
            } else {
                me.name_of(&ch.owner)
            };
            let title = format!("{name} · {whose}");
            if let Some(g) = groups.get(&ch.id) {
                if g.title != title {
                    book.rename_group(&g.title, &title);
                }
            }
            groups.insert(
                ch.id.clone(),
                Mirror {
                    title,
                    owner: ch.owner.clone(),
                    name,
                    edit: me.can_edit(&ch.share, &ch.owner),
                },
            );
            continue;
        }
        let k = known.get(&ch.id).cloned();
        if ch.owner == me.id && k.is_none() {
            continue; // the person's own: the app's own sync
        }
        if gone {
            if let Some(k) = k {
                if !k.local.is_empty() {
                    book.delete(&k.local);
                }
                known.remove(&ch.id);
            }
            continue;
        }
        let parent = Some(text(d, "group")).filter(|g| !g.is_empty());
        let mut in_groups: Vec<String> = d
            .get("groupIds")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        in_groups.extend(parent.clone());
        let in_groups: Vec<(&String, &Mirror)> = in_groups
            .iter()
            .filter_map(|g| groups.get_key_value(g))
            .collect();
        let group = match in_groups.first() {
            Some((_, m)) => m.title.clone(),
            None if ch.owner == HOUSEHOLD
                || d.get("family").and_then(Value::as_bool) == Some(true) =>
            {
                GROUP.to_string()
            }
            None if ch.owner == me.id => Some(text(d, "groupName"))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| GROUP.into()),
            None => format!("{GROUP} · {}", me.name_of(&ch.owner)),
        };
        let first_group = in_groups.first().map(|(id, _)| (*id).clone());
        let existing_id = k
            .as_ref()
            .map(|k| k.local.clone())
            .filter(|l| !l.is_empty());
        let mut card = existing_id
            .as_deref()
            .and_then(|l| book.get(l))
            .unwrap_or_default();
        let had = existing_id.filter(|l| book.get(l).is_some());
        fill(&mut card, d, Some(&group));
        let Some(local) = book.put(had.as_deref(), &card) else {
            continue;
        };
        known.insert(
            ch.id.clone(),
            Known {
                local,
                rev: ch.rev,
                print: print(&card),
                edit: me.can_edit(&ch.share, &ch.owner),
                share: ch.share.clone(),
                owner: ch.owner.clone(),
                group: parent.or(first_group),
                data: d.to_string(),
            },
        );
    }
}

/// One round, both ways. `hello` is this round's hello answer, if the app asked already (it says whether the person
/// is an admin; else the last answer counts). Run it on a background thread, before the app's own sync.
pub fn sync(
    client: &Client,
    book: &dyn ContactBook,
    hello: Option<&Value>,
) -> Result<usize, SyncError> {
    let ledger = client.ledger();
    let me_id = client.person_id().ok_or_else(SyncError::not_joined)?;
    let admin = match hello
        .and_then(|h| h.get("you"))
        .and_then(|y| y.get("person"))
        .map(|p| p.get("admin").and_then(Value::as_bool) == Some(true))
    {
        Some(a) => {
            ledger
                .put(ADMIN, if a { "1" } else { "0" })
                .map_err(SyncError::store)?;
            a
        }
        None => ledger.get(ADMIN).ok().flatten().as_deref() == Some("1"),
    };
    let mut known = load_map(ledger);
    let mut groups = load_groups(ledger);

    // 1. up
    let (changes, after, again) = plan_up(&mut known, &groups, book);
    if again {
        ledger.remove(SINCE).map_err(SyncError::store)?;
    }
    let mut refused: Vec<Value> = Vec::new();
    if !changes.is_empty() {
        let answer = client.call_sync(
            "POST",
            "/api/v1/sync",
            Some(&json!({"lastWins": true, "changes": changes})),
        )?;
        let results = answer
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for ((a, r), ch) in after.into_iter().zip(results.iter()).zip(changes.iter()) {
            answered(&mut known, a, r);
            let id = text(ch, "id");
            if let Some(p) = RecordProblem::of(r, &id, CONTACTS, "") {
                refused.push(json!({"id": p.id, "code": p.code, "message": p.message}));
            }
        }
    }
    ledger
        .put(PROBLEMS, &Value::Array(refused).to_string())
        .map_err(SyncError::store)?;
    save_map(ledger, &known)?;

    // 2. down
    let people: BTreeMap<String, String> = client.people().into_iter().collect();
    let me = Me {
        id: &me_id,
        admin,
        people: &people,
    };
    let mut since: i64 = ledger
        .get(SINCE)
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut received = 0;
    for _ in 0..MAX_PAGES {
        let answer = client.call_sync(
            "GET",
            &format!("/api/v1/sync?c={CONTACTS}&since={since}&limit=1000"),
            None,
        )?;
        let list: Vec<Record> = answer
            .get("changes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| serde_json::from_value(c.clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        received += list.len();
        apply_down(&mut known, &mut groups, book, &me, &list);
        save_map(ledger, &known)?;
        save_groups(ledger, &groups)?;
        since = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
        ledger
            .put(SINCE, &since.to_string())
            .map_err(SyncError::store)?;
        if answer.get("more").and_then(Value::as_bool) != Some(true) {
            break;
        }
    }
    Ok(received)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Book(RefCell<BTreeMap<String, Card>>);

    impl ContactBook for Book {
        fn get(&self, local: &str) -> Option<Card> {
            self.0.borrow().get(local).cloned()
        }
        fn all(&self) -> Vec<(String, Card)> {
            self.0
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        }
        fn put(&self, local: Option<&str>, card: &Card) -> Option<String> {
            let id = local
                .map(str::to_string)
                .unwrap_or_else(|| (self.0.borrow().len() + 1).to_string());
            self.0.borrow_mut().insert(id.clone(), card.clone());
            Some(id)
        }
        fn delete(&self, local: &str) {
            self.0.borrow_mut().remove(local);
        }
        fn rename_group(&self, from: &str, to: &str) {
            for c in self.0.borrow_mut().values_mut() {
                for g in &mut c.groups {
                    if g == from {
                        *g = to.to_string();
                    }
                }
            }
        }
    }

    fn rec(id: &str, owner: &str, share: &str, rev: i64, data: Value) -> Record {
        serde_json::from_value(
            json!({"c": "contacts", "id": id, "rev": rev, "owner": owner, "share": share,
            "deleted": data.is_null(), "data": data}),
        )
        .unwrap()
    }

    #[test]
    fn print_is_javas_hash() {
        // "a\u0000b\u0000\u0000\u0000" in Java: 'a'*31^5 + 'b'*31^3, wrapped to an Int
        let c = Card {
            given: "a".into(),
            family: "b".into(),
            ..Card::default()
        };
        let want = (97i64 * 31i64.pow(5) + 98 * 31i64.pow(3)) as i32;
        assert_eq!(print(&c), want.to_string());
    }

    #[test]
    fn the_household_comes_into_family_and_view_only_goes_back() {
        let book = Book::default();
        let people: BTreeMap<String, String> =
            [("per_emily0001".to_string(), "Emily".to_string())].into();
        let me = Me {
            id: "per_me000001",
            admin: false,
            people: &people,
        };
        let mut known = BTreeMap::new();
        let mut groups = BTreeMap::new();
        apply_down(
            &mut known,
            &mut groups,
            &book,
            &me,
            &[
                rec(
                    "hh_1",
                    "household",
                    "household:view",
                    5,
                    json!({"name": {"given": "Nan", "family": "Smith"}, "phones": [{"number": "0400 111 222"}], "addresses": [{"street": "1 Main St"}]}),
                ),
                rec(
                    "g_1",
                    "per_emily0001",
                    "people:per_me000001=edit",
                    6,
                    json!({"kind": "group", "name": "Footy"}),
                ),
                rec(
                    "ct_2",
                    "per_emily0001",
                    "people:per_me000001=edit",
                    7,
                    json!({"name": "Coach Bob", "phones": ["0411"], "group": "g_1"}),
                ),
                rec("mine", "per_me000001", "private", 8, json!({"name": "Me"})),
            ],
        );
        let nan = book.get(&known["hh_1"].local).unwrap();
        assert_eq!(
            (nan.given.as_str(), nan.groups.clone()),
            ("Nan", vec!["Family".to_string()])
        );
        assert!(!known["hh_1"].edit);
        let bob = book.get(&known["ct_2"].local).unwrap();
        assert_eq!(bob.groups, vec!["Footy · Emily".to_string()]);
        assert_eq!((bob.given.as_str(), bob.family.as_str()), ("Coach", "Bob"));
        assert!(!known.contains_key("mine"));
        assert!(groups["g_1"].edit);

        // changed here: Nan's (view only) goes back; Bob's goes up on rev 7; a new one in Footy is added
        let mut n = nan.clone();
        n.notes = "changed".into();
        book.put(Some(known["hh_1"].local.as_str()), &n);
        let mut b = bob.clone();
        b.phones.push("0422".into());
        book.put(Some(known["ct_2"].local.as_str()), &b);
        book.put(
            None,
            &Card {
                given: "Kim".into(),
                groups: vec!["Footy · Emily".into()],
                ..Card::default()
            },
        );
        let (changes, after, again) = plan_up(&mut known, &groups, &book);
        assert!(again);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0]["id"], "ct_2");
        assert_eq!(changes[0]["base"], 7);
        assert_eq!(changes[0]["data"]["phones"][1]["number"], "0422");
        assert_eq!(changes[1]["data"]["group"], "g_1");
        assert_eq!(changes[1]["data"]["groupName"], "Footy");
        for (a, r) in after.into_iter().zip([
            json!({"ok": true, "rev": 9}),
            json!({"ok": true, "rev": 10}),
        ]) {
            answered(&mut known, a, &r);
        }
        assert_eq!(known["ct_2"].rev, 9);
        assert_eq!(known.len(), 3);
        // the household's copy keeps what this phone doesn't show
        let nan_back = known["hh_1"].clone();
        assert_eq!(nan_back.rev, 0);
        let up = data_of(
            &n,
            serde_json::from_str::<Value>(&nan_back.data).ok().as_ref(),
            true,
        );
        assert_eq!(up["addresses"][0]["street"], "1 Main St");
        assert_eq!(up["family"], true);

        // deleted on the server: gone here; deleted here (can edit): a delete goes up
        apply_down(
            &mut known,
            &mut groups,
            &book,
            &me,
            &[rec("hh_1", "household", "household:view", 11, Value::Null)],
        );
        assert!(!known.contains_key("hh_1"));
        book.delete(&known["ct_2"].local.clone());
        let (changes, _, _) = plan_up(&mut known, &groups, &book);
        assert_eq!(
            changes[0],
            json!({"c": "contacts", "id": "ct_2", "base": 9, "deleted": true})
        );
    }

    #[test]
    fn a_kotlin_map_comes_across_once() {
        let d = tempfile::tempdir().unwrap();
        let store = plenty_store::Store::open(d.path()).unwrap();
        let family: BTreeMap<String, Value> = [
            ("map".to_string(), json!(r#"{"hh_1":{"l":4,"r":5,"p":"12","e":false,"s":"household:view","o":"household","g":"","d":"{}"},"x":{"l":-1,"r":0,"p":"","e":true}}"#)),
            ("groups".to_string(), json!(r#"{"g_1":{"l":9,"t":"Footy · Emily","o":"per_emily0001","n":"Footy","e":true}}"#)),
            ("admin".to_string(), json!(true)),
        ]
        .into();
        let pull: BTreeMap<String, Value> = [(KOTLIN_PULL.to_string(), json!(1234))].into();
        assert_eq!(take_over(&store, &family, &pull).unwrap(), 2);
        assert_eq!(take_over(&store, &family, &pull).unwrap(), 0);
        let m = load_map(&store);
        assert_eq!(m["hh_1"].local, "4");
        assert_eq!(m["x"].local, "");
        assert_eq!(m["x"].owner, "household");
        assert_eq!(load_groups(&store)["g_1"].title, "Footy · Emily");
        assert_eq!(Ledger::get(&store, SINCE).unwrap().as_deref(), Some("1234"));
        assert_eq!(Ledger::get(&store, ADMIN).unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn edit_rights_as_the_kotlin() {
        assert!(can_edit("private", "per_me000001", "per_me000001"));
        assert!(can_edit("household", "household", "per_me000001"));
        assert!(!can_edit("household:view", "household", "per_me000001"));
        assert!(can_edit(
            "people:per_me000001=edit",
            "per_x00000001",
            "per_me000001"
        ));
        assert!(!can_edit(
            "people:per_me000001=view",
            "per_x00000001",
            "per_me000001"
        ));
    }
}
