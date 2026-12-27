//! The words for bundle 3's Slint pieces (Plenty Core 0.35.0; `ui/pieces/foundations.slint`): the set-up steps
//! (K24: "Step 1 of 4" with each step's name), the server's health card (K5) and the storage meter (K17: a split
//! bar and its legend).
//!
//! ```
//! use plenty_ui::foundations::{meter, steps};
//! let s = steps(1, &["Region", "Name", "Admin", "Done"]);
//! assert_eq!(s.words, "Step 1 of 4");
//! assert_eq!(s.spoken, "Step 1 of 4: Region");
//! let m = meter(&[("Photos".into(), 600_000_000_000), ("Backups".into(), 200_000_000_000)], 2_000_000_000_000);
//! assert_eq!(m.summary, "800 GB of 2 TB used");
//! assert_eq!(m.parts.len(), 3, "the free room is the last part");
//! ```

use crate::words::{fill, word};

/// The set-up steps' words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps {
    /// This step, from 1.
    pub step: usize,
    /// Each step's name, in order.
    pub names: Vec<String>,
    /// "Step 1 of 4".
    pub words: String,
    /// "Step 1 of 4: Region", for a screen reader.
    pub spoken: String,
}

/// The set-up steps at `step` (from 1; kept between 1 and the number of steps).
pub fn steps(step: usize, names: &[&str]) -> Steps {
    let total = names.len().max(1);
    let step = step.clamp(1, total);
    let words = fill("plenty_core_step", &[&step.to_string(), &total.to_string()]);
    let spoken = match names.get(step - 1) {
        Some(n) if !n.is_empty() => fill("plenty_core_step_named", &[&words, n]),
        _ => words.clone(),
    };
    Steps {
        step,
        names: names.iter().map(|n| (*n).to_string()).collect(),
        words,
        spoken,
    }
}

/// A size in words: "512 B", "3.4 MB", "800 GB", "2 TB" (powers of 1,000, as phones and drives show them; one place
/// after the point under 10, none from 10).
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = [
        "plenty_core_size_b",
        "plenty_core_size_kb",
        "plenty_core_size_mb",
        "plenty_core_size_gb",
        "plenty_core_size_tb",
    ];
    let mut unit = 0;
    let mut whole = bytes;
    let mut tenths = 0u64;
    while whole >= 1000 && unit + 1 < UNITS.len() {
        tenths = (whole % 1000) / 100;
        whole /= 1000;
        unit += 1;
    }
    let n = if unit > 0 && whole < 10 && tenths > 0 {
        format!("{whole}.{tenths}")
    } else {
        crate::format::count(whole)
    };
    let key = UNITS.get(unit).copied().unwrap_or("plenty_core_size_tb");
    fill(key, &[&n])
}

/// One part of the storage meter: its words, its size in words and its share of the whole (0 to 1).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// "Photos", or "Free" for the room left.
    pub label: String,
    /// "600 GB".
    pub value: String,
    /// Where it starts along the bar (the shares before it), 0 to 1.
    pub start: f32,
    /// Its share of the whole.
    pub share: f32,
    /// The free room (drawn in the faint colour).
    pub free: bool,
}

/// The storage meter's words.
#[derive(Debug, Clone, PartialEq)]
pub struct Meter {
    /// "800 GB of 2 TB used".
    pub summary: String,
    /// Each part, then the free room.
    pub parts: Vec<Part>,
}

/// The storage meter for `parts` (each one's words and bytes) on a drive of `total` bytes; the free room is the last
/// part. A drive fuller than its total shows full.
pub fn meter(parts: &[(String, u64)], total: u64) -> Meter {
    let used: u64 = parts.iter().map(|(_, b)| *b).sum();
    let whole = total.max(used).max(1);
    #[allow(clippy::cast_precision_loss)]
    let share = |b: u64| (b as f64 / whole as f64) as f32;
    let mut start = 0.0f32;
    let mut out: Vec<Part> = parts
        .iter()
        .map(|(l, b)| {
            let p = Part {
                label: l.clone(),
                value: size(*b),
                start,
                share: share(*b),
                free: false,
            };
            start += p.share;
            p
        })
        .collect();
    let free = total.saturating_sub(used);
    out.push(Part {
        label: word("plenty_core_size_free").to_string(),
        value: size(free),
        start,
        share: share(free),
        free: true,
    });
    Meter {
        summary: fill("plenty_core_size_used", &[&size(used), &size(total)]),
        parts: out,
    }
}

/// The health card's headline: "All's well", or how many things need a look.
pub fn health_headline(problems: usize) -> String {
    match problems {
        0 => word("plenty_core_health_ok").to_string(),
        1 => word("plenty_core_health_one").to_string(),
        n => fill("plenty_core_health_many", &[&n.to_string()]),
    }
}

/// The instant-sync light's words: "Instant sync is on · 3 phones listening".
pub fn live_words(phones: u64) -> String {
    if phones == 0 {
        return word("plenty_core_health_live").to_string();
    }
    fill(
        "plenty_core_health_live_phones",
        &[&crate::format::plural(
            phones,
            word("plenty_core_health_phone"),
            word("plenty_core_health_phones"),
        )],
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn steps_stay_in_range_and_say_the_name() {
        let names = ["Region", "Name", "Admin", "Done"];
        assert_eq!(steps(0, &names).step, 1);
        assert_eq!(steps(9, &names).words, "Step 4 of 4");
        assert_eq!(steps(2, &names).spoken, "Step 2 of 4: Name");
        assert_eq!(steps(1, &[]).words, "Step 1 of 1");
    }

    #[test]
    fn sizes_in_words() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(512), "512 B");
        assert_eq!(size(3_400_000), "3.4 MB");
        assert_eq!(size(3_000_000), "3 MB");
        assert_eq!(size(12_345_000_000), "12 GB");
        assert_eq!(size(2_000_000_000_000), "2 TB");
        assert_eq!(size(2_500_000_000_000_000), "2,500 TB");
    }

    #[test]
    fn the_meter_splits_and_ends_with_free_room() {
        let m = meter(&[("Photos".into(), 500), ("Files".into(), 250)], 1000);
        assert_eq!(m.parts.len(), 3);
        assert!((m.parts[0].share - 0.5).abs() < 1e-6);
        assert!(m.parts[2].free);
        assert!((m.parts[1].start - 0.5).abs() < 1e-6 && (m.parts[2].start - 0.75).abs() < 1e-6);
        assert_eq!(m.parts[2].label, "Free");
        assert!((m.parts.iter().map(|p| p.share).sum::<f32>() - 1.0).abs() < 1e-6);
        let over = meter(&[("Photos".into(), 2000)], 1000);
        assert!((over.parts[0].share - 1.0).abs() < 1e-6);
        assert_eq!(over.parts[1].value, "0 B");
    }

    #[test]
    fn health_words() {
        assert_eq!(health_headline(0), "All's well");
        assert_eq!(health_headline(1), "1 thing needs a look");
        assert_eq!(health_headline(3), "3 things need a look");
        assert_eq!(live_words(0), "Instant sync is on");
        assert_eq!(live_words(1), "Instant sync is on · 1 phone listening");
        assert_eq!(live_words(3), "Instant sync is on · 3 phones listening");
    }
}
