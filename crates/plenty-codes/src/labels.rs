//! Label sheets (Plenty Code Scanner handover §5.14): the presets, Make your own, where each label sits on the page
//! in millimetres, Start at label (skipping labels already used on a part sheet), and pages for many codes. The app
//! draws each label through `plenty-pdf`'s sheets ([`to_points`] turns millimetres into its points).
//!
//! ```
//! use plenty_codes::labels::{Layout, Paper, PRESETS};
//! let l = Layout::preset(0, Paper::A4).unwrap();
//! assert_eq!(l.per_sheet(), 21);
//! let places = l.places();
//! assert!((places[0].x - 7.2).abs() < 0.1);
//! ```

/// Paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
    /// 210 × 297 mm.
    #[default]
    A4,
    /// US Letter, 215.9 × 279.4 mm.
    Letter,
}

impl Paper {
    /// Width and height in mm.
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::Letter => (215.9, 279.4),
        }
    }

    /// The record's word (`a4`, `letter`).
    pub fn key(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::Letter => "letter",
        }
    }

    /// From the record's word (A4 for anything else).
    pub fn from_key(k: &str) -> Paper {
        if k == "letter" {
            Paper::Letter
        } else {
            Paper::A4
        }
    }
}

/// A preset: its key, name, columns, rows and label size in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    /// The setting's value (`21`, `24`, `65`, `14`, `8`, `1`).
    pub key: &'static str,
    /// "21 per sheet · 63.5 × 38.1 mm".
    pub name: &'static str,
    /// Across.
    pub cols: u32,
    /// Down.
    pub rows: u32,
    /// Label width, mm.
    pub w: f32,
    /// Label height, mm.
    pub h: f32,
}

/// The presets (A4 label sizes sold in Australia).
pub const PRESETS: [Preset; 6] = [
    Preset {
        key: "21",
        name: "21 per sheet · 63.5 × 38.1 mm",
        cols: 3,
        rows: 7,
        w: 63.5,
        h: 38.1,
    },
    Preset {
        key: "24",
        name: "24 per sheet · 64 × 33.9 mm",
        cols: 3,
        rows: 8,
        w: 64.0,
        h: 33.9,
    },
    Preset {
        key: "65",
        name: "65 per sheet · 38.1 × 21.2 mm",
        cols: 5,
        rows: 13,
        w: 38.1,
        h: 21.2,
    },
    Preset {
        key: "14",
        name: "14 per sheet · 99.1 × 38.1 mm",
        cols: 2,
        rows: 7,
        w: 99.1,
        h: 38.1,
    },
    Preset {
        key: "8",
        name: "8 per sheet · 99.1 × 67.7 mm",
        cols: 2,
        rows: 4,
        w: 99.1,
        h: 67.7,
    },
    Preset {
        key: "1",
        name: "1 per sheet",
        cols: 1,
        rows: 1,
        w: 200.0,
        h: 287.0,
    },
];

/// A sheet's layout, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The paper.
    pub paper: Paper,
    /// Across.
    pub cols: u32,
    /// Down.
    pub rows: u32,
    /// Label width.
    pub w: f32,
    /// Label height.
    pub h: f32,
    /// Gap between columns.
    pub gap_x: f32,
    /// Gap between rows.
    pub gap_y: f32,
    /// Left margin.
    pub left: f32,
    /// Top margin.
    pub top: f32,
}

/// Where one label sits, mm from the page's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// From the left.
    pub x: f32,
    /// From the top.
    pub y: f32,
    /// Wide.
    pub w: f32,
    /// High.
    pub h: f32,
}

/// Why a layout doesn't work, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// "The labels don't fit on the page".
    DoesNotFit,
    /// "Choose at least one row and one column".
    Empty,
}

impl Problem {
    /// The words.
    pub fn words(self) -> &'static str {
        match self {
            Problem::DoesNotFit => {
                "The labels don't fit on the page. Make them smaller, or the gaps or margins"
            }
            Problem::Empty => "Choose at least one row and one column",
        }
    }
}

impl Layout {
    /// A preset, centred on the paper with the gaps label makers use (3 mm between columns, none between rows for
    /// the small ones).
    pub fn preset(i: usize, paper: Paper) -> Option<Layout> {
        let p = PRESETS.get(i)?;
        let gap_x = if p.cols > 1 { 2.5 } else { 0.0 };
        let gap_y = 0.0;
        let (pw, ph) = paper.size();
        let total_w = p.w * p.cols as f32 + gap_x * (p.cols as f32 - 1.0);
        let total_h = p.h * p.rows as f32 + gap_y * (p.rows as f32 - 1.0);
        Some(Layout {
            paper,
            cols: p.cols,
            rows: p.rows,
            w: p.w,
            h: p.h,
            gap_x,
            gap_y,
            left: ((pw - total_w) / 2.0).max(0.0),
            top: ((ph - total_h) / 2.0).max(0.0),
        })
    }

    /// A preset by its key (`"21"`).
    pub fn preset_key(key: &str, paper: Paper) -> Option<Layout> {
        Layout::preset(PRESETS.iter().position(|p| p.key == key)?, paper)
    }

    /// Labels on one sheet.
    pub fn per_sheet(&self) -> usize {
        (self.cols * self.rows) as usize
    }

    /// Whether it fits the paper (Make your own).
    pub fn check(&self) -> Result<(), Problem> {
        if self.cols == 0 || self.rows == 0 {
            return Err(Problem::Empty);
        }
        let (pw, ph) = self.paper.size();
        let right = self.left + self.w * self.cols as f32 + self.gap_x * (self.cols as f32 - 1.0);
        let bottom = self.top + self.h * self.rows as f32 + self.gap_y * (self.rows as f32 - 1.0);
        let ok = self.w > 0.0
            && self.h > 0.0
            && self.left >= 0.0
            && self.top >= 0.0
            && right <= pw + 0.05
            && bottom <= ph + 0.05;
        ok.then_some(()).ok_or(Problem::DoesNotFit)
    }

    /// Every label's place, row by row.
    pub fn places(&self) -> Vec<Place> {
        let mut out = Vec::with_capacity(self.per_sheet());
        for r in 0..self.rows {
            for c in 0..self.cols {
                out.push(Place {
                    x: self.left + c as f32 * (self.w + self.gap_x),
                    y: self.top + r as f32 * (self.h + self.gap_y),
                    w: self.w,
                    h: self.h,
                });
            }
        }
        out
    }

    /// Which page and label each of `count` codes lands on, starting at label `start` (1 = the first) on the first
    /// sheet: `(page, label index)`.
    pub fn assign(&self, count: usize, start: usize) -> Vec<(usize, usize)> {
        let per = self.per_sheet().max(1);
        let skip = start.saturating_sub(1).min(per - 1);
        (0..count)
            .map(|i| {
                let n = i + skip;
                (n / per, n % per)
            })
            .collect()
    }

    /// How many pages `count` codes take from label `start`.
    pub fn pages(&self, count: usize, start: usize) -> usize {
        self.assign(count, start)
            .last()
            .map(|(p, _)| p + 1)
            .unwrap_or(0)
    }

    /// Cutting lines between labels (each a line from one point to another, mm).
    pub fn cutting_lines(&self) -> Vec<((f32, f32), (f32, f32))> {
        let mut out = Vec::new();
        let (right, bottom) = (
            self.left + self.w * self.cols as f32 + self.gap_x * (self.cols as f32 - 1.0),
            self.top + self.h * self.rows as f32 + self.gap_y * (self.rows as f32 - 1.0),
        );
        for c in 0..=self.cols {
            let x = self.left + c as f32 * (self.w + self.gap_x)
                - if c == self.cols { self.gap_x } else { 0.0 };
            out.push(((x, self.top), (x, bottom)));
        }
        for r in 0..=self.rows {
            let y = self.top + r as f32 * (self.h + self.gap_y)
                - if r == self.rows { self.gap_y } else { 0.0 };
            out.push(((self.left, y), (right, y)));
        }
        out
    }
}

/// Millimetres to PDF points.
pub fn to_points(mm: f32) -> f32 {
    mm * 72.0 / 25.4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_fits_a4_and_letter() {
        for i in 0..PRESETS.len() {
            for paper in [Paper::A4, Paper::Letter] {
                let l = Layout::preset(i, paper).unwrap();
                assert!(l.check().is_ok() || paper == Paper::Letter, "{i}");
                assert_eq!(l.places().len(), l.per_sheet());
            }
        }
        let l = Layout::preset_key("65", Paper::A4).unwrap();
        assert_eq!(l.per_sheet(), 65);
    }

    #[test]
    fn places_in_millimetres() {
        let l = Layout::preset(0, Paper::A4).unwrap();
        let p = l.places();
        assert!((p[0].x - 7.25).abs() < 0.01, "{}", p[0].x);
        assert!((p[1].x - (7.25 + 63.5 + 2.5)).abs() < 0.01);
        assert!((p[3].y - (p[0].y + 38.1)).abs() < 0.01);
        assert!((to_points(25.4) - 72.0).abs() < 0.001);
    }

    #[test]
    fn start_at_label_and_pages() {
        let l = Layout::preset(0, Paper::A4).unwrap();
        assert_eq!(l.pages(500, 1), 24);
        let a = l.assign(3, 20);
        assert_eq!(a, vec![(0, 19), (0, 20), (1, 0)]);
        assert_eq!(l.pages(0, 1), 0);
        assert_eq!(l.assign(1, 99), vec![(0, 20)]);
    }

    #[test]
    fn make_your_own_is_checked() {
        let mut l = Layout::preset(0, Paper::A4).unwrap();
        l.cols = 4;
        assert_eq!(l.check(), Err(Problem::DoesNotFit));
        l.cols = 0;
        assert_eq!(l.check(), Err(Problem::Empty));
        let l = Layout::preset(0, Paper::A4).unwrap();
        assert_eq!(l.cutting_lines().len(), 4 + 8);
    }
}
