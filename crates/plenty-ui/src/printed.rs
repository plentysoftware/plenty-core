//! Pages made to print (Plenty Core 0.35.2, pulled in from 0.35.3 so Plenty Connect's bundle 6 can start; the
//! redesign's pages 39 and 40): the family emergency sheet (K15) and the admin's letter (K18). Each is drawn on
//! screen by Slint (`EmergencySheetPage`, `LetterCard`) and made into A4 pages here ([`EmergencySheet::pdf`],
//! [`Letter::pdf`]) for Print or save as PDF (`plenty_shell::print`). The app gives every line: each person picks
//! their own lines on the sheet, and the sheet's offline copy and public link are Plenty Connect's.
//!
//! ```
//! use plenty_ui::printed::{EmergencySheet, SheetGroup, SheetLine};
//! let sheet = EmergencySheet {
//!     household: "The Rivers".into(),
//!     groups: vec![SheetGroup {
//!         heading: "CALL FIRST".into(),
//!         note: String::new(),
//!         lines: vec![SheetLine { left: "Alex".into(), right: "0491 570 006".into() }],
//!     }],
//!     foot: "Printed 27 December 2026".into(),
//! };
//! assert_eq!(sheet.title(), "The Rivers · emergency sheet");
//! let pdf = sheet.pdf().unwrap_or_default();
//! assert_eq!(plenty_pdf::page_count(&pdf), Some(1));
//! ```

use plenty_pdf::sheet::{write, Mark, Sheet};
use plenty_pdf::{fit, text_width, Problem, A4};

use crate::words::{fill, word};

/// The page's margin, in points.
const MARGIN: f32 = 56.0;
/// The lowest a line may sit before the next page, leaving room for the foot.
const BOTTOM: f32 = A4.1 - MARGIN - 24.0;

/// One line of the sheet: what it is on the left ("Alex", "Leo: peanuts"), the detail on the right ("0491 570
/// 006", "EpiPen, kitchen drawer"). Either may be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetLine {
    /// On the left.
    pub left: String,
    /// On the right.
    pub right: String,
}

/// One group on the sheet: its heading ("CALL FIRST"), a short note after it ("each person chose") and its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetGroup {
    /// The heading, in capitals.
    pub heading: String,
    /// After the heading, quieter ("" for none).
    pub note: String,
    /// The lines.
    pub lines: Vec<SheetLine>,
}

/// The four groups every sheet starts with, empty (the redesign's page 39): Call first, Doctor, Allergies (each
/// person's own) and Water main. The household adds lines and more groups.
pub fn starting_groups() -> Vec<SheetGroup> {
    [
        ("plenty_core_sheet_call_first", ""),
        ("plenty_core_sheet_doctor", ""),
        (
            "plenty_core_sheet_allergies",
            "plenty_core_sheet_each_chose",
        ),
        ("plenty_core_sheet_water_main", ""),
    ]
    .iter()
    .map(|(h, n)| SheetGroup {
        heading: word(h).to_string(),
        note: if n.is_empty() {
            String::new()
        } else {
            word(n).to_string()
        },
        lines: Vec::new(),
    })
    .collect()
}

/// A household's emergency sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmergencySheet {
    /// The household's name ("The Rivers").
    pub household: String,
    /// Its groups, in order.
    pub groups: Vec<SheetGroup>,
    /// The line at the foot of each printed page ("Printed 27 December 2026").
    pub foot: String,
}

impl EmergencySheet {
    /// "The Rivers · emergency sheet".
    pub fn title(&self) -> String {
        fill("plenty_core_sheet_title", &[&self.household])
    }

    /// The sheet in words, for a screen reader: the title, then each group with its lines.
    pub fn spoken(&self) -> String {
        let mut parts = vec![self.title()];
        for g in &self.groups {
            let mut head = g.heading.clone();
            if !g.note.is_empty() {
                head = format!("{head} ({})", g.note);
            }
            let lines: Vec<String> = g
                .lines
                .iter()
                .map(|l| match (l.left.is_empty(), l.right.is_empty()) {
                    (false, false) => format!("{}, {}", l.left, l.right),
                    (false, true) => l.left.clone(),
                    (true, _) => l.right.clone(),
                })
                .collect();
            if lines.is_empty() {
                parts.push(format!("{head}: {}", word("plenty_core_sheet_nothing")));
            } else {
                parts.push(format!("{head}: {}", lines.join("; ")));
            }
        }
        parts.join(". ") + "."
    }

    /// The sheet on A4 pages (more than one only when it's long).
    pub fn sheets(&self) -> Vec<Sheet> {
        let mut out = Pages::new(&self.foot);
        out.title(&self.title());
        out.line_of(word("plenty_core_sheet_keep_it"), 11.0, false, 0.35);
        out.gap(10.0);
        for g in &self.groups {
            out.room_for(40.0);
            let head = if g.note.is_empty() {
                g.heading.clone()
            } else {
                format!("{} ({})", g.heading, g.note)
            };
            out.line_of(&head, 10.5, true, 0.35);
            out.gap(2.0);
            if g.lines.is_empty() {
                out.line_of(word("plenty_core_sheet_nothing"), 12.0, false, 0.5);
            }
            for l in &g.lines {
                out.pair(&l.left, &l.right);
            }
            out.gap(10.0);
        }
        out.done()
    }

    /// The sheet as a PDF, for Print or save as PDF.
    pub fn pdf(&self) -> Result<Vec<u8>, Problem> {
        write(&self.sheets())
    }
}

/// One line of the admin's letter: what it's about, in bold ("Backups"), then what happened ("31 of 31 · test
/// restores OK").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetterLine {
    /// What it's about.
    pub lead: String,
    /// What happened.
    pub text: String,
}

/// The admin's letter for a period (K18: silent until it's turned on).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// The household and the period ("The Rivers · December 2026").
    pub title: String,
    /// What happened, a line each.
    pub lines: Vec<LetterLine>,
    /// The line at the foot of each printed page.
    pub foot: String,
}

impl Letter {
    /// The letter in words, for a screen reader.
    pub fn spoken(&self) -> String {
        let mut parts = vec![self.title.clone()];
        parts.extend(self.lines.iter().map(|l| format!("{}: {}", l.lead, l.text)));
        parts.join(". ") + "."
    }

    /// The letter on A4 pages.
    pub fn sheets(&self) -> Vec<Sheet> {
        let mut out = Pages::new(&self.foot);
        out.title(&self.title);
        out.gap(6.0);
        for l in &self.lines {
            out.room_for(30.0);
            out.line_of(&l.lead, 12.0, true, 0.0);
            out.line_of(&l.text, 12.0, false, 0.3);
            out.gap(8.0);
        }
        out.done()
    }

    /// The letter as a PDF.
    pub fn pdf(&self) -> Result<Vec<u8>, Problem> {
        write(&self.sheets())
    }
}

/// Words broken into lines no wider than `width` points (a word too long for a line ends in "…").
pub fn wrap(text: &str, size: f32, bold: bool, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut now = String::new();
    for w in text.split_whitespace() {
        let longer = if now.is_empty() {
            w.to_string()
        } else {
            format!("{now} {w}")
        };
        if now.is_empty() || text_width(&longer, size, bold) <= width {
            now = longer;
        } else {
            lines.push(std::mem::take(&mut now));
            now = w.to_string();
        }
    }
    if !now.is_empty() {
        lines.push(now);
    }
    lines
        .into_iter()
        .map(|l| fit(&l, size, bold, width))
        .collect()
}

/// A4 pages filled from the top, a line at a time.
struct Pages {
    done: Vec<Sheet>,
    marks: Vec<Mark>,
    y: f32,
    foot: String,
}

impl Pages {
    fn new(foot: &str) -> Pages {
        Pages {
            done: Vec::new(),
            marks: Vec::new(),
            y: MARGIN,
            foot: foot.to_string(),
        }
    }

    fn width() -> f32 {
        A4.0 - 2.0 * MARGIN
    }

    fn next_page(&mut self) {
        let marks = std::mem::take(&mut self.marks);
        self.done.push(self.finish(marks));
        self.y = MARGIN;
    }

    fn finish(&self, mut marks: Vec<Mark>) -> Sheet {
        if !self.foot.is_empty() {
            marks.push(Mark::Text {
                x: MARGIN,
                y: A4.1 - MARGIN + 8.0,
                size: 9.0,
                bold: false,
                grey: 0.45,
                text: fit(&self.foot, 9.0, false, Self::width()),
            });
        }
        Sheet { size: A4, marks }
    }

    fn room_for(&mut self, h: f32) {
        if self.y + h > BOTTOM && !self.marks.is_empty() {
            self.next_page();
        }
    }

    fn gap(&mut self, h: f32) {
        self.y += h;
    }

    fn title(&mut self, text: &str) {
        for l in wrap(text, 22.0, true, Self::width()) {
            self.room_for(28.0);
            self.y += 22.0;
            self.marks.push(Mark::Text {
                x: MARGIN,
                y: self.y,
                size: 22.0,
                bold: true,
                grey: 0.0,
                text: l,
            });
            self.y += 6.0;
        }
        self.y += 6.0;
    }

    fn line_of(&mut self, text: &str, size: f32, bold: bool, grey: f32) {
        for l in wrap(text, size, bold, Self::width()) {
            self.room_for(size + 6.0);
            self.y += size;
            self.marks.push(Mark::Text {
                x: MARGIN,
                y: self.y,
                size,
                bold,
                grey,
                text: l,
            });
            self.y += size * 0.4;
        }
    }

    /// A line with words on the left and the right, and a thin rule under it.
    fn pair(&mut self, left: &str, right: &str) {
        const SIZE: f32 = 12.5;
        let width = Self::width();
        // the right side takes what it needs, up to half; the left wraps in the rest
        let right_w = text_width(right, SIZE, false).min(width / 2.0);
        let right = fit(right, SIZE, false, right_w + 0.5);
        let left_lines = wrap(left, SIZE, true, (width - right_w - 12.0).max(40.0));
        let rows = left_lines.len().max(1);
        let h = rows as f32 * (SIZE * 1.35) + 6.0;
        self.room_for(h);
        let top = self.y;
        for (i, l) in left_lines.into_iter().enumerate() {
            self.marks.push(Mark::Text {
                x: MARGIN,
                y: top + SIZE + i as f32 * SIZE * 1.35,
                size: SIZE,
                bold: true,
                grey: 0.0,
                text: l,
            });
        }
        if !right.is_empty() {
            self.marks.push(Mark::Text {
                x: MARGIN + width - text_width(&right, SIZE, false),
                y: top + SIZE,
                size: SIZE,
                bold: false,
                grey: 0.15,
                text: right,
            });
        }
        self.y = top + h;
        self.marks.push(Mark::Line {
            points: vec![(MARGIN, self.y - 2.0), (MARGIN + width, self.y - 2.0)],
            width: 0.5,
            grey: 0.8,
        });
        self.y += 4.0;
    }

    fn done(mut self) -> Vec<Sheet> {
        if !self.marks.is_empty() || self.done.is_empty() {
            let marks = std::mem::take(&mut self.marks);
            let last = self.finish(marks);
            self.done.push(last);
        }
        self.done
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn rivers() -> EmergencySheet {
        let mut groups = starting_groups();
        groups[0].lines = vec![
            SheetLine {
                left: "Alex".into(),
                right: "0491 570 006".into(),
            },
            SheetLine {
                left: "Sam".into(),
                right: "0491 570 157".into(),
            },
        ];
        groups[1].lines = vec![SheetLine {
            left: "Dr Lee, Gum St Clinic".into(),
            right: "(07) 5550 0101".into(),
        }];
        groups[2].lines = vec![SheetLine {
            left: "Leo: peanuts".into(),
            right: "EpiPen, kitchen drawer".into(),
        }];
        groups[3].lines = vec![SheetLine {
            left: "Front garden, left of the letterbox".into(),
            right: String::new(),
        }];
        EmergencySheet {
            household: "The Rivers".into(),
            groups,
            foot: "Printed 27 December 2026 · from Plenty Connect".into(),
        }
    }

    /// Every line of words drawn on the pages, one after another.
    fn drawn(pages: &[Sheet]) -> String {
        pages
            .iter()
            .flat_map(|p| p.marks.iter())
            .filter_map(|m| match m {
                Mark::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_sheet_prints_its_words() {
        let s = rivers();
        let pdf = s.pdf().unwrap();
        assert_eq!(plenty_pdf::page_count(&pdf), Some(1));
        // what's drawn on the page: a PDF writes a line with a · or an accent as hex, so its words aren't in the
        // file's bytes as they are
        let text = drawn(&s.sheets());
        for w in [
            "The Rivers",
            "CALL FIRST",
            "0491 570 006",
            "ALLERGIES",
            "each person chose",
            "WATER MAIN",
            "Front garden, left of the letterbox",
            "Printed 27 December 2026",
        ] {
            assert!(text.contains(w), "{w} missing");
        }
        assert_eq!(
            s.spoken(),
            "The Rivers · emergency sheet. CALL FIRST: Alex, 0491 570 006; Sam, 0491 570 157. DOCTOR: Dr Lee, Gum St Clinic, (07) 5550 0101. ALLERGIES (each person chose): Leo: peanuts, EpiPen, kitchen drawer. WATER MAIN: Front garden, left of the letterbox."
        );
    }

    #[test]
    fn a_long_sheet_goes_onto_more_pages() {
        let mut s = rivers();
        s.groups[0].lines = (0..80)
            .map(|i| SheetLine {
                left: format!("Made-up person {i}"),
                right: "0491 570 006".to_string(),
            })
            .collect();
        let sheets = s.sheets();
        assert!(sheets.len() >= 2, "{}", sheets.len());
        for sheet in &sheets {
            for m in &sheet.marks {
                if let Mark::Text { y, .. } = m {
                    assert!(*y <= A4.1 - MARGIN + 8.0 + 0.01);
                }
            }
        }
        assert_eq!(
            plenty_pdf::page_count(&s.pdf().unwrap()),
            Some(sheets.len())
        );
        let empty = EmergencySheet {
            household: "The Okafors".into(),
            groups: starting_groups(),
            foot: String::new(),
        };
        assert!(empty.spoken().contains("DOCTOR: Nothing yet"));
        assert_eq!(empty.sheets().len(), 1);
    }

    #[test]
    fn the_letter() {
        let l = Letter {
            title: "The Rivers · December 2026".into(),
            lines: vec![
                LetterLine {
                    lead: "Joined".into(),
                    text: "Priya (guest, ends 12 January)".into(),
                },
                LetterLine {
                    lead: "Backups".into(),
                    text: "31 of 31 · test restores OK".into(),
                },
            ],
            foot: String::new(),
        };
        let pdf = l.pdf().unwrap();
        assert_eq!(plenty_pdf::page_count(&pdf), Some(1));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("Joined") && text.contains("Backups"));
        assert_eq!(
            l.spoken(),
            "The Rivers · December 2026. Joined: Priya (guest, ends 12 January). Backups: 31 of 31 · test restores OK."
        );
    }

    #[test]
    fn words_wrap_to_the_width() {
        let lines = wrap("one two three four five six seven eight", 12.0, false, 80.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, 12.0, false) <= 80.0));
        assert_eq!(wrap("", 12.0, false, 80.0), Vec::<String>::new());
        let long = wrap("Supercalifragilisticexpialidocious", 12.0, false, 60.0);
        assert_eq!(long.len(), 1);
        assert!(long[0].ends_with('…'));
    }
}
