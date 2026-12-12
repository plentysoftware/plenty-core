//! Who can see a record (`plenty-connect/src/store.mjs` `canSee`; `vectors/rights/`): its owner; for the household's
//! own records, every admin; and anyone its share gives a right.
//!
//! ```
//! use plenty_model::rights::can_see;
//! assert!(can_see("per_aaaaaaaa", true, "household", "private"));
//! assert!(!can_see("per_bbbbbbbb", false, "per_aaaaaaaa", "private"));
//! ```

use crate::share::Share;

/// The owner of the household's own records.
pub const HOUSEHOLD: &str = "household";

/// Whether `person` (an admin or not) owns a record with this owner.
///
/// ```
/// assert!(plenty_model::rights::owns("per_aaaaaaaa", true, "household"));
/// ```
pub fn owns(person: &str, admin: bool, owner: &str) -> bool {
    owner == person || (owner == HOUSEHOLD && admin)
}

/// Whether `person` can see a record with this owner and share.
///
/// ```
/// assert!(plenty_model::rights::can_see("per_bbbbbbbb", false, "per_aaaaaaaa", "household:view"));
/// ```
pub fn can_see(person: &str, admin: bool, owner: &str, share: &str) -> bool {
    owns(person, admin, owner) || Share::parse(Some(share)).right_of(person).is_some()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn every_rights_vector_from_the_real_store() {
        let v = load("rights", Writer::Node).unwrap().json;
        let id = |name: &str| match name {
            "admin" => "per_admin001",
            "bob" => "per_bob00001",
            "carol" => "per_carol001",
            "household" => HOUSEHOLD,
            _ => "per_nobody01",
        };
        for row in v["rows"].as_array().unwrap() {
            let who = row["who"].as_str().unwrap();
            let share = row["share"]
                .as_str()
                .unwrap()
                .replace("{bob}", id("bob"))
                .replace("{carol}", id("carol"));
            let got = can_see(
                id(who),
                who == "admin",
                id(row["owner"].as_str().unwrap()),
                &share,
            );
            assert_eq!(
                got,
                row["can_see"].as_bool().unwrap(),
                "{who} / {} / {share}",
                row["owner"]
            );
        }
    }
}
