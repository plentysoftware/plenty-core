//! The recycle bin every app has (the Standard's §5.3; the Kotlin `PlentyBin`): deleted things wait 30 days, then
//! go for good. Each shows when it was deleted and how many days it has left.

use crate::words::fill;

/// Days something waits in the bin.
pub const DAYS: i64 = 30;
const DAY_MS: i64 = 24 * 3_600_000;

/// Days left for something deleted at `deleted_at` (ms), never below 0.
///
/// ```
/// assert_eq!(plenty_ui::bin::days_left(0, 0), 30);
/// assert_eq!(plenty_ui::bin::days_left(0, 31 * 86_400_000), 0);
/// ```
pub fn days_left(deleted_at: i64, now: i64) -> i64 {
    (DAYS - (now - deleted_at) / DAY_MS).max(0)
}

/// (year, month, day, hour, minute) for `ms` since 1970, `offset_minutes` from UTC (the phone's time zone).
pub fn local_parts(ms: i64, offset_minutes: i64) -> (i32, u32, u32, u32, u32) {
    let t = ms.div_euclid(60_000) + offset_minutes;
    let (days, mins) = (t.div_euclid(1440), t.rem_euclid(1440));
    // days since 1970-01-01 to a date (Howard Hinnant's civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y as i32,
        m as u32,
        d as u32,
        (mins / 60) as u32,
        (mins % 60) as u32,
    )
}

/// A time of day, 12- or 24-hour ("3:05 pm", "15:05").
pub fn show_time(hour: u32, minute: u32, h24: bool) -> String {
    if h24 {
        format!("{hour:02}:{minute:02}")
    } else {
        let h = if hour.is_multiple_of(12) {
            12
        } else {
            hour % 12
        };
        format!("{h}:{minute:02} {}", if hour < 12 { "am" } else { "pm" })
    }
}

/// The line under a thing in the bin: when it was deleted, and the days it has left.
pub fn line(
    deleted_at: i64,
    now: i64,
    offset_minutes: i64,
    date_format: &str,
    h24: bool,
) -> String {
    let (y, m, d, hh, mm) = local_parts(deleted_at, offset_minutes);
    let when = format!(
        "{} {}",
        crate::settings::show_date(date_format, (y, m, d)),
        show_time(hh, mm, h24)
    );
    format!(
        "{when} · {}",
        fill(
            "plenty_bin_days_left",
            &[&days_left(deleted_at, now).to_string()]
        )
    )
}

/// Every word the bin page shows, filled in (Plenty Core 0.11.0), so no app picks the wrong one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// "Recycle bin".
    pub title: String,
    /// The header card's line ("Deleted things stay here for 30 days…").
    pub explain: String,
    /// When it's empty ("The recycle bin is empty.").
    pub nothing: String,
    /// The red row at the bottom ("Empty bin").
    pub empty: String,
    /// On each thing ("Bring it back").
    pub restore: String,
    /// The switch ("Use the recycle bin") and its line.
    pub use_label: String,
    /// The switch's line.
    pub use_info: String,
    /// "Export the bin".
    pub export: String,
}

/// The bin page's words.
///
/// ```
/// let w = plenty_ui::bin::words();
/// assert!(w.explain.contains("30 days"));
/// assert_eq!(w.nothing, "The recycle bin is empty.");
/// assert_eq!(w.empty, "Empty bin");
/// ```
pub fn words() -> Words {
    let w = |k: &str| crate::words::word(k).to_string();
    Words {
        title: w("plenty_bin"),
        explain: fill("plenty_bin_info", &[&DAYS.to_string()]),
        nothing: w("plenty_bin_nothing"),
        empty: w("plenty_bin_empty"),
        restore: w("plenty_bin_restore"),
        use_label: w("plenty_core_bin_use"),
        use_info: w("plenty_core_bin_use_info"),
        export: w("plenty_core_bin_export"),
    }
}

/// A dialog's words: (title, words, the red button, Cancel).
pub type Ask = (String, String, String, String);

/// Turning the bin off asks once (Standard 3.1.0 §6.5).
pub fn turn_off() -> Ask {
    (
        crate::words::word("plenty_core_bin_off_title").to_string(),
        crate::words::word("plenty_core_bin_off_body").to_string(),
        crate::words::word("plenty_core_bin_off_yes").to_string(),
        crate::words::word("cancel").to_string(),
    )
}

/// Something gone for good asks once: Empty bin, deleting with the bin off, discarding what was never saved.
///
/// ```
/// let (title, body, yes, _) = plenty_ui::bin::for_good("Shopping");
/// assert_eq!(title, "Delete for good?");
/// assert!(body.contains("“Shopping”"));
/// assert_eq!(yes, "Delete");
/// ```
pub fn for_good(name: &str) -> Ask {
    (
        crate::words::word("plenty_core_delete_for_good_title").to_string(),
        fill("plenty_core_delete_for_good_body", &[name]),
        crate::words::word("plenty_core_delete").to_string(),
        crate::words::word("cancel").to_string(),
    )
}

/// Empty bin's question with its count (Plenty Core 0.34.9; Declan's phone, 26 Dec 2026): (title, words, the red
/// button, Cancel). The same family confirm for deleting what's chosen in the bin for good.
///
/// ```
/// let (title, body, yes, _) = plenty_ui::bin::empty_sure(3000);
/// assert_eq!(title, "Empty bin");
/// assert_eq!(body, "Delete 3,000 items for good? You can't bring them back.");
/// assert_eq!(yes, "Delete for good");
/// assert_eq!(plenty_ui::bin::empty_sure(1).1, "Delete 1 item for good? You can't bring it back.");
/// ```
pub fn empty_sure(count: usize) -> Ask {
    let body = if count == 1 {
        crate::words::word("plenty_core_bin_empty_one").to_string()
    } else {
        fill(
            "plenty_core_bin_empty_many",
            &[&crate::bulk::grouped(count)],
        )
    };
    (
        crate::words::word("plenty_bin_empty").to_string(),
        body,
        crate::words::word("plenty_core_bin_delete_chosen").to_string(),
        crate::words::word("cancel").to_string(),
    )
}

/// The message while chosen things come back: "Bringing back 400 of 3,000…".
///
/// ```
/// assert_eq!(plenty_ui::bin::restoring(400, 3000), "Bringing back 400 of 3,000…");
/// assert_eq!(plenty_ui::bin::restored(3000), "3,000 brought back");
/// ```
pub fn restoring(done: usize, of: usize) -> String {
    let n = crate::bulk::grouped(done);
    let m = crate::bulk::grouped(of.max(done));
    fill("plenty_core_bin_restoring", &[&n, &m])
}

/// The message once they're back: "3,000 brought back".
pub fn restored(done: usize) -> String {
    fill("plenty_core_bin_restored", &[&crate::bulk::grouped(done)])
}

/// Something another service holds (a Jellyfin playlist, a file in a cloud, a Home Assistant list item, an event in
/// a phone account's calendar): where it lives, that deleting it affects everyone using it there, and that the app
/// can't bring it back.
///
/// ```
/// let (title, body, _, _) = plenty_ui::bin::elsewhere("Road trip", "Jellyfin", "Plenty Music");
/// assert_eq!(title, "Delete it from Jellyfin?");
/// assert!(body.contains("Plenty Music can't bring it back"));
/// ```
pub fn elsewhere(name: &str, place: &str, app: &str) -> Ask {
    (
        fill("plenty_core_delete_elsewhere_title", &[place]),
        fill("plenty_core_delete_elsewhere_body", &[name, place, app]),
        crate::words::word("plenty_core_delete").to_string(),
        crate::words::word("cancel").to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_lines() {
        assert_eq!(local_parts(0, 0), (1970, 1, 1, 0, 0));
        // 13 December 2026, 3:05 pm in Sydney (UTC+11)
        let ms = 1_797_134_700_000;
        assert_eq!(local_parts(ms, 660), (2026, 12, 13, 15, 5));
        assert_eq!(
            line(ms, ms + 2 * DAY_MS, 660, "dd/MM/yyyy", false),
            "13/12/2026 3:05 pm · 28 days left"
        );
        assert_eq!(show_time(0, 7, false), "12:07 am");
        assert_eq!(show_time(0, 7, true), "00:07");
    }
}
