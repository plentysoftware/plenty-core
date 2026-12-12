//! Who something is shared with, in words (the Kotlin `Sharing.label` and `canEdit`), on `plenty_model::share`
//! (which reads share strings exactly as the server does).
//!
//! ```
//! use plenty_ui::share::label;
//! let names = |id: &str| match id { "per_sarah0001" => Some("Sarah".to_string()), "per_dad000001" => Some("Dad".to_string()), _ => None };
//! assert_eq!(label(Some("private"), names), "Only you");
//! assert_eq!(label(Some("household:view;per_sarah0001=edit"), names), "Everyone in the household can view, Sarah can edit");
//! assert_eq!(label(Some("people:per_sarah0001=edit,per_dad000001=view"), names), "Sarah can edit, Dad can view");
//! ```

use plenty_model::share::{Kind, Right, Share};

use crate::words::{fill, word};

/// "Sarah", "Sarah and Dad", "Sarah, Ann and Dad".
fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), word("plenty_share_and")),
    }
}

/// In words: "Only you", "Everyone in the household can view", "Sarah can edit, Dad can view". `name` gives a
/// person's name from their id (someone the phone hasn't heard of is "someone").
pub fn label(share: Option<&str>, name: impl Fn(&str) -> Option<String>) -> String {
    let s = Share::parse(share);
    let who = |id: &str| name(id).unwrap_or_else(|| word("plenty_share_someone").to_string());
    match s.kind {
        Kind::Private => word("plenty_share_only_you").to_string(),
        Kind::Household => {
            let everyone = if s.view { Right::View } else { Right::Edit };
            let base = word(if everyone == Right::Edit {
                "plenty_share_everyone_edit"
            } else {
                "plenty_share_everyone_view"
            })
            .to_string();
            let ex: Vec<String> = s
                .people
                .iter()
                .filter(|(_, r)| *r != everyone)
                .map(|(p, _)| who(p))
                .collect();
            if ex.is_empty() {
                base
            } else {
                let key = if everyone == Right::Edit {
                    "plenty_share_but_view"
                } else {
                    "plenty_share_but_edit"
                };
                format!("{base}, {}", fill(key, &[&names(&ex)]))
            }
        }
        Kind::People => {
            let edit: Vec<String> = s
                .people
                .iter()
                .filter(|(_, r)| *r == Right::Edit)
                .map(|(p, _)| who(p))
                .collect();
            let view: Vec<String> = s
                .people
                .iter()
                .filter(|(_, r)| *r == Right::View)
                .map(|(p, _)| who(p))
                .collect();
            let mut parts = Vec::new();
            if !edit.is_empty() {
                parts.push(fill("plenty_share_can_edit_n", &[&names(&edit)]));
            }
            if !view.is_empty() {
                parts.push(fill("plenty_share_can_view_n", &[&names(&view)]));
            }
            parts.join(", ")
        }
    }
}

/// Can `me` change something `owner` owns, shared this way? Owners always can (an empty owner: the household's).
pub fn can_edit(share: Option<&str>, owner: Option<&str>, me: Option<&str>) -> bool {
    match owner {
        None | Some("") => true,
        Some(o) if Some(o) == me => true,
        Some(_) => me.is_some_and(|m| Share::parse(share).right_of(m) == Some(Right::Edit)),
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn words_as_the_kotlin() {
        let none = |_: &str| None;
        assert_eq!(label(None, none), "Only you");
        assert_eq!(
            label(Some("household"), none),
            "Everyone in the household can edit"
        );
        assert_eq!(
            label(
                Some("household;per_a00000001=view,per_b00000001=view"),
                none
            ),
            "Everyone in the household can edit, someone and someone can only view"
        );
        let n = |id: &str| {
            Some(
                id.trim_start_matches("per_")
                    .trim_end_matches('0')
                    .to_string(),
            )
        };
        assert_eq!(
            label(
                Some("people:per_ann000=view,per_bob000=view,per_cat000=view"),
                n
            ),
            "ann, bob and cat can view"
        );
    }

    #[test]
    fn who_can_edit() {
        assert!(can_edit(
            Some("private"),
            Some("per_me0000001"),
            Some("per_me0000001")
        ));
        assert!(can_edit(Some("private"), None, Some("per_x00000001")));
        assert!(!can_edit(
            Some("household:view"),
            Some("per_me0000001"),
            Some("per_x00000001")
        ));
        assert!(can_edit(
            Some("household:view;per_x00000001=edit"),
            Some("per_me0000001"),
            Some("per_x00000001")
        ));
        assert!(!can_edit(Some("household"), Some("per_me0000001"), None));
    }
}

/// Where something is kept (the Kotlin `ShareSheet.Place`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On your account: backed up and on your other phones; only you.
    Account,
    /// On your account, shared with everyone or the people you pick.
    Family,
    /// This phone only: not backed up or synced. Not recommended.
    Device,
}

/// One place to choose, as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceRow {
    /// Which place.
    pub place: Place,
    /// Its name.
    pub title: String,
    /// What it means.
    pub info: String,
    /// Chosen now.
    pub on: bool,
    /// A warning (this phone only).
    pub warn: bool,
}

/// One person (or Everyone) with their right, as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRow {
    /// Their name ("Everyone in the household" first).
    pub name: String,
    /// The line under it (Everyone's only).
    pub sub: String,
    /// 0 off, 1 view, 2 edit.
    pub right: i32,
    /// Off may be chosen (not for a person while Everyone is on).
    pub allow_off: bool,
}

/// "Where it's kept and who sees it" (the Kotlin `ShareSheet`): the person's choices while it's open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// The place chosen.
    pub place: Place,
    /// Everyone's right, or none (just some people).
    pub everyone: Option<Right>,
    /// Each person on the server (not you): id, name, and their own right (none: as Everyone, or not shared).
    pub people: Vec<(String, String, Option<Right>)>,
    /// This app is on Plenty Connect.
    pub joined: bool,
    /// "This phone only" is offered (new things, and things already only here).
    pub allow_device: bool,
    /// "Shared with family" is offered.
    pub allow_share: bool,
}

fn code(r: Option<Right>) -> i32 {
    match r {
        None => 0,
        Some(Right::View) => 1,
        Some(Right::Edit) => 2,
    }
}

impl Sheet {
    /// Opens on `share` and `place`, with the people on the server (id, name; not you).
    pub fn new(
        share: Option<&str>,
        place: Place,
        people: &[(String, String)],
        joined: bool,
        allow_device: bool,
        allow_share: bool,
    ) -> Sheet {
        let s = Share::parse(share);
        let everyone =
            (s.kind == Kind::Household).then_some(if s.view { Right::View } else { Right::Edit });
        let people = people
            .iter()
            .map(|(id, name)| {
                let r = s.people.iter().find(|(p, _)| p == id).map(|(_, r)| *r);
                (id.clone(), name.clone(), r)
            })
            .collect();
        let place = if !allow_share && place == Place::Family {
            Place::Account
        } else {
            place
        };
        Sheet {
            place,
            everyone,
            people,
            joined,
            allow_device,
            allow_share,
        }
    }

    /// Chooses a place.
    pub fn set_place(&mut self, place: Place) {
        self.place = place;
    }

    /// Row `row` of [`Sheet::people_rows`] (0 is Everyone) set to `right` (0 off, 1 view, 2 edit).
    pub fn set_right(&mut self, row: usize, right: i32) {
        let r = match right {
            1 => Some(Right::View),
            2 => Some(Right::Edit),
            _ => None,
        };
        if row == 0 {
            self.everyone = r;
            return;
        }
        let everyone = self.everyone;
        if let Some(p) = self.people.get_mut(row - 1) {
            // with Everyone on, a person is only raised or lowered between view and edit
            p.2 = if everyone.is_some() && r == everyone {
                None
            } else {
                r
            };
        }
    }

    /// The places offered.
    pub fn place_rows(&self) -> Vec<PlaceRow> {
        let mut rows = vec![(
            Place::Account,
            "plenty_place_account",
            if self.joined {
                "plenty_place_account_info"
            } else {
                "plenty_place_account_not_joined"
            },
        )];
        if self.allow_share {
            rows.push((
                Place::Family,
                "plenty_place_family",
                "plenty_place_family_info",
            ));
        }
        if self.allow_device {
            rows.push((
                Place::Device,
                "plenty_place_device",
                "plenty_place_device_info",
            ));
        }
        rows.into_iter()
            .map(|(p, t, i)| PlaceRow {
                place: p,
                title: word(t).to_string(),
                info: word(i).to_string(),
                on: p == self.place,
                warn: p == Place::Device,
            })
            .collect()
    }

    /// Under "Shared with family" when there's nobody to pick: join first, or nobody else on the server yet.
    pub fn family_note(&self) -> Option<String> {
        (self.place == Place::Family && self.people.is_empty()).then(|| {
            word(if self.joined {
                "plenty_share_no_people"
            } else {
                "plenty_share_join_first"
            })
            .to_string()
        })
    }

    /// Everyone, then each person, with the right shown (a person without their own shows Everyone's).
    pub fn people_rows(&self) -> Vec<PersonRow> {
        if self.place != Place::Family || self.people.is_empty() {
            return Vec::new();
        }
        let mut rows = vec![PersonRow {
            name: word("plenty_share_everyone").to_string(),
            sub: word("plenty_share_everyone_info").to_string(),
            right: code(self.everyone),
            allow_off: true,
        }];
        rows.extend(self.people.iter().map(|(_, name, r)| PersonRow {
            name: name.clone(),
            sub: String::new(),
            right: code(r.or(self.everyone)),
            allow_off: self.everyone.is_none(),
        }));
        rows
    }

    /// Done: the share string (`private` for your account and this phone) and the place. Family with nobody picked
    /// is just yours.
    pub fn result(&self) -> (String, Place) {
        if self.place != Place::Family {
            return ("private".into(), self.place);
        }
        let s = match self.everyone {
            Some(ev) => Share {
                kind: Kind::Household,
                view: ev == Right::View,
                people: self
                    .people
                    .iter()
                    .filter_map(|(id, _, r)| r.filter(|r| *r != ev).map(|r| (id.clone(), r)))
                    .collect(),
            },
            None => {
                let people: Vec<(String, Right)> = self
                    .people
                    .iter()
                    .filter_map(|(id, _, r)| r.map(|r| (id.clone(), r)))
                    .collect();
                Share {
                    kind: Kind::People,
                    view: !people.is_empty() && people.iter().all(|(_, r)| *r == Right::View),
                    people,
                }
            }
        };
        let out = s.format();
        let place = if out == "private" {
            Place::Account
        } else {
            Place::Family
        };
        (out, place)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod sheet_tests {
    use super::*;

    fn people() -> Vec<(String, String)> {
        vec![
            ("per_sarah0001".into(), "Sarah".into()),
            ("per_dad000001".into(), "Dad".into()),
        ]
    }

    #[test]
    fn opens_on_the_share_and_gives_it_back_unchanged() {
        for s in [
            "household",
            "household:view;per_sarah0001=edit",
            "people:per_sarah0001=edit,per_dad000001=view",
        ] {
            let sheet = Sheet::new(Some(s), Place::Family, &people(), true, false, true);
            assert_eq!(sheet.result(), (s.to_string(), Place::Family), "{s}");
        }
    }

    #[test]
    fn choosing_as_the_kotlin() {
        let mut sh = Sheet::new(Some("private"), Place::Account, &people(), true, true, true);
        assert_eq!(sh.place_rows().len(), 3);
        sh.set_place(Place::Family);
        // nobody picked: it's just yours
        assert_eq!(sh.result(), ("private".to_string(), Place::Account));
        sh.set_right(1, 2);
        assert_eq!(sh.result().0, "people:per_sarah0001=edit");
        // everyone can view; Sarah keeps edit; Dad set to view (as everyone) has no right of his own
        sh.set_right(0, 1);
        sh.set_right(2, 1);
        assert_eq!(sh.result().0, "household:view;per_sarah0001=edit");
        let rows = sh.people_rows();
        assert_eq!(
            (rows[1].right, rows[2].right, rows[2].allow_off),
            (2, 1, false)
        );
        sh.set_place(Place::Device);
        assert_eq!(sh.result(), ("private".to_string(), Place::Device));
    }

    #[test]
    fn nobody_to_pick() {
        let mut sh = Sheet::new(None, Place::Family, &[], false, true, true);
        assert!(sh.family_note().unwrap().contains("Join Plenty Connect"));
        sh.joined = true;
        assert!(sh.family_note().unwrap().contains("nobody else"));
        assert!(sh.people_rows().is_empty());
        // sharing not offered: family isn't a choice
        let sh = Sheet::new(
            Some("household"),
            Place::Family,
            &people(),
            true,
            false,
            false,
        );
        assert_eq!(sh.place, Place::Account);
        assert_eq!(sh.place_rows().len(), 1);
    }
}
