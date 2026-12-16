//! A line with a low-to-high band behind it and a second, dashed line (Plenty Refuel's Trends, handover §5.12 and
//! §12.1 item 4: the area's daily average in the accent with its lowest-to-highest band, and the cheapest station each
//! day dashed), fitted to its width, with the summary a screen reader hears in place of the picture (`BandChart`).
//!
//! ```
//! use plenty_ui::band::{band_chart, Day};
//! let d = |w: &str, avg: f64, lo: f64, hi: f64| Day { when: w.into(), main: avg, low: lo, high: hi, second: Some(lo) };
//! let c = band_chart("Average", "Cheapest", &[d("1 Dec", 200.0, 190.0, 210.0), d("2 Dec", 196.0, 186.0, 206.0)], &|v| format!("{v:.1}"));
//! assert!(c.main.starts_with("M 0.00 "));
//! assert!(c.band.ends_with(" Z"));
//! assert_eq!(c.spoken, "Average: 200.0 on 1 Dec, 196.0 on 2 Dec. Lowest 186.0, highest 210.0. Cheapest: 190.0 on 1 Dec, 186.0 on 2 Dec.");
//! ```

/// One day (or step) of the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    /// When, as heard and shown ("2 Dec").
    pub when: String,
    /// The main line's value (the average).
    pub main: f64,
    /// The band's bottom.
    pub low: f64,
    /// The band's top.
    pub high: f64,
    /// The dashed line's value (the cheapest), if any.
    pub second: Option<f64>,
}

/// What the Slint piece draws, in a 100 × 100 box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Band {
    /// The main line's commands.
    pub main: String,
    /// The band's closed shape.
    pub band: String,
    /// The dashed line's commands, drawn as short pieces (`M … L …` pairs) so it looks dashed.
    pub second: String,
    /// The top value's words (top left).
    pub high: String,
    /// The bottom value's words (bottom left).
    pub low: String,
    /// What a screen reader hears.
    pub spoken: String,
}

/// Works out a band chart. `words` writes a value as shown ("196.9").
pub fn band_chart(
    main_name: &str,
    second_name: &str,
    days: &[Day],
    words: &dyn Fn(f64) -> String,
) -> Band {
    let days: Vec<&Day> = days
        .iter()
        .filter(|d| d.main.is_finite() && d.low.is_finite() && d.high.is_finite())
        .collect();
    let mut out = Band::default();
    if days.is_empty() {
        out.spoken = crate::words::fill("plenty_core_chart_empty", &[main_name]);
        return out;
    }
    let lo = days
        .iter()
        .map(|d| d.low.min(d.second.unwrap_or(d.low)))
        .fold(f64::INFINITY, f64::min);
    let hi = days
        .iter()
        .map(|d| d.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let n = days.len();
    let x = |i: usize| {
        if n > 1 {
            i as f64 / (n - 1) as f64 * 100.0
        } else {
            50.0
        }
    };
    let y = |v: f64| {
        if hi > lo {
            90.0 - (v - lo) / (hi - lo) * 80.0
        } else {
            50.0
        }
    };
    let path = |vals: &[(usize, f64)]| {
        vals.iter()
            .enumerate()
            .map(|(k, (i, v))| {
                format!(
                    "{} {:.2} {:.2}",
                    if k == 0 { "M" } else { "L" },
                    x(*i),
                    y(*v)
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    out.main = path(
        &days
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.main))
            .collect::<Vec<_>>(),
    );
    let top: Vec<(usize, f64)> = days.iter().enumerate().map(|(i, d)| (i, d.high)).collect();
    let mut bottom: Vec<(usize, f64)> = days.iter().enumerate().map(|(i, d)| (i, d.low)).collect();
    bottom.reverse();
    let mut band = path(&top);
    for (i, v) in bottom {
        band.push_str(&format!(" L {:.2} {:.2}", x(i), y(v)));
    }
    band.push_str(" Z");
    out.band = band;
    // the dashed line: each segment cut into short pieces
    let seconds: Vec<(usize, f64)> = days
        .iter()
        .enumerate()
        .filter_map(|(i, d)| d.second.map(|s| (i, s)))
        .collect();
    let mut dashes = Vec::new();
    for w in seconds.windows(2) {
        let [(i0, v0), (i1, v1)] = w else { continue };
        let (x0, y0, x1, y1) = (x(*i0), y(*v0), x(*i1), y(*v1));
        let steps = 8;
        for s in (0..steps).step_by(2) {
            let a = s as f64 / steps as f64;
            let b = (s + 1) as f64 / steps as f64;
            dashes.push(format!(
                "M {:.2} {:.2} L {:.2} {:.2}",
                x0 + (x1 - x0) * a,
                y0 + (y1 - y0) * a,
                x0 + (x1 - x0) * b,
                y0 + (y1 - y0) * b
            ));
        }
    }
    out.second = dashes.join(" ");
    out.high = words(hi);
    out.low = words(lo);
    let list = |f: &dyn Fn(&Day) -> Option<f64>| {
        days.iter()
            .filter_map(|d| f(d).map(|v| format!("{} on {}", words(v), d.when)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut spoken = format!(
        "{main_name}: {}. Lowest {}, highest {}.",
        list(&|d| Some(d.main)),
        words(lo),
        words(hi)
    );
    if !seconds.is_empty() {
        spoken.push_str(&format!(" {second_name}: {}.", list(&|d| d.second)));
    }
    out.spoken = spoken;
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn one_day_and_none() {
        let w = |v: f64| format!("{v:.1}");
        let one = band_chart(
            "Average",
            "Cheapest",
            &[Day {
                when: "1 Dec".into(),
                main: 1.0,
                low: 1.0,
                high: 1.0,
                second: None,
            }],
            &w,
        );
        assert_eq!(one.main, "M 50.00 50.00");
        assert!(one.second.is_empty());
        let none = band_chart("Average", "Cheapest", &[], &w);
        assert!(none.main.is_empty() && !none.spoken.is_empty());
    }
}
