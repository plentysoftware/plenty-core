//! A sync clash as the person sees it (Plenty Core 0.35.0, K8; design page 38 `.clash`; [`plenty_sync::clash`]):
//! the two versions side by side for `ClashCompare`, each field that differs marked, Keep mine or Keep theirs for the
//! chosen one and Keep both, and its line under Waiting for you ("Nan · contact: 2 versions, choose one").
//!
//! ```
//! use plenty_sync::clash::Clash;
//! use serde_json::json;
//! let c = Clash {
//!     c: "contacts".into(),
//!     id: "dev_abcdefgh.nan".into(),
//!     mine: json!({ "name": "Nan", "mobile": "0400 000 001" }),
//!     theirs: json!({ "name": "Nan", "mobile": "0400 000 002" }),
//!     at: 0,
//! };
//! let labels = |k: &str| if k == "mobile" { "Mobile".to_string() } else { String::new() };
//! let (mine, theirs) = plenty_ui::clash::sides(&c, "9:58 am", "10:12 am", &labels);
//! assert_eq!(mine.lines.len(), 1, "the name has no label here, so it isn't shown");
//! assert!(mine.lines[0].changed && theirs.lines[0].value == "0400 000 002");
//! assert_eq!(plenty_ui::clash::keep_label(0), "Keep mine");
//! ```

use plenty_sync::clash::Clash;
use serde_json::Value;

use crate::words::{fill, word};

/// One field of a version, as `ClashLine` draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The field's label ("Mobile").
    pub label: String,
    /// Its value as words.
    pub value: String,
    /// Whether the other version's differs.
    pub changed: bool,
}

/// One version, as `ClashSide` draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    /// Whose and when ("This phone · 9:58 am").
    pub who: String,
    /// Its fields.
    pub lines: Vec<Line>,
}

/// A field's value as words: text as it is, numbers and yes or no plainly, lists joined with commas; an empty
/// string for nothing.
pub fn value_words(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => word(if *b {
            "plenty_core_clash_yes"
        } else {
            "plenty_core_clash_no"
        })
        .to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| value_words(Some(x)))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Some(other) => other.to_string(),
    }
}

/// The two versions side by side: every field the app gives a label (`label` "" leaves it out: ids and inner
/// fields), the changed ones marked, in the order this phone's version has them. `mine_when` and `theirs_when` say
/// when each changed ("9:58 am"; "" for not known).
pub fn sides(
    clash: &Clash,
    mine_when: &str,
    theirs_when: &str,
    label: &dyn Fn(&str) -> String,
) -> (Side, Side) {
    let changed = clash.differences();
    let mut keys: Vec<String> = Vec::new();
    for v in [&clash.mine, &clash.theirs] {
        if let Some(o) = v.as_object() {
            for k in o.keys() {
                if !keys.contains(k) {
                    keys.push(k.clone());
                }
            }
        }
    }
    let side = |v: &Value, who: &str, when: &str| Side {
        who: if when.is_empty() {
            who.to_string()
        } else {
            fill("plenty_core_clash_who", &[who, when])
        },
        lines: keys
            .iter()
            .filter_map(|k| {
                let l = label(k);
                (!l.is_empty()).then(|| Line {
                    label: l,
                    value: value_words(v.get(k)),
                    changed: changed.contains(k),
                })
            })
            .collect(),
    };
    (
        side(&clash.mine, word("plenty_core_clash_mine_who"), mine_when),
        side(
            &clash.theirs,
            word("plenty_core_clash_theirs_who"),
            theirs_when,
        ),
    )
}

/// The words for keeping the chosen version: 0 is this phone's (Keep mine), 1 the other (Keep theirs).
pub fn keep_label(chosen: i32) -> &'static str {
    word(if chosen == 1 {
        "plenty_core_clash_keep_theirs"
    } else {
        "plenty_core_clash_keep_mine"
    })
}

/// The clash's line under Waiting for you: what it is ("Nan · contact"), then "2 versions, choose one".
pub fn waiting_line(name: &str, kind: &str) -> (String, String) {
    let title = if kind.is_empty() {
        name.to_string()
    } else {
        format!("{name} · {kind}")
    };
    (title, word("plenty_core_clash_waiting").to_string())
}

/// What happened, over the two versions ("Nan's contact was changed on two phones while one was offline.").
pub fn explain(name: &str, kind: &str) -> String {
    fill("plenty_core_clash_explain", &[name, kind])
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::json;

    fn clash() -> Clash {
        Clash {
            c: "contacts".into(),
            id: "nan".into(),
            mine: json!({ "name": "Nan", "mobile": "0400 000 001", "id": "x" }),
            theirs: json!({ "name": "Nan", "mobile": "0400 000 002", "address": "4 Example St", "id": "x" }),
            at: 0,
        }
    }

    fn labels(k: &str) -> String {
        match k {
            "name" => "Name".into(),
            "mobile" => "Mobile".into(),
            "address" => "Address".into(),
            _ => String::new(),
        }
    }

    #[test]
    fn both_sides_have_the_same_fields_and_the_changes_marked() {
        let (mine, theirs) = sides(&clash(), "9:58 am", "10:12 am", &labels);
        let names = |s: &Side| s.lines.iter().map(|l| l.label.clone()).collect::<Vec<_>>();
        assert_eq!(names(&mine), vec!["Name", "Mobile", "Address"]);
        assert_eq!(names(&mine), names(&theirs));
        let marked = |s: &Side| s.lines.iter().map(|l| l.changed).collect::<Vec<_>>();
        assert_eq!(marked(&mine), vec![false, true, true]);
        assert_eq!(mine.lines[2].value, "", "an address only theirs has");
        assert_eq!(theirs.lines[2].value, "4 Example St");
        assert_eq!(mine.who, "This phone · 9:58 am");
        assert_eq!(theirs.who, "The other phone · 10:12 am");
    }

    #[test]
    fn the_words() {
        assert_eq!(keep_label(0), "Keep mine");
        assert_eq!(keep_label(1), "Keep theirs");
        assert_eq!(
            explain("Nan", "contact"),
            "Nan's contact was changed on two phones while one was offline."
        );
        assert_eq!(
            waiting_line("Nan", "contact"),
            (
                "Nan · contact".to_string(),
                "2 versions, choose one".to_string()
            )
        );
        assert_eq!(value_words(Some(&json!(["a", "b"]))), "a, b");
        assert_eq!(value_words(Some(&json!(3))), "3");
    }
}
