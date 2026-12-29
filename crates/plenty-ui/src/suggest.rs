//! Suggestions from a text's words (Plenty Core 0.35.1, X11; Talk handover §4.11): found on the phone, never sent
//! anywhere. A day or time becomes **Add to Calendar**, an address **Open in Maps**, a thing to do **Add to To Do**,
//! a one-time code **Copy**, and a long message **Save to Notes**. Each found piece says where it is in the words
//! (so the app underlines it) and which chips it gives; [`chips`] gives the chips under the bubble, each once, in the
//! order the handover draws them. The chips are `SuggestionChips`.
//!
//! ```
//! use plenty_ui::suggest::{chips, find, Kind};
//! let found = find("Dinner at Jordan's on Friday at 6:30 pm, 12 Wattle Street, Bayside");
//! assert!(found.iter().any(|s| s.kind == Kind::When && s.words == "Friday at 6:30 pm"));
//! assert!(found.iter().any(|s| s.kind == Kind::Place && s.words == "12 Wattle Street, Bayside"));
//! let ids: Vec<&str> = chips(&found).iter().map(|c| c.id).collect();
//! assert_eq!(ids, ["calendar", "maps"]);
//! assert_eq!(chips(&find("Your code is 482913. Don't share it."))[0].id, "copy");
//! assert!(find("ok see you then").is_empty());
//! ```

/// What a found piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A day or a time ("Friday at 6:30 pm", "tomorrow", "1 January").
    When,
    /// An address ("12 Wattle Street, Bayside").
    Place,
    /// Something to do ("pick up the bread").
    Task,
    /// A one-time code ("482913").
    Code,
    /// The whole message, long enough to keep.
    Note,
}

/// One found piece: what it is, its words exactly as in the text, and where they are (bytes, `start..end`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What it is.
    pub kind: Kind,
    /// Its words.
    pub words: String,
    /// Where they start, in bytes.
    pub start: usize,
    /// Where they end, in bytes.
    pub end: usize,
}

/// A chip under the bubble: what the app gets back, and its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chip {
    /// `calendar`, `maps`, `todo`, `copy` or `notes`.
    pub id: &'static str,
    /// Its words.
    pub label: &'static str,
}

/// A message this long (characters) or longer may be saved to Notes.
pub const NOTE_LENGTH: usize = 200;

const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
const RELATIVE: [&str; 4] = ["today", "tonight", "tomorrow", "tmrw"];
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const STREETS: [&str; 30] = [
    "street",
    "st",
    "road",
    "rd",
    "avenue",
    "ave",
    "lane",
    "ln",
    "drive",
    "dr",
    "court",
    "ct",
    "place",
    "pl",
    "parade",
    "pde",
    "highway",
    "hwy",
    "way",
    "crescent",
    "cres",
    "boulevard",
    "blvd",
    "terrace",
    "tce",
    "close",
    "circuit",
    "cct",
    "grove",
    "square",
];
const TASKS: [&str; 9] = [
    "remember to ",
    "don't forget to ",
    "dont forget to ",
    "don't forget ",
    "can you ",
    "could you ",
    "need to ",
    "pick up ",
    "please buy ",
];
const CODE_WORDS: [&str; 7] = [
    "code",
    "otp",
    "pin",
    "passcode",
    "verification",
    "one-time",
    "security",
];

/// A word in the text: its bytes and its lower-case form without the punctuation at its ends.
#[derive(Debug, Clone)]
struct Word {
    start: usize,
    end: usize,
    bare: String,
}

fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                let raw = text.get(s..i).unwrap_or("");
                let trimmed = raw.trim_end_matches(|c: char| ",.!?;:)\"".contains(c));
                let lead = raw.len() - raw.trim_start_matches(|c: char| "(\"".contains(c)).len();
                let end = s + trimmed.len();
                if end > s + lead {
                    out.push(Word {
                        start: s + lead,
                        end,
                        bare: text.get(s + lead..end).unwrap_or("").to_lowercase(),
                    });
                }
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    out
}

fn is_time(w: &str) -> bool {
    let w = w.trim_end_matches("am").trim_end_matches("pm");
    let (h, m) = w.split_once(':').unwrap_or((w, "00"));
    let hour = h.parse::<u32>().ok();
    let minute = m.parse::<u32>().ok();
    !h.is_empty()
        && h.len() <= 2
        && m.len() == 2
        && matches!((hour, minute), (Some(h), Some(m)) if h <= 23 && m <= 59)
}

fn time_word(ws: &[Word], i: usize) -> Option<usize> {
    let w = ws.get(i)?;
    let b = w.bare.as_str();
    let ampm = |x: &str| x == "am" || x == "pm" || x == "a.m" || x == "p.m";
    if (b.ends_with("am") || b.ends_with("pm")) && b.len() > 2 && is_time(b) {
        return Some(i);
    }
    if b.contains(':') && is_time(b) {
        if ws.get(i + 1).is_some_and(|n| ampm(&n.bare)) {
            return Some(i + 1);
        }
        return Some(i);
    }
    if b.parse::<u32>().is_ok_and(|h| (1..=12).contains(&h))
        && ws.get(i + 1).is_some_and(|n| ampm(&n.bare))
    {
        return Some(i + 1);
    }
    None
}

fn day_word(ws: &[Word], i: usize) -> Option<usize> {
    let w = ws.get(i)?;
    let b = w.bare.as_str();
    if WEEKDAYS.contains(&b) || RELATIVE.contains(&b) {
        return Some(i);
    }
    let day = |x: &str| {
        x.trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .parse::<u32>()
            .is_ok_and(|d| (1..=31).contains(&d))
    };
    let month = |x: &str| {
        MONTHS
            .iter()
            .any(|m| *m == x || (x.len() >= 3 && m.starts_with(x)))
    };
    // 1 January, January 1
    if day(b) && ws.get(i + 1).is_some_and(|n| month(&n.bare)) {
        return Some(i + 1);
    }
    if month(b) && b.len() >= 3 && ws.get(i + 1).is_some_and(|n| day(&n.bare)) {
        return Some(i + 1);
    }
    // 1/1, 01/01/2027
    let parts: Vec<&str> = b.split('/').collect();
    if (2..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 4 && p.chars().all(|c| c.is_ascii_digit()))
    {
        return Some(i);
    }
    None
}

fn found(text: &str, kind: Kind, start: usize, end: usize) -> Found {
    Found {
        kind,
        words: text.get(start..end).unwrap_or("").to_string(),
        start,
        end,
    }
}

fn whens(text: &str, ws: &[Word]) -> Vec<Found> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < ws.len() {
        let first = day_word(ws, i)
            .map(|e| (e, true))
            .or_else(|| time_word(ws, i).map(|e| (e, false)));
        let Some((mut last, is_day)) = first else {
            i += 1;
            continue;
        };
        // "Friday at 6:30 pm", "6 pm on Friday", "tomorrow 9am"
        let mut j = last + 1;
        if ws
            .get(j)
            .is_some_and(|w| w.bare == "at" || w.bare == "on" || w.bare == "from")
        {
            j += 1;
        }
        let more = if is_day {
            time_word(ws, j)
        } else {
            day_word(ws, j)
        };
        if let Some(e) = more {
            last = e;
        }
        if let (Some(a), Some(b)) = (ws.get(i), ws.get(last)) {
            out.push(found(text, Kind::When, a.start, b.end));
        }
        i = last + 1;
    }
    out
}

fn places(text: &str, ws: &[Word]) -> Vec<Found> {
    let mut out = Vec::new();
    for (i, w) in ws.iter().enumerate() {
        let number = w.bare.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let numbered = !number.is_empty()
            && number.len() <= 5
            && number
                .chars()
                .all(|c| c.is_ascii_digit() || c == '/' || c == '-');
        if !numbered {
            continue;
        }
        // up to three name words, then the street's kind
        for k in 1..=3 {
            let Some(kind) = ws.get(i + k + 1) else { break };
            let names_ok = (1..=k).all(|n| {
                ws.get(i + n)
                    .is_some_and(|x| x.bare.chars().next().is_some_and(char::is_alphabetic))
            });
            if !names_ok {
                break;
            }
            if STREETS.contains(&kind.bare.trim_end_matches('.')) {
                let mut end = kind.end;
                // ", Suburb" when the street ends with a comma and a capitalised word follows
                let after = text.get(kind.end..).unwrap_or("");
                if after.starts_with(',') {
                    if let Some(sub) = ws.get(i + k + 2) {
                        let cap = text
                            .get(sub.start..)
                            .and_then(|t| t.chars().next())
                            .is_some_and(char::is_uppercase);
                        if cap {
                            end = sub.end;
                        }
                    }
                }
                out.push(found(text, Kind::Place, w.start, end));
                break;
            }
        }
    }
    out
}

fn tasks(text: &str) -> Vec<Found> {
    let lower = text.to_lowercase();
    let mut out = Vec::new();
    for t in TASKS {
        if let Some(at) = lower.find(t) {
            // to the sentence's end
            let rest = text.get(at..).unwrap_or("");
            let len = rest.find(['.', '!', '?', '\n']).unwrap_or(rest.len());
            if len > t.len() {
                out.push(found(text, Kind::Task, at, at + len));
            }
            break;
        }
    }
    out
}

fn codes(text: &str, ws: &[Word]) -> Vec<Found> {
    if !ws.iter().any(|w| CODE_WORDS.contains(&w.bare.as_str())) {
        return Vec::new();
    }
    ws.iter()
        .filter(|w| (4..=8).contains(&w.bare.len()) && w.bare.chars().all(|c| c.is_ascii_digit()))
        .take(1)
        .map(|w| found(text, Kind::Code, w.start, w.end))
        .collect()
}

/// Everything found in a text, in the order it's written.
pub fn find(text: &str) -> Vec<Found> {
    let ws = words(text);
    let mut out = Vec::new();
    let code = codes(text, &ws);
    if code.is_empty() {
        // a street number isn't a date ("4/21 Smith St")
        let places = places(text, &ws);
        out.extend(
            whens(text, &ws)
                .into_iter()
                .filter(|w| !places.iter().any(|p| w.start < p.end && p.start < w.end)),
        );
        out.extend(places);
        out.extend(tasks(text));
    } else {
        // a code's message isn't a date or a place ("valid for 10 minutes")
        out.extend(code);
    }
    if text.chars().count() >= NOTE_LENGTH {
        out.push(found(text, Kind::Note, 0, text.len()));
    }
    out.sort_by_key(|f| f.start);
    out
}

/// The chips for what was found, each once: Add to Calendar, Open in Maps, Add to To Do, Copy, Save to Notes.
pub fn chips(found: &[Found]) -> Vec<Chip> {
    let has = |k: Kind| found.iter().any(|f| f.kind == k);
    let mut out = Vec::new();
    if has(Kind::When) {
        out.push(Chip {
            id: "calendar",
            label: "Add to Calendar",
        });
    }
    if has(Kind::Place) {
        out.push(Chip {
            id: "maps",
            label: "Open in Maps",
        });
    }
    if has(Kind::Task) {
        out.push(Chip {
            id: "todo",
            label: "Add to To Do",
        });
    }
    if has(Kind::Code) {
        out.push(Chip {
            id: "copy",
            label: "Copy",
        });
    }
    if has(Kind::Note) || has(Kind::Code) {
        out.push(Chip {
            id: "notes",
            label: "Save to Notes",
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(Kind, String)> {
        find(text).into_iter().map(|f| (f.kind, f.words)).collect()
    }

    #[test]
    fn days_and_times() {
        assert_eq!(
            kinds("see you tomorrow 9am"),
            [(Kind::When, "tomorrow 9am".to_string())]
        );
        assert_eq!(
            kinds("Booked for 27 December at 12:30 pm."),
            [(Kind::When, "27 December at 12:30 pm".into())]
        );
        assert_eq!(
            kinds("6 pm on Sunday?"),
            [(Kind::When, "6 pm on Sunday".into())]
        );
        assert_eq!(kinds("on 1/1 then"), [(Kind::When, "1/1".into())]);
        assert!(kinds("I have 3 cats").is_empty());
        assert!(kinds("it was 99:99").is_empty());
    }

    #[test]
    fn places_tasks_codes_notes() {
        assert_eq!(
            kinds("meet at 4/21 Smith St"),
            [(Kind::Place, "4/21 Smith St".into())]
        );
        assert_eq!(
            kinds("Don't forget to pick up the bread. Thanks"),
            [(Kind::Task, "Don't forget to pick up the bread".into())]
        );
        let code = kinds("Your verification code is 482913, valid for 10 minutes");
        assert_eq!(code, [(Kind::Code, "482913".into())]);
        let ids: Vec<&str> = chips(&find("Your verification code is 482913"))
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["copy", "notes"]);
        let long = "a".repeat(NOTE_LENGTH);
        assert_eq!(chips(&find(&long)).first().map(|c| c.id), Some("notes"));
        assert!(kinds("12 eggs please").is_empty());
    }

    #[test]
    fn found_words_are_where_they_say() {
        let t = "Dinner 🍝 on Friday at 6:30 pm, 12 Wattle Street, Bayside";
        for f in find(t) {
            assert_eq!(t.get(f.start..f.end), Some(f.words.as_str()));
        }
    }
}
