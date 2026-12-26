//! Every shared word, exactly as the Kotlin apps say it: the Kotlin shared code's strings, carried in `words/en.json`
//! (written by `tools/words/extract.mjs`, never by hand; a test checks it's still the Kotlin's). Apps add only their
//! own words.
//!
//! ```
//! use plenty_ui::words::{word, fill};
//! assert_eq!(word("plenty_bold"), "Bold text");
//! assert_eq!(fill("plenty_device_default_value", &["Australia"]), "As the phone: Australia");
//! ```

use std::collections::BTreeMap;
use std::sync::OnceLock;

const EN: &str = include_str!("../words/en.json");
/// Words newer than the Kotlin (the Standard 2.4.0 and later, design handovers), written by hand.
const CORE: &str = include_str!("../words/core.json");

fn all() -> &'static BTreeMap<String, String> {
    static W: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    W.get_or_init(|| {
        let mut all = read(EN);
        // the newer words add; a Kotlin word is replaced only by a family decision in core.json's "replaces"
        // (Standard 3.1.0 §7: "device" in pairing, Transfer and sending), so en.json stays exactly the Kotlin's
        for (k, v) in read(CORE) {
            all.entry(k).or_insert(v);
        }
        for (k, v) in read_key(CORE, "replaces") {
            all.insert(k, v);
        }
        all
    })
}

fn read(text: &str) -> BTreeMap<String, String> {
    read_key(text, "words")
}

fn read_key(text: &str, key: &str) -> BTreeMap<String, String> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| {
            v.get(key).and_then(|w| w.as_object()).map(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// A shared word by its name. A name that isn't there gives the name itself, so a gap shows (and a test catches it).
pub fn word(name: &str) -> &str {
    all().get(name).map(String::as_str).unwrap_or(name)
}

/// Whether a shared word exists.
pub fn has(name: &str) -> bool {
    all().contains_key(name)
}

/// A shared word with its blanks (`%1$s`, `%2$d`, `%s`, `%d`) filled in order.
pub fn fill(name: &str, args: &[&str]) -> String {
    let w = word(name);
    let mut out = String::with_capacity(w.len());
    let mut next = 0usize;
    let mut chars = w.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut spec = String::new();
        while let Some(&d) = chars.peek() {
            if d.is_ascii_digit() || d == '$' || d == '.' {
                spec.push(d);
                chars.next();
            } else {
                break;
            }
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('s' | 'd' | 'f') => {
                let i = spec
                    .split('$')
                    .next()
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|_| spec.contains('$'))
                    .map(|n| n.saturating_sub(1))
                    .unwrap_or_else(|| {
                        let i = next;
                        next += 1;
                        i
                    });
                out.push_str(args.get(i).copied().unwrap_or(""));
            }
            Some(other) => {
                out.push('%');
                out.push_str(&spec);
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// The longest last two words (in letters, the space between them included) that [`no_lone_word`] keeps together:
/// longer than that, joining them could make a short line wider than a narrow phone at the largest text. 20 since
/// Plenty Core 0.34.8's Screens round: at 16 "Keep screenshots blocked" left "blocked" alone on a small phone at
/// large text, where "screenshots blocked" still fits one line.
pub const MOST_KEPT: usize = 20;

/// No single word alone on a line (Plenty Core 0.34.8; Declan's feedback 23, the Standard 5.0.0 §0c B12): the space
/// before the last word becomes a no-break space, so a title, button or line that wraps carries at least two words
/// onto its last line ("Bring in from / another app", never "Bring in from another / app"). Only for words of three
/// or more whose last two are short ([`MOST_KEPT`]); one or two words, and text over several lines, are left as they
/// are. A screen reader reads it as before. Core's dialogs, menus and notices use it; an app uses it for its own
/// titles, buttons and short lines set from Rust (Screens' lone-word check, `tools/layout_rules.py`, finds the rest).
///
/// ```
/// use plenty_ui::words::no_lone_word;
/// assert_eq!(no_lone_word("Bring in from another app"), "Bring in from another\u{a0}app");
/// assert_eq!(no_lone_word("Turn screenshots on"), "Turn screenshots\u{a0}on");
/// assert_eq!(no_lone_word("Cancel"), "Cancel");
/// assert_eq!(no_lone_word("Keep blocked"), "Keep blocked", "two words stay free to wrap");
/// ```
pub fn no_lone_word(text: &str) -> String {
    let trimmed = text.trim_end();
    if trimmed.contains('\n') || trimmed.matches(' ').count() < 2 {
        return text.to_string();
    }
    let Some((head, last)) = trimmed.rsplit_once(' ') else {
        return text.to_string();
    };
    let before = head.rsplit_once(' ').map_or(head, |(_, w)| w);
    if before.chars().count() + 1 + last.chars().count() > MOST_KEPT {
        return text.to_string();
    }
    let rest = text.get(trimmed.len()..).unwrap_or("");
    format!("{head}\u{a0}{last}{rest}")
}

#[cfg(test)]
mod lone_words {
    use super::*;

    #[test]
    fn the_last_two_words_stay_together() {
        assert_eq!(
            no_lone_word("Allow screenshot once"),
            "Allow screenshot\u{a0}once"
        );
        assert_eq!(
            no_lone_word("This screenshot was blocked by default for your privacy."),
            "This screenshot was blocked by default for your\u{a0}privacy."
        );
        // the screenshot notice's button: "screenshots blocked" (19) stays together
        assert_eq!(
            no_lone_word("Keep screenshots blocked"),
            "Keep screenshots\u{a0}blocked"
        );
        // a longer last pair would make a line wider than a narrow phone at the largest text
        assert_eq!(
            no_lone_word("Delete 1234567890123456789 things?"),
            "Delete 1234567890123456789 things?"
        );
        // already kept, or over several lines: left alone
        assert_eq!(no_lone_word("a b\u{a0}c"), "a b\u{a0}c");
        assert_eq!(no_lone_word("one two\nthree four"), "one two\nthree four");
        assert_eq!(no_lone_word(""), "");
        assert_eq!(no_lone_word("Share Mia's card "), "Share Mia's\u{a0}card ");
    }
}

#[cfg(test)]
mod device_words {
    use super::*;
    #[test]
    fn pairing_and_sending_say_device() {
        assert_eq!(word("plenty_sync_pair"), "Pair a device");
        assert_eq!(word("plenty_move_nearby"), "Send to a device nearby");
        assert_eq!(word("plenty_sync_waiting"), "Waiting for the other device…");
        assert_eq!(word("plenty_sync_phone"), "Sync with another device");
        // a word about this phone itself is left as it is
        assert!(word("plenty_sync_no_wifi").starts_with("This phone isn't on Wi-Fi"));
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_newer_words_never_replace_the_kotlins() {
        let kotlin = read(EN);
        for (k, _) in read(CORE) {
            assert!(!kotlin.contains_key(&k), "{k} is already a Kotlin word");
            assert!(k.starts_with("plenty_core_"), "{k}");
        }
        assert_eq!(word("plenty_core_theme"), "Theme");
    }

    use super::*;

    #[test]
    fn the_kotlin_words_are_here() {
        assert!(all().len() > 600);
        assert_eq!(word("plenty_theme_light"), "Light");
        assert_eq!(word("no_such_word"), "no_such_word");
        assert!(fill("plenty_about_desc", &["Plenty Notes"]).contains("Plenty Notes"));
    }

    #[test]
    fn they_still_match_the_kotlin_shared_code() {
        // only checked when plenty-apps is cloned beside plenty-core
        let apps = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plenty-apps");
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/words/extract.mjs");
        if !apps.exists() {
            return;
        }
        if let Ok(out) = std::process::Command::new("node")
            .arg(script)
            .arg(&apps)
            .arg("--check")
            .output()
        {
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
    }
}
