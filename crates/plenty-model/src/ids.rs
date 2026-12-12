//! Record ids: their shape, and which ids a person may make (`plenty-connect/src/api.mjs`, POST /api/v1/sync and
//! `mayMakeId`; `vectors/ids/`). Ids that say whose they are can't be taken first by someone else:
//! `dev_xxxxxxxx.<…>` (that phone, or another phone of the same person), `per_xxxxxxxx.<…>` and `<app>-per_xxxxxxxx`
//! (that person), `household.<…>` (admins), `ha.`, `ha_` and `link_` (the server only). Any other id is anyone's.
//!
//! ```
//! use plenty_model::ids::{new_record_check, Maker, IdProblem};
//! let me = Maker { device_prefix: "dev_aaaaaaaa.", person: "per_aaaaaaaa", admin: false, own_device_prefixes: &[] };
//! assert_eq!(new_record_check("notes", "n_1", &me), Ok(()));
//! assert_eq!(new_record_check("notes", "household.n1", &me), Err(IdProblem::Taken));
//! ```

use crate::collections::{is_collection, is_collection_name};

/// Words that are never ids (they could change how a server's own objects behave).
pub const RESERVED_IDS: &[&str] = &["__proto__", "constructor", "prototype"];

/// The longest id.
pub const ID_MAX: usize = 128;

/// Why a new record's id can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdProblem {
    /// A collection this server doesn't have yet (a newer server's): the app tries again later.
    UnknownCollection,
    /// Not a collection name, or not an id at all.
    Bad,
    /// The id says it's someone else's (or the household's, or the server's).
    Taken,
}

impl IdProblem {
    /// The server's code for it.
    ///
    /// ```
    /// assert_eq!(plenty_model::ids::IdProblem::Taken.code(), "taken");
    /// ```
    pub fn code(self) -> &'static str {
        match self {
            IdProblem::UnknownCollection => "unknown-collection",
            IdProblem::Bad => "bad",
            IdProblem::Taken => "taken",
        }
    }
}

/// Who is making the record.
#[derive(Debug, Clone, Copy)]
pub struct Maker<'a> {
    /// The first 12 characters of the phone's id and a dot: `dev_xxxxxxxx.`.
    pub device_prefix: &'a str,
    /// The person's id: `per_xxxxxxxx`.
    pub person: &'a str,
    /// Whether they're an admin.
    pub admin: bool,
    /// The same prefixes for the person's other phones.
    pub own_device_prefixes: &'a [String],
}

/// Whether an id has the right shape: `^[A-Za-z0-9_.:-]{1,128}$`, and isn't a reserved word.
///
/// ```
/// assert!(plenty_model::ids::is_id("dev_aaaaaaaa.n1"));
/// assert!(!plenty_model::ids::is_id("a b"));
/// ```
pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= ID_MAX
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
        && !RESERVED_IDS.contains(&id)
}

fn is_tail(s: &str) -> bool {
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `dev_xxxxxxxx.` at the start of an id, if it has one.
fn device_part(id: &str) -> Option<&str> {
    let p = id.get(..13)?;
    (p.starts_with("dev_") && p.ends_with('.') && is_tail(p.get(4..12)?)).then_some(p)
}

/// `per_xxxxxxxx` at the start (`per_xxxxxxxx.…`) or the end (`<app>-per_xxxxxxxx`) of an id.
fn person_part(id: &str) -> Option<&str> {
    if let Some(p) = id.get(..13) {
        if p.starts_with("per_") && p.ends_with('.') && is_tail(p.get(4..12)?) {
            return p.get(..12);
        }
    }
    let (app, person) = id.rsplit_once("-per_")?;
    let mut a = app.bytes();
    let app_ok = matches!(a.next(), Some(c) if c.is_ascii_lowercase())
        && app.len() <= 31
        && a.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    (app_ok && is_tail(person))
        .then(|| id.get(id.len() - 12..))
        .flatten()
}

/// Whether this person may make a record under `id` in `collection` (the server's `mayMakeId`).
///
/// ```
/// use plenty_model::ids::{may_make_id, Maker};
/// let me = Maker { device_prefix: "dev_aaaaaaaa.", person: "per_aaaaaaaa", admin: true, own_device_prefixes: &[] };
/// assert!(may_make_id("household.list", "todo", &me));
/// assert!(!may_make_id("ha.light", "notes", &me));
/// ```
pub fn may_make_id(id: &str, collection: &str, maker: &Maker<'_>) -> bool {
    if RESERVED_IDS.contains(&id) {
        return false;
    }
    if collection == "weather" {
        // Weather's two records are "<your person id>.places" and ".settings"
        return match id.split_once('.') {
            Some((person, "places" | "settings")) => {
                person == maker.person
                    && person.starts_with("per_")
                    && person.get(4..).is_some_and(is_tail)
            }
            _ => false,
        };
    }
    if collection == "mailsettings" && device_part(id).is_none() {
        return false;
    }
    if id.starts_with("ha.") || id.starts_with("ha_") || id.starts_with("link_") {
        return false;
    }
    if id.starts_with("household.") {
        return maker.admin;
    }
    if let Some(d) = device_part(id) {
        return d == maker.device_prefix || maker.own_device_prefixes.iter().any(|p| p == d);
    }
    if let Some(p) = person_part(id) {
        return p == maker.person;
    }
    true
}

/// The checks a new record's collection and id go through, in the server's order: the collection's name, its
/// shape, then whose the id may be. (Budget keeps its records per person and has rules of its own.)
///
/// ```
/// use plenty_model::ids::{new_record_check, Maker, IdProblem};
/// let me = Maker { device_prefix: "dev_aaaaaaaa.", person: "per_aaaaaaaa", admin: false, own_device_prefixes: &[] };
/// assert_eq!(new_record_check("zzz", "z1", &me), Err(IdProblem::UnknownCollection));
/// assert_eq!(new_record_check("notes", "__proto__", &me), Err(IdProblem::Bad));
/// ```
pub fn new_record_check(collection: &str, id: &str, maker: &Maker<'_>) -> Result<(), IdProblem> {
    if !is_collection(collection) && is_collection_name(collection) {
        return Err(IdProblem::UnknownCollection);
    }
    if !is_collection(collection) || !is_id(id) {
        return Err(IdProblem::Bad);
    }
    if !may_make_id(id, collection, maker) {
        return Err(IdProblem::Taken);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn every_id_vector_from_a_real_server() {
        let v = load("ids", Writer::Node).unwrap().json;
        // made-up ids in the real form: the admin's and bob's phones and persons
        let people = [
            ("admin", "a", "dev_aaaaaaaa.", "per_aaaaaaaa"),
            ("bob", "b", "dev_bbbbbbbb.", "per_bbbbbbbb"),
        ];
        let mut n = 0;
        for row in v["rows"].as_array().unwrap() {
            let who = row["who"].as_str().unwrap();
            let me = people.iter().find(|p| p.0 == who).unwrap();
            let other = people.iter().find(|p| p.0 != who).unwrap();
            let id = row["id_form"]
                .as_str()
                .unwrap()
                .replace("{who}", me.1)
                .replace("{own phone}", me.2.trim_end_matches('.'))
                .replace("{other phone}", other.2.trim_end_matches('.'))
                .replace("{me}", me.3)
                .replace("{other person}", other.3);
            let maker = Maker {
                device_prefix: me.2,
                person: me.3,
                admin: who == "admin",
                own_device_prefixes: &[],
            };
            let got = new_record_check(row["c"].as_str().unwrap(), &id, &maker);
            let want = if row["ok"].as_bool().unwrap() {
                None
            } else {
                row["error"].as_str()
            };
            assert_eq!(
                got.err().map(IdProblem::code),
                want,
                "{who} {} {id}",
                row["c"]
            );
            n += 1;
        }
        assert_eq!(n, v["rows"].as_array().unwrap().len());
    }
}
