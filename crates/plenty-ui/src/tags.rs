//! Tags, for any app that keeps them (Plenty Bookmarks handover §12.1 #4; Notes, Recipes and Warranty can use them):
//! the tag picker's suggestions as you type and its "Add 'cooking'", and the words a screen reader says for a chip.
//! The screens are `TagPicker` and `TagChips` in `plenty.slint`. Case and accents don't make a new tag.

use crate::words::fill;

/// The longest a tag may be.
pub const TAG_MAX: usize = 60;

/// Lower case with the common accents taken off, for matching ("Café" matches "cafe").
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let r = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' | 'ń' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        };
        out.push(r);
    }
    out
}

/// Tags trimmed (a leading `#` dropped), cut to [`TAG_MAX`], empty ones dropped, each once.
pub fn tidy(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t: String = t
            .trim()
            .trim_start_matches('#')
            .trim()
            .chars()
            .take(TAG_MAX)
            .collect();
        if !t.is_empty() && !out.iter().any(|o| fold(o) == fold(&t)) {
            out.push(t);
        }
    }
    out
}

/// What the tag picker offers for what's typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Suggestions {
    /// Tags to tap: those starting with what's typed first, then those containing it; none already chosen.
    pub tags: Vec<String>,
    /// "Add 'cooking'" when nothing the same exists yet (`None` otherwise).
    pub add: Option<String>,
}

/// Suggestions for `typed` from every tag there is (by name, with counts), leaving out those `chosen`.
///
/// ```
/// let all = vec![("cooking".to_string(), 3), ("slow cooker".to_string(), 1)];
/// let s = plenty_ui::tags::suggest(&all, "coo", &[], 8);
/// assert_eq!(s.tags, vec!["cooking", "slow cooker"]);
/// assert_eq!(s.add.as_deref(), Some("Add ‘coo’"));
/// ```
pub fn suggest(
    all: &[(String, usize)],
    typed: &str,
    chosen: &[String],
    at_most: usize,
) -> Suggestions {
    let t = fold(typed.trim());
    let free = |n: &String| !chosen.iter().any(|c| fold(c) == fold(n));
    let mut starts = Vec::new();
    let mut has = Vec::new();
    for (n, _) in all {
        if !free(n) {
            continue;
        }
        let f = fold(n);
        if t.is_empty() || f.starts_with(&t) {
            starts.push(n.clone());
        } else if f.contains(&t) {
            has.push(n.clone());
        }
    }
    starts.extend(has);
    starts.truncate(at_most);
    let exists = all.iter().any(|(n, _)| fold(n) == t) || chosen.iter().any(|c| fold(c) == t);
    let shown: String = typed.trim().chars().take(TAG_MAX).collect();
    Suggestions {
        tags: starts,
        add: (!t.is_empty() && !exists).then(|| fill("plenty_core_add_tag", &[&shown])),
    }
}

/// What a screen reader says for a chip: "Tag cooking", or "Remove tag cooking" where tapping takes it off.
pub fn spoken(tag: &str, removes: bool) -> String {
    fill(
        if removes {
            "plenty_core_remove_tag"
        } else {
            "plenty_core_tag_named"
        },
        &[tag],
    )
}

/// Lays chips into lines that fit `width` logical px (TagChips draws them; Slint has no wrapping row): each line's
/// tags and the index of its first tag. `font` is the chip's text size in px; `extra` what each chip adds around its
/// words (padding, the tag icon, the ✕). Widths are estimated from the words, a little generously.
///
/// ```
/// let rows = plenty_ui::tags::pack(&["cooking".into(), "pans".into(), "slow cooker".into()], 200.0, 15.0, 54.0);
/// assert_eq!(rows[0].1, 0);
/// assert!(rows.iter().map(|r| r.0.len()).sum::<usize>() == 3);
/// ```
pub fn pack(tags: &[String], width: f32, font: f32, extra: f32) -> Vec<(Vec<String>, usize)> {
    let gap = 8.0;
    let mut out: Vec<(Vec<String>, usize)> = Vec::new();
    let mut used = 0.0_f32;
    for (i, t) in tags.iter().enumerate() {
        let w = t.chars().count() as f32 * font * 0.58 + extra;
        match out.last_mut() {
            Some((line, _)) if used + gap + w <= width => {
                line.push(t.clone());
                used += gap + w;
            }
            _ => {
                out.push((vec![t.clone()], i));
                used = w;
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn suggesting() {
        let all = vec![
            ("cooking".to_string(), 3),
            ("slow cooker".to_string(), 1),
            ("café".to_string(), 1),
        ];
        let s = suggest(&all, "Cooking", &[], 5);
        assert_eq!(s.tags, vec!["cooking"]);
        assert_eq!(s.add, None);
        assert_eq!(suggest(&all, "cafe", &[], 5).tags, vec!["café"]);
        assert_eq!(suggest(&all, "", &["cooking".into()], 5).tags.len(), 2);
        assert_eq!(suggest(&all, "", &[], 1).tags.len(), 1);
        assert_eq!(suggest(&all, "  ", &[], 5).add, None);
    }

    #[test]
    fn packing() {
        let tags: Vec<String> = ["zigbee", "home-assistant", "smart-home"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rows = pack(&tags, 330.0, 15.0, 54.0);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].1, 2);
        assert_eq!(
            pack(&tags, 10.0, 15.0, 54.0).len(),
            3,
            "one a line when nothing fits"
        );
        assert!(pack(&[], 300.0, 15.0, 54.0).is_empty());
    }

    #[test]
    fn tidying_and_words() {
        let t = tidy(&[
            " #cooking ".into(),
            "Cooking".into(),
            String::new(),
            "x".repeat(80),
        ]);
        assert_eq!(t.len(), 2);
        assert_eq!(t[1].chars().count(), TAG_MAX);
        assert_eq!(spoken("pans", false), "Tag pans");
        assert_eq!(spoken("pans", true), "Remove tag pans");
    }
}
