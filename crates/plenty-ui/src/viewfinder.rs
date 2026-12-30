//! The scanner frame (Plenty Core 0.35.2; T18, the redesign's page 91): a photo of a business card or a sign, taken
//! with the phone's own camera app (the shell's `Pick::Photo`), the frame over it, every line Core's one text reader
//! found outlined (`plenty_ocr::TextReader::find_rgba` gives the lines and where they are), the words saying what it
//! found, and the shutter for another photo. Nothing is sent anywhere: the reading is on the phone.
//!
//! This turns the reader's lines into outlines on the photo ([`outlines`], as fractions of its width and height, so
//! the Slint `Viewfinder` draws them at any size), sorts each into a kind ([`kind_of`]: a number, an email, a web
//! address or other words) and says what was found ([`summary`]). Which line is a name or a company is the app's
//! to guess; the person checks every field before anything is saved.
//!
//! ```
//! use plenty_ui::viewfinder::{kind_of, outlines, summary, Found, Kind};
//! let found = [
//!     Found { text: "Mia Kowalski".into(), left: 40, top: 30, width: 300, height: 40 },
//!     Found { text: "0491 570 110".into(), left: 40, top: 120, width: 220, height: 28 },
//!     Found { text: "mia@examplegardens.example".into(), left: 40, top: 160, width: 380, height: 28 },
//! ];
//! assert_eq!(kind_of("0491 570 110"), Kind::Number);
//! let o = outlines(&found, 800, 500);
//! assert_eq!(o.len(), 3);
//! assert!((o[0].x - 0.048).abs() < 0.001);
//! assert_eq!(summary(&o), "Found a number, an email and 1 more line");
//! ```

use crate::words::{fill, word};

/// One line the reader found: its words and where it is in the picture it read, in that picture's pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The words.
    pub text: String,
    /// From the picture's left edge.
    pub left: u32,
    /// From its top.
    pub top: u32,
    /// Wide.
    pub width: u32,
    /// High.
    pub height: u32,
}

/// What a line looks like it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A phone number.
    Number,
    /// An email address.
    Email,
    /// A web address.
    Web,
    /// Other words (a name, a company, an address).
    Words,
}

/// What `text` looks like it is.
pub fn kind_of(text: &str) -> Kind {
    let t = text.trim();
    let lower = t.to_lowercase();
    let email = lower.split_once('@').is_some_and(|(name, place)| {
        !name.is_empty() && place.contains('.') && !place.contains(' ') && !name.contains(' ')
    });
    if email {
        return Kind::Email;
    }
    if !lower.contains(' ')
        && (lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
            || [".com", ".org", ".net", ".au", ".example"]
                .iter()
                .any(|end| lower.ends_with(end)))
    {
        return Kind::Web;
    }
    let digits = t.chars().filter(char::is_ascii_digit).count();
    let only_number = t
        .chars()
        .all(|c| c.is_ascii_digit() || " +-()./".contains(c));
    if digits >= 6 && only_number {
        return Kind::Number;
    }
    Kind::Words
}

/// One outline on the photo, as fractions (0 to 1) of its width and height.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// From the left, 0 to 1.
    pub x: f32,
    /// From the top, 0 to 1.
    pub y: f32,
    /// Wide, 0 to 1.
    pub w: f32,
    /// High, 0 to 1.
    pub h: f32,
    /// The words read there.
    pub text: String,
    /// What it looks like.
    pub kind: Kind,
    /// What a screen reader hears for it ("0491 570 110, a number").
    pub spoken: String,
    /// How far its tappable box may reach above it, 0 to 1 of the height: half the way to the line above (or to the
    /// picture's top), so two lines' boxes never overlap when each grows to the touch size.
    pub room_above: f32,
    /// The same below it.
    pub room_below: f32,
}

/// The reader's lines as outlines on a `width` × `height` picture (the size it read: `plenty_ocr`'s `Found` says
/// it), a little bigger than the words so the outline doesn't touch them; empty lines and lines off the picture are
/// left out.
pub fn outlines(found: &[Found], width: u32, height: u32) -> Vec<Outline> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let (fw, fh) = (width as f32, height as f32);
    let mut out = found
        .iter()
        .filter(|f| !f.text.trim().is_empty() && f.left < width && f.top < height)
        .map(|f| {
            // 4% of the line's height round it, inside the picture
            let pad = f.height as f32 * 0.04;
            let x0 = (f.left as f32 - pad).max(0.0);
            let y0 = (f.top as f32 - pad).max(0.0);
            let x1 = (f.left.saturating_add(f.width) as f32 + pad).min(fw);
            let y1 = (f.top.saturating_add(f.height) as f32 + pad).min(fh);
            let kind = kind_of(&f.text);
            Outline {
                x: x0 / fw,
                y: y0 / fh,
                w: (x1 - x0) / fw,
                h: (y1 - y0) / fh,
                text: f.text.trim().to_string(),
                kind,
                spoken: match kind {
                    Kind::Words => f.text.trim().to_string(),
                    k => fill("plenty_core_vf_line_spoken", &[f.text.trim(), kind_name(k)]),
                },
                room_above: 0.0,
                room_below: 0.0,
            }
        })
        .collect::<Vec<_>>();
    // the room each box may grow into: half the gap to the nearest line above and below that it sits over
    let spans: Vec<(f32, f32, f32, f32)> = out
        .iter()
        .map(|o| (o.x, o.x + o.w, o.y, o.y + o.h))
        .collect();
    for (k, o) in out.iter_mut().enumerate() {
        let (l, r, t, b) = (o.x, o.x + o.w, o.y, o.y + o.h);
        let mut above = t;
        let mut below = 1.0 - b;
        for (m, &(ol, or, ot, ob)) in spans.iter().enumerate() {
            if m == k || or <= l || ol >= r {
                continue;
            }
            if ob <= t {
                above = above.min((t - ob) / 2.0);
            } else if ot >= b {
                below = below.min((ot - b) / 2.0);
            } else if ot < t {
                // the two overlap already: neither grows towards the other
                above = 0.0;
            } else {
                below = 0.0;
            }
        }
        o.room_above = above.max(0.0);
        o.room_below = below.max(0.0);
    }
    out
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Number => word("plenty_core_vf_number"),
        Kind::Email => word("plenty_core_vf_email"),
        Kind::Web => word("plenty_core_vf_web"),
        Kind::Words => "",
    }
}

/// What the frame says about what it found: "Found a number, an email and 2 more lines", or that it found nothing.
pub fn summary(outlines: &[Outline]) -> String {
    if outlines.is_empty() {
        return word("plenty_core_vf_nothing").to_string();
    }
    let count = |k: Kind| outlines.iter().filter(|o| o.kind == k).count();
    let mut parts = Vec::new();
    for (k, one, many) in [
        (
            Kind::Number,
            "plenty_core_vf_a_number",
            "plenty_core_vf_numbers",
        ),
        (
            Kind::Email,
            "plenty_core_vf_an_email",
            "plenty_core_vf_emails",
        ),
        (Kind::Web, "plenty_core_vf_a_web", "plenty_core_vf_webs"),
    ] {
        match count(k) {
            0 => {}
            1 => parts.push(word(one).to_string()),
            n => parts.push(fill(many, &[&n.to_string()])),
        }
    }
    let words = count(Kind::Words);
    let more = match (words, parts.is_empty()) {
        (0, _) => None,
        (1, false) => Some(word("plenty_core_vf_one_more").to_string()),
        (n, false) => Some(fill("plenty_core_vf_more", &[&n.to_string()])),
        (1, true) => Some(word("plenty_core_vf_one_line").to_string()),
        (n, true) => Some(fill("plenty_core_vf_lines", &[&n.to_string()])),
    };
    parts.extend(more);
    fill("plenty_core_vf_found", &[&crate::days::and_list(&parts)])
}

/// The line under the frame: the reading happens on the phone.
pub fn read_here() -> String {
    word("plenty_core_vf_read_here").to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn line(text: &str, top: u32) -> Found {
        Found {
            text: text.into(),
            left: 100,
            top,
            width: 400,
            height: 50,
        }
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of("0491 570 110"), Kind::Number);
        assert_eq!(kind_of("+61 7 7010 1177"), Kind::Number);
        assert_eq!(kind_of("(07) 7010 2200"), Kind::Number);
        assert_eq!(kind_of("1300 000 111 · 24/7"), Kind::Words);
        assert_eq!(kind_of("mia@examplegardens.example"), Kind::Email);
        assert_eq!(kind_of("www.examplegardens.example"), Kind::Web);
        assert_eq!(kind_of("https://example.org/mia"), Kind::Web);
        assert_eq!(kind_of("4 Garden Lane, Canberra ACT"), Kind::Words);
        assert_eq!(kind_of("Landscape Designer"), Kind::Words);
        assert_eq!(kind_of("12345"), Kind::Words, "too short for a number");
    }

    #[test]
    fn outlines_fit_the_picture() {
        let o = outlines(
            &[
                line("Mia Kowalski", 0),
                line("  ", 100),
                line("Off the edge", 900),
                Found {
                    text: "Wide".into(),
                    left: 900,
                    top: 300,
                    width: 400,
                    height: 50,
                },
            ],
            1000,
            800,
        );
        assert_eq!(o.len(), 2);
        assert_eq!(o[0].y, 0.0, "kept inside the picture");
        assert!((o[0].x - 0.098).abs() < 0.001);
        assert!(o[1].x + o[1].w <= 1.0001);
        assert_eq!(o[0].spoken, "Mia Kowalski");
        let n = outlines(&[line("0491 570 110", 0)], 1000, 800);
        assert_eq!(n[0].spoken, "0491 570 110, a number");
        assert!(outlines(&[line("A", 0)], 0, 10).is_empty());
    }

    #[test]
    fn tappable_boxes_never_overlap() {
        // two lines 100 apart, 50 high: each may grow half the 50 between them, the first up to the top too
        let o = outlines(&[line("Jordan Lee", 100), line("Gardens", 200)], 1000, 1000);
        assert_eq!(o.len(), 2);
        let gap = o[1].y - (o[0].y + o[0].h);
        assert!((o[0].room_below - gap / 2.0).abs() < 0.0001);
        assert!((o[1].room_above - gap / 2.0).abs() < 0.0001);
        assert!((o[0].room_above - o[0].y).abs() < 0.0001);
        assert!(o[0].y + o[0].h + o[0].room_below <= o[1].y - o[1].room_above + 0.0001);
        assert!((o[1].room_below - (1.0 - o[1].y - o[1].h)).abs() < 0.0001);
    }

    #[test]
    fn what_it_says() {
        let o = |texts: &[&str]| -> Vec<Outline> {
            let found: Vec<Found> = texts.iter().map(|t| line(t, 10)).collect();
            outlines(&found, 1000, 800)
        };
        assert_eq!(
            summary(&[]),
            "Nothing read yet. Hold the card still and take the photo."
        );
        assert_eq!(
            summary(&o(&["Mia", "0491 570 110", "mia@example.org"])),
            "Found a number, an email and 1 more line"
        );
        assert_eq!(
            summary(&o(&[
                "0491 570 110",
                "0491 570 156",
                "Mia",
                "Example Gardens"
            ])),
            "Found 2 numbers and 2 more lines"
        );
        assert_eq!(summary(&o(&["RIVERSIDE PLUMBING"])), "Found 1 line");
        assert_eq!(summary(&o(&["A", "B"])), "Found 2 lines");
        assert_eq!(summary(&o(&["www.example.org"])), "Found a web address");
        assert_eq!(read_here(), "Read on this phone. Nothing is sent anywhere.");
    }
}
