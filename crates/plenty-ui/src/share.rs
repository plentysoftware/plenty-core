//! Who something is shared with, in words (the Kotlin `Sharing.label` and `canEdit`), on `plenty_model::share`
//! (which reads share strings exactly as the server does).
//!
//! ```
//! use plenty_ui::share::label;
//! let names = |id: &str| match id { "per_emily0001" => Some("Emily".to_string()), "per_dad000001" => Some("Dad".to_string()), _ => None };
//! assert_eq!(label(Some("private"), names), "Only you");
//! assert_eq!(label(Some("household:view;per_emily0001=edit"), names), "Everyone in the household can view, Emily can edit");
//! assert_eq!(label(Some("people:per_emily0001=edit,per_dad000001=view"), names), "Emily can edit, Dad can view");
//! ```

use plenty_model::share::{Kind, Right, Share};

use crate::words::{fill, word};

/// "Emily", "Emily and Dad", "Emily, Ann and Dad".
fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), word("plenty_share_and")),
    }
}

/// In words: "Only you", "Everyone in the household can view", "Emily can edit, Dad can view". `name` gives a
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
