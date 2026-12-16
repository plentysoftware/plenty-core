//! What the calendar pieces show (`ui/calendar.slint`; Plenty Calendar design handover 1.0.0 §12 items 1 and 2,
//! branch `calendar-core`): a month's days from the region's first day of the week, side-by-side lanes for events
//! that overlap in the week grid, all-day rows, the weekday letters and the title that shortens rather than being cut
//! off. Plain rules, no phone; days are (year, month, day) and the week starts on `first` (1 = Sunday .. 7 =
//! Saturday, as `Region::first_day`).
//!
//! ```
//! use plenty_ui::calendar::{month_days, letters};
//! // December 2026 from Monday: Monday 30 November is first, 35 days
//! let days = month_days(2026, 12, 2, (2026, 12, 14));
//! assert_eq!(days.len(), 35);
//! assert_eq!((days[0].month, days[0].day, days[0].in_month), (11, 30, false));
//! assert!(days[14].today);
//! assert_eq!(letters(2), ["M", "T", "W", "T", "F", "S", "S"]);
//! ```

/// One day in a month grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// The year.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u32,
    /// The day of the month.
    pub day: u32,
    /// It's in the month shown (not the last or next month's).
    pub in_month: bool,
    /// It's today.
    pub today: bool,
    /// Saturday or Sunday.
    pub weekend: bool,
    /// 1 = Sunday .. 7 = Saturday.
    pub weekday: u32,
}

/// Days since 1 January 1970 (Howard Hinnant's `days_from_civil`).
pub fn day_number(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The day from its number.
pub fn from_number(n: i64) -> (i32, u32, u32) {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((y + i64::from(m <= 2)) as i32, m as u32, d as u32)
}

/// 1 = Sunday .. 7 = Saturday.
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    // 1 January 1970 was a Thursday (5)
    ((day_number(y, m, d) + 4).rem_euclid(7) + 1) as u32
}

/// The days in a month.
pub fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m >= 12 { (y + 1, 1) } else { (y, m + 1) };
    (day_number(ny, nm, 1) - day_number(y, m.clamp(1, 12), 1)) as u32
}

/// A month's grid: from the first day of the week on or before the 1st, whole weeks (5 or 6 rows) to its end.
pub fn month_days(year: i32, month: u32, first: u32, today: (i32, u32, u32)) -> Vec<Cell> {
    let month = month.clamp(1, 12);
    let start = day_number(year, month, 1);
    let back = (i64::from(weekday(year, month, 1)) - i64::from(first.clamp(1, 7))).rem_euclid(7);
    let total = back + i64::from(days_in_month(year, month));
    let rows = (total + 6) / 7;
    let today_n = day_number(today.0, today.1, today.2);
    (0..rows * 7)
        .map(|i| {
            let n = start - back + i;
            let (y, m, d) = from_number(n);
            let wd = weekday(y, m, d);
            Cell {
                year: y,
                month: m,
                day: d,
                in_month: m == month,
                today: n == today_n,
                weekend: wd == 1 || wd == 7,
                weekday: wd,
            }
        })
        .collect()
}

/// The weekday letters from the first day of the week.
pub fn letters(first: u32) -> Vec<&'static str> {
    const L: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
    (0..7)
        .map(|i| {
            L.get(((first.clamp(1, 7) - 1 + i) % 7) as usize)
                .copied()
                .unwrap_or("")
        })
        .collect()
}

/// The short weekday names from the first day of the week ("Mon").
pub fn short_names(first: u32) -> Vec<&'static str> {
    const N: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    (0..7)
        .map(|i| {
            N.get(((first.clamp(1, 7) - 1 + i) % 7) as usize)
                .copied()
                .unwrap_or("")
        })
        .collect()
}

/// The ISO week number of a day (Month's week numbers).
pub fn iso_week(y: i32, m: u32, d: u32) -> u32 {
    let n = day_number(y, m, d);
    // Monday 1 .. Sunday 7
    let iso_wd = (n + 3).rem_euclid(7) + 1;
    let thursday = n - iso_wd + 4;
    let (ty, _, _) = from_number(thursday);
    ((thursday - day_number(ty, 1, 1)) / 7 + 1) as u32
}

/// Side-by-side lanes for events in one day column: for each (start, end), its lane and how many lanes its group of
/// overlapping events needs. Events that only touch (one ends as the next starts) don't overlap.
pub fn lanes(items: &[(i64, i64)]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items.get(i).map(|x| (x.0, -x.1)).unwrap_or((0, 0)));
    let mut out = vec![(0usize, 1usize); items.len()];
    let mut group: Vec<usize> = Vec::new();
    let mut lane_ends: Vec<i64> = Vec::new();
    let mut group_end = i64::MIN;
    let close =
        |group: &mut Vec<usize>, lane_ends: &mut Vec<i64>, out: &mut Vec<(usize, usize)>| {
            let n = lane_ends.len().max(1);
            for &g in group.iter() {
                if let Some(o) = out.get_mut(g) {
                    o.1 = n;
                }
            }
            group.clear();
            lane_ends.clear();
        };
    for i in order {
        let Some(&(s, e)) = items.get(i) else {
            continue;
        };
        let e = e.max(s + 1);
        if s >= group_end && !group.is_empty() {
            close(&mut group, &mut lane_ends, &mut out);
        }
        let lane = match lane_ends.iter().position(|&end| end <= s) {
            Some(l) => {
                if let Some(x) = lane_ends.get_mut(l) {
                    *x = e;
                }
                l
            }
            None => {
                lane_ends.push(e);
                lane_ends.len() - 1
            }
        };
        if let Some(o) = out.get_mut(i) {
            o.0 = lane;
        }
        group.push(i);
        group_end = if group.len() == 1 {
            e
        } else {
            group_end.max(e)
        };
    }
    close(&mut group, &mut lane_ends, &mut out);
    out
}

/// Rows for all-day events across a week: each (first column, last column) gets the first row where it fits.
pub fn all_day_rows(spans: &[(usize, usize)]) -> (Vec<usize>, usize) {
    let mut rows: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut out = Vec::with_capacity(spans.len());
    for &(a, b) in spans {
        let (a, b) = (a.min(b), a.max(b));
        let row = rows
            .iter()
            .position(|r| r.iter().all(|&(x, y)| b < x || a > y))
            .unwrap_or(rows.len());
        if row == rows.len() {
            rows.push(Vec::new());
        }
        if let Some(r) = rows.get_mut(row) {
            r.push((a, b));
        }
        out.push(row);
    }
    (out, rows.len())
}

/// The title that fits: the long one ("Monday 14 December 2026") when it fits in `room` characters, else the short
/// one ("Mon 14 Dec 2026"), never cut off.
pub fn fit<'a>(long: &'a str, short: &'a str, room: usize) -> &'a str {
    if long.chars().count() <= room {
        long
    } else {
        short
    }
}

/// How many characters fit in a width at a font size (both in px), roughly (an average character is 0.55 of the
/// size), for [`fit`].
pub fn room(width_px: f32, font_px: f32) -> usize {
    if font_px <= 0.0 {
        return 0;
    }
    (width_px / (font_px * 0.55)).max(0.0) as usize
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn days_both_ways() {
        for n in [-1000, 0, 20_801, 50_000] {
            let (y, m, d) = from_number(n);
            assert_eq!(day_number(y, m, d), n);
        }
        assert_eq!(weekday(2026, 12, 14), 2);
        assert_eq!(days_in_month(2028, 2), 29);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn a_month_from_sunday() {
        let d = month_days(2026, 2, 1, (2026, 2, 1));
        assert_eq!(d.len(), 28);
        assert!(d[0].today && d[0].in_month && d[0].weekend);
        let six = month_days(2026, 8, 2, (2026, 1, 1));
        assert_eq!(six.len(), 42);
        assert_eq!(letters(1), ["S", "M", "T", "W", "T", "F", "S"]);
        assert_eq!(short_names(2)[0], "Mon");
    }

    #[test]
    fn week_numbers() {
        assert_eq!(iso_week(2026, 12, 14), 51);
        assert_eq!(iso_week(2027, 1, 1), 53);
        assert_eq!(iso_week(2026, 1, 1), 1);
    }

    #[test]
    fn overlapping_events_share_the_width() {
        let l = lanes(&[(540, 600), (570, 630), (600, 660), (700, 720)]);
        assert_eq!(l[0], (0, 2));
        assert_eq!(l[1], (1, 2));
        assert_eq!(l[2], (0, 2));
        assert_eq!(l[3], (0, 1));
        assert!(lanes(&[]).is_empty());
    }

    #[test]
    fn all_day_rows_stack() {
        let (rows, n) = all_day_rows(&[(0, 2), (1, 1), (3, 4), (0, 6)]);
        assert_eq!(rows, vec![0, 1, 0, 2]);
        assert_eq!(n, 3);
    }

    #[test]
    fn the_title_shortens() {
        assert_eq!(
            fit("Monday 14 December 2026", "Mon 14 Dec 2026", 30),
            "Monday 14 December 2026"
        );
        assert_eq!(
            fit("Monday 14 December 2026", "Mon 14 Dec 2026", 16),
            "Mon 14 Dec 2026"
        );
        assert!(room(300.0, 20.0) > 20);
    }
}
