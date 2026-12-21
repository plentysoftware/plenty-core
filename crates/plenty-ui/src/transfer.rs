//! Transfer between devices and What's stored, answered the same way in every app (Plenty Core 0.32.0).
//!
//! Before 0.32.0 the Transfer page's buttons and Your data's What's stored reached each app as loose action words
//! (`move_save`, `move_nearby`…), and seven apps never answered them, so the rows did nothing (the alignment findings,
//! 17 Dec 2026). Now [`crate::shared::Nav::tap`] gives `Tapped::Move(`[`Move`]`)`, which every app's compiler asks
//! for, and this module holds what is the same everywhere: what each button means, and What's stored's words.
//!
//! What each one does (Plenty Price Tracker's `more.rs` is the model):
//! - [`Move::Save`]: the Export everything file, saved where the person chooses (the phone's `save_file`).
//! - [`Move::Share`]: the same file through Android's share sheet (`share_files`).
//! - [`Move::Nearby`]: the same file offered once over the Wi-Fi (`plenty_backup::lan::send`), its code shown with
//!   [`crate::qr::rgba`] for the other device to scan; the code closes once it's fetched.
//! - [`Move::FromFile`]: a file picked (`pick_file`) and brought in as Your data's Bring in does.
//! - [`Move::Scan`]: the camera reads the other device's code (`scan_code`), `plenty_backup::lan::Offer::parse` and
//!   `lan::receive` fetch it, and it's brought in as a file would be.
//! - [`Move::WhatsStored`]: a dialog with [`whats_stored`]'s title and words, and OK.
//!
//! From Plenty Connect (Plenty Core 0.34.1, plan 1.8) is the In section's third row, in an app with Plenty Connect and
//! the Wi-Fi that answers it: the app calls [`offer_from_connect`]`(true)` once, and the row comes as
//! `Tapped::Action(`[`FROM_CONNECT_ID`]`)` (not a new [`Move`], so every app still compiles). Its answer: the backup
//! copies the server keeps for the person (`plenty_sync`'s `Client::backups`), shown with [`from_connect_lines`] in
//! the one centred menu, newest first; the one chosen fetched (`Client::fetch_backup`) to a file and brought in as a
//! file would be, through the usual password step. With none (or a server without `backups-person`), the message
//! `plenty_core_backups_from_connect_none`.
//!
//! ```
//! use plenty_ui::transfer::{size_words, Move};
//! assert_eq!(Move::from_id("move_nearby"), Some(Move::Nearby));
//! assert_eq!(Move::Nearby.id(), "move_nearby");
//! assert_eq!(Move::from_id("backup_now"), None);
//! assert_eq!(size_words(1_260_000), "1.3 MB");
//! assert_eq!(size_words(1_001), "2 KB");
//! ```

use std::cell::Cell;
use std::path::Path;

use crate::words::word;

/// From Plenty Connect's row id on Transfer between devices: it comes to the app as `Tapped::Action` with this.
pub const FROM_CONNECT_ID: &str = "move_from_connect";

thread_local! {
    static FROM_CONNECT: Cell<bool> = const { Cell::new(false) };
}

/// The app answers From Plenty Connect (see the module): Transfer between devices shows the row from now on (only in
/// an app with Plenty Connect and the Wi-Fi). Off until an app says so, so no app shows a row it doesn't answer.
///
/// ```
/// use plenty_ui::transfer::{from_connect_offered, offer_from_connect};
/// assert!(!from_connect_offered());
/// offer_from_connect(true);
/// assert!(from_connect_offered());
/// ```
pub fn offer_from_connect(on: bool) {
    FROM_CONNECT.with(|f| f.set(on));
}

/// Whether the app answers From Plenty Connect ([`offer_from_connect`]).
pub fn from_connect_offered() -> bool {
    FROM_CONNECT.with(Cell::get)
}

/// One of Transfer between devices' buttons, or Your data's What's stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Save to a folder: everything, to a file where the person chooses.
    Save,
    /// Share: everything, through Android's share sheet.
    Share,
    /// Send to a device nearby: everything, once over the Wi-Fi, with a code to scan.
    Nearby,
    /// From a file: a file picked and brought in.
    FromFile,
    /// Scan another device's code: what it offers, fetched and brought in.
    Scan,
    /// What's stored: how much the app keeps on the phone, and where.
    WhatsStored,
}

impl Move {
    /// All of them, in the order they're on the page.
    pub const ALL: [Move; 6] = [
        Move::Save,
        Move::Share,
        Move::Nearby,
        Move::FromFile,
        Move::Scan,
        Move::WhatsStored,
    ];

    /// The row's id, as apps answered it before 0.32.0 (`move_save`…, `whats_stored`).
    pub fn id(self) -> &'static str {
        match self {
            Move::Save => "move_save",
            Move::Share => "move_share",
            Move::Nearby => "move_nearby",
            Move::FromFile => "move_from_file",
            Move::Scan => "move_scan",
            Move::WhatsStored => "whats_stored",
        }
    }

    /// The one with this row id, or None.
    pub fn from_id(id: &str) -> Option<Move> {
        Move::ALL.into_iter().find(|m| m.id() == id)
    }
}

/// The bytes of every file in a folder and the folders in it (links not followed; 0 when it isn't there).
pub fn folder_bytes(dir: &Path) -> u64 {
    let Ok(list) = std::fs::read_dir(dir) else {
        return 0;
    };
    list.flatten()
        .map(|e| match std::fs::symlink_metadata(e.path()) {
            Ok(m) if m.is_dir() => folder_bytes(&e.path()),
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

/// A size in words: "1.3 MB" from a million bytes up, else whole KB, rounded up ("2 KB"; "0 KB" for nothing).
pub fn size_words(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{} KB", bytes.div_ceil(1000))
    }
}

/// What's stored's dialog: its title and words. `dir` is the app's own private folder on the phone (its `cache`
/// folder is counted apart); `own` are the app's own lines ("12 recipes", "3 in the recycle bin"), each on a line of
/// its own, between the intro and the sizes. Without a folder only the intro and the app's lines are said.
pub fn whats_stored(dir: Option<&Path>, own: &[String]) -> (String, String) {
    let mut body = word("plenty_stored_intro").to_string();
    if !own.is_empty() {
        body.push_str("\n\n");
        body.push_str(&own.join("\n"));
    }
    if let Some(dir) = dir {
        let cache = folder_bytes(&dir.join("cache"));
        let files = folder_bytes(dir).saturating_sub(cache);
        body.push_str(&format!(
            "\n\n{}: {} · {}: {}",
            word("plenty_stored_files"),
            size_words(files),
            word("plenty_stored_cache"),
            size_words(cache)
        ));
    }
    (word("plenty_whats_stored").to_string(), body)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_move_goes_both_ways() {
        for m in Move::ALL {
            assert_eq!(Move::from_id(m.id()), Some(m));
        }
        assert_eq!(Move::from_id("move"), None, "the page itself opens");
    }

    #[test]
    fn whats_stored_counts_files_and_cache_apart() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("store.db"), vec![0u8; 3_000]).unwrap();
        std::fs::create_dir_all(dir.path().join("cache/pictures")).unwrap();
        std::fs::write(dir.path().join("cache/pictures/a.png"), vec![0u8; 1_500]).unwrap();
        let (title, body) = whats_stored(Some(dir.path()), &["12 recipes".into()]);
        assert_eq!(title, "What's stored");
        assert!(body.starts_with(word("plenty_stored_intro")));
        assert!(body.contains("\n\n12 recipes\n\n"));
        assert!(body.ends_with("Files: 3 KB · Cache: 2 KB"), "{body}");
        let (_, plain) = whats_stored(None, &[]);
        assert_eq!(plain, word("plenty_stored_intro"));
        assert_eq!(folder_bytes(&dir.path().join("not there")), 0);
    }
}

/// "From Plenty Connect" in Bring in (Plenty Core 0.34.0, plan 1.8): each backup copy the server keeps for you, newest
/// first, as one line ("Old Pixel · 3 days ago · 1.3 MB"); the row's title, its words, and the words when there are
/// none. The copies stay sealed: the usual password step opens the one chosen. Empty when the server lacks
/// `backups-person` (then the row is hidden).
pub fn from_connect_lines(
    list: &[plenty_sync::files::ServerBackup],
    now_ms: i64,
) -> Vec<(String, String)> {
    list.iter()
        .map(|b| {
            let device = if b.this_device || b.device.trim().is_empty() {
                word("plenty_core_backups_this_device").to_string()
            } else {
                b.device.clone()
            };
            let when = crate::settings::ago(b.when, now_ms);
            (
                b.id.clone(),
                format!(
                    "{} · {}",
                    crate::words::fill("plenty_core_backups_from_connect_row", &[&device, &when]),
                    size_words(b.size)
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod from_connect_tests {
    use super::*;

    #[test]
    fn each_copy_in_one_line() {
        let list = vec![plenty_sync::files::ServerBackup {
            id: "b_1".into(),
            device: "Old Pixel".into(),
            when: 0,
            size: 1_260_000,
            this_device: false,
        }];
        let lines = from_connect_lines(&list, 3 * 24 * 60 * 60 * 1000);
        assert_eq!(
            lines,
            vec![(
                "b_1".to_string(),
                "Old Pixel · 3 days ago · 1.3 MB".to_string()
            )]
        );
        assert!(from_connect_lines(&[], 0).is_empty());
    }
}
