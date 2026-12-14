//! Charts that speak (Plenty Core branch `weather-core`; Weather handover §5.3, §5.4, §6.4 and §12 item 2; Budget's
//! Insights and Plants later): a line with bars under it, one slot per step (an hour), scrolling sideways with a
//! dashed marker where a new day starts (`LineBarChart`); a low-to-high bar on a shared scale (`RangeBar`); a thin
//! meter (`Meter`); a row of columns (`ColumnBars`, Weather's rain in the next hour). These are the rules: where
//! each mark goes, and the summary a screen reader hears in place of the picture. The Slint pieces only draw them.
//!
//! ```
//! use plenty_ui::chart::{Chart, Point, draw};
//! let p = |label: &str, v: f64, bar: f64| Point::new(label, label, Some(v), &format!("{v}°"))
//!     .with_bar(bar, &format!("{bar}%"));
//! let c = Chart::new("Temperature", "Chance of rain",
//!     vec![p("Now", 33.0, 10.0), p("2 pm", 34.0, 60.0), p("3 pm", 28.0, 0.0)]);
//! let d = draw(&c);
//! assert!(d.line.starts_with("M 50 "));
//! assert_eq!(d.spoken,
//!     "Temperature: 33° at Now, highest 34° at 2 pm, lowest 28° at 3 pm. Chance of rain: highest 60% at 2 pm.");
//! ```

use crate::words::{fill, word};

/// The drawing's height in its own units (the line sits between 10 and 90, leaving room for the tags above).
pub const HEIGHT: f32 = 100.0;
/// Each slot's width in the drawing's own units.
pub const SLOT: f32 = 100.0;

/// One step of a chart (an hour).
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Its short label under the chart ("2 pm"); shown every [`Chart::label_every`] slots.
    pub label: String,
    /// When it is, as heard ("2 pm Tuesday"): used in the spoken summary.
    pub when: String,
    /// The line's value (none: a gap in the line).
    pub value: Option<f64>,
    /// The value as shown and heard ("34°").
    pub text: String,
    /// The bar under it, 0 to 100 (a chance), if the chart has bars.
    pub bar: Option<f64>,
    /// The bar as heard ("60%").
    pub bar_text: String,
    /// A new day starts here: its name ("Tue 15"), drawn with a dashed line.
    pub day: Option<String>,
}

impl Point {
    /// A point with its label, spoken time, value and value's words.
    pub fn new(label: &str, when: &str, value: Option<f64>, text: &str) -> Point {
        Point {
            label: label.into(),
            when: when.into(),
            value: value.filter(|v| v.is_finite()),
            text: text.into(),
            bar: None,
            bar_text: String::new(),
            day: None,
        }
    }

    /// With a bar (0 to 100) and its words.
    pub fn with_bar(mut self, bar: f64, text: &str) -> Point {
        self.bar = bar.is_finite().then_some(bar.clamp(0.0, 100.0));
        self.bar_text = text.into();
        self
    }

    /// A new day starts at this point.
    pub fn with_day(mut self, day: &str) -> Point {
        self.day = Some(day.into());
        self
    }
}

/// A line chart, with bars under it when its points have them.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    /// The line's name ("Temperature").
    pub name: String,
    /// The bars' name ("Chance of rain"); "" when there are none.
    pub bar_name: String,
    /// The points, one per slot.
    pub points: Vec<Point>,
    /// A label under every this many slots (Weather: every 3 hours).
    pub label_every: usize,
}

impl Chart {
    /// A chart with labels every 3 slots.
    pub fn new(name: &str, bar_name: &str, points: Vec<Point>) -> Chart {
        Chart {
            name: name.into(),
            bar_name: bar_name.into(),
            points,
            label_every: 3,
        }
    }
}

/// A bar: its slot's centre (in the drawing's units) and its height, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// The slot's centre, 0 to `width`.
    pub x: f32,
    /// Its height, 0 (none: a thin stub is drawn) to 1.
    pub height: f32,
}

/// Words at a place on the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// Across, 0 to `width`.
    pub x: f32,
    /// Down, 0 (top) to [`HEIGHT`].
    pub y: f32,
    /// Its words.
    pub text: String,
}

/// A chart worked out for drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// The drawing's width in its own units (slots × [`SLOT`]).
    pub width: f32,
    /// The line as path commands ("M x y L x y …") in a [`HEIGHT`]-high drawing; a gap starts a new "M".
    pub line: String,
    /// The bars.
    pub bars: Vec<Bar>,
    /// The labels under the chart.
    pub labels: Vec<Mark>,
    /// The values written on the line: the highest, the lowest and where each day starts.
    pub tags: Vec<Mark>,
    /// Where each new day starts (`y` unused).
    pub days: Vec<Mark>,
    /// What a screen reader hears in place of the chart.
    pub spoken: String,
}

fn centre(i: usize) -> f32 {
    i as f32 * SLOT + SLOT / 2.0
}

/// Works out where everything goes.
pub fn draw(chart: &Chart) -> Drawn {
    let values: Vec<f64> = chart.points.iter().filter_map(|p| p.value).collect();
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if hi - lo > f64::EPSILON { hi - lo } else { 1.0 };
    let y_of = |v: f64| -> f32 {
        if hi - lo > f64::EPSILON {
            (82.0 - (v - lo) / span * 62.0) as f32
        } else {
            51.0
        }
    };
    let mut line = String::new();
    let mut pen_down = false;
    for (i, p) in chart.points.iter().enumerate() {
        match p.value {
            Some(v) => {
                let cmd = if pen_down { "L" } else { "M" };
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(&format!("{cmd} {} {:.1}", centre(i), y_of(v)));
                pen_down = true;
            }
            None => pen_down = false,
        }
    }
    let bars = chart
        .points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            p.bar.map(|b| Bar {
                x: centre(i),
                height: (b / 100.0) as f32,
            })
        })
        .collect();
    let every = chart.label_every.max(1);
    let labels = chart
        .points
        .iter()
        .enumerate()
        .filter(|(i, _)| i % every == 0)
        .map(|(i, p)| Mark {
            x: centre(i),
            y: HEIGHT,
            text: p.label.clone(),
        })
        .collect();
    let days = chart
        .points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            p.day.as_ref().map(|d| Mark {
                x: i as f32 * SLOT,
                y: 0.0,
                text: d.clone(),
            })
        })
        .collect();
    // the tags: highest, lowest, and each new day's first value, once each
    let first = |want: f64| {
        chart
            .points
            .iter()
            .position(|p| p.value.is_some_and(|v| (v - want).abs() < f64::EPSILON))
    };
    let mut tagged: Vec<usize> = Vec::new();
    if !values.is_empty() {
        tagged.extend(first(hi));
        tagged.extend(first(lo));
    }
    for (i, p) in chart.points.iter().enumerate() {
        if p.day.is_some() && p.value.is_some() {
            tagged.push(i);
        }
    }
    tagged.sort_unstable();
    tagged.dedup();
    let tags = tagged
        .iter()
        .filter_map(|&i| {
            let p = chart.points.get(i)?;
            Some(Mark {
                x: centre(i),
                y: y_of(p.value?) - 6.0,
                text: p.text.clone(),
            })
        })
        .collect();
    Drawn {
        width: chart.points.len() as f32 * SLOT,
        line,
        bars,
        labels,
        tags,
        days,
        spoken: summary(chart),
    }
}

/// The chart in words: where the line starts, its highest and lowest (each with when), then the bars' highest
/// ("Chance of rain: highest 60% at 4 pm.", or "none" when every bar is 0).
pub fn summary(chart: &Chart) -> String {
    let with: Vec<&Point> = chart.points.iter().filter(|p| p.value.is_some()).collect();
    let mut out = String::new();
    if let (Some(start), Some(high), Some(low)) = (
        with.first(),
        with.iter()
            .copied()
            .reduce(|a, b| if b.value > a.value { b } else { a }),
        with.iter()
            .copied()
            .reduce(|a, b| if b.value < a.value { b } else { a }),
    ) {
        out.push_str(&fill(
            "plenty_core_chart_line",
            &[
                &chart.name,
                &start.text,
                &start.when,
                &high.text,
                &high.when,
                &low.text,
                &low.when,
            ],
        ));
    } else {
        out.push_str(&fill("plenty_core_chart_empty", &[&chart.name]));
    }
    let bars: Vec<&Point> = chart.points.iter().filter(|p| p.bar.is_some()).collect();
    if !chart.bar_name.is_empty() && !bars.is_empty() {
        let top = bars
            .iter()
            .copied()
            .reduce(|a, b| if b.bar > a.bar { b } else { a });
        out.push(' ');
        match top {
            Some(t) if t.bar.unwrap_or(0.0) > 0.0 => out.push_str(&fill(
                "plenty_core_chart_bars",
                &[&chart.bar_name, &t.bar_text, &t.when],
            )),
            _ => out.push_str(&fill("plenty_core_chart_bars_none", &[&chart.bar_name])),
        }
    }
    out
}

/// Where a low-to-high bar sits on a shared scale (`RangeBar`; Weather's week: each day's low and high on the
/// week's range): its start and end, 0 to 1. A day with no range still shows a small piece.
///
/// ```
/// assert_eq!(plenty_ui::chart::range(20.0, 30.0, 10.0, 30.0), (0.5, 1.0));
/// ```
pub fn range(low: f64, high: f64, scale_low: f64, scale_high: f64) -> (f32, f32) {
    let span = scale_high - scale_low;
    if !(span.is_finite() && span > 0.0 && low.is_finite() && high.is_finite()) {
        return (0.0, 1.0);
    }
    let f = |v: f64| ((v - scale_low) / span).clamp(0.0, 1.0) as f32;
    let (a, b) = (f(low.min(high)), f(low.max(high)));
    if b - a < 0.04 {
        let m = ((a + b) / 2.0).clamp(0.02, 0.98);
        (m - 0.02, m + 0.02)
    } else {
        (a, b)
    }
}

/// How full a thin meter is, 0 to 1 (`Meter`; Weather's tiles: UV 13 of 11+, humidity 68 of 100).
///
/// ```
/// assert_eq!(plenty_ui::chart::meter(68.0, 100.0), 0.68);
/// assert_eq!(plenty_ui::chart::meter(13.0, 11.0), 1.0);
/// ```
pub fn meter(value: f64, most: f64) -> f32 {
    if most > 0.0 && value.is_finite() {
        (value / most).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// Columns' heights, 0 to 1, on a scale of `most` (`ColumnBars`; Weather's rain in the next hour). A column of
/// nothing still shows as a thin line, so "no rain" reads as a level, not a gap.
///
/// ```
/// assert_eq!(plenty_ui::chart::columns(&[0.0, 1.0, 4.0], 4.0), vec![0.04, 0.25, 1.0]);
/// ```
pub fn columns(values: &[f64], most: f64) -> Vec<f32> {
    values.iter().map(|v| meter(*v, most).max(0.04)).collect()
}

/// The columns in words ("Rain in the next hour: Now none, +15 min 0.2 mm, …"): each label with its words.
pub fn columns_spoken(title: &str, labels: &[&str], texts: &[&str]) -> String {
    let parts: Vec<String> = labels
        .iter()
        .zip(texts.iter())
        .map(|(l, t)| format!("{l} {t}"))
        .collect();
    format!("{title}: {}.", parts.join(", "))
}

/// The words under a chart that scrolls sideways, the first time ("Swipe for 48 hours →").
pub fn swipe_hint(hours: usize) -> String {
    fill("plenty_core_chart_swipe", &[&hours.to_string()])
}

/// The word a screen reader hears for a chart that scrolls ("Chart").
pub fn chart_word() -> &'static str {
    word("plenty_core_chart")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn hour(i: usize, v: Option<f64>, bar: f64) -> Point {
        let label = format!("{i}");
        let mut p = Point::new(
            &label,
            &label,
            v,
            &v.map(|v| format!("{v}°")).unwrap_or_default(),
        )
        .with_bar(bar, &format!("{bar}%"));
        if i == 24 {
            p = p.with_day("Tue 15");
        }
        p
    }

    #[test]
    fn the_line_has_gaps_and_stays_inside() {
        let pts: Vec<Point> = (0..48)
            .map(|i| {
                hour(
                    i,
                    if i == 5 {
                        None
                    } else {
                        Some(20.0 + (i % 7) as f64)
                    },
                    0.0,
                )
            })
            .collect();
        let d = draw(&Chart::new("Temperature", "Chance of rain", pts));
        assert_eq!(d.width, 4800.0);
        assert_eq!(d.line.matches('M').count(), 2, "a gap at hour 5");
        for part in d.line.split(['M', 'L']) {
            let nums: Vec<f32> = part
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            if let [x, y] = nums[..] {
                assert!((0.0..=4800.0).contains(&x));
                assert!((10.0..=90.0).contains(&y), "{y}");
            }
        }
        assert_eq!(d.labels.len(), 16, "every 3 hours");
        assert_eq!(d.days.len(), 1);
        assert_eq!(d.days[0].x, 2400.0);
        assert!(d.tags.len() >= 2);
        assert!(d.spoken.ends_with("Chance of rain: none."), "{}", d.spoken);
    }

    #[test]
    fn flat_and_empty() {
        let flat: Vec<Point> = (0..3).map(|i| hour(i, Some(5.0), 20.0)).collect();
        let d = draw(&Chart::new("Wind", "", flat));
        assert!(d.line.contains("51.0"));
        assert!(!d.spoken.contains("rain"));
        let none: Vec<Point> = (0..3).map(|i| hour(i, None, 0.0)).collect();
        let d = draw(&Chart::new("UV", "", none));
        assert!(d.line.is_empty());
        assert_eq!(d.spoken, "UV: nothing to show yet.");
    }

    #[test]
    fn ranges_meters_columns() {
        assert_eq!(range(25.0, 25.0, 20.0, 30.0), (0.48, 0.52));
        assert_eq!(range(35.0, 15.0, 20.0, 30.0), (0.0, 1.0));
        assert_eq!(range(1.0, 2.0, 5.0, 5.0), (0.0, 1.0));
        assert_eq!(meter(f64::NAN, 10.0), 0.0);
        assert_eq!(meter(1.0, 0.0), 0.0);
        assert_eq!(columns(&[], 1.0), Vec::<f32>::new());
        assert_eq!(
            columns_spoken(
                "Rain in the next hour",
                &["Now", "+15 min"],
                &["none", "0.2 mm"]
            ),
            "Rain in the next hour: Now none, +15 min 0.2 mm."
        );
        assert_eq!(swipe_hint(48), "Swipe for 48 hours →");
    }
}
