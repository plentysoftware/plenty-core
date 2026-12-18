//! The privacy round in one call (Plenty Core 0.33.0; docs/PRIVACY-ROUND.md): offline mode, a proxy or Tor, What
//! this app sent, Is this app genuine?, Share privately and plain file names, the same in every app. Until now each
//! app copied these by hand (Music, Wallet, Recipes, Budget…), and batch A's apps left them off.
//!
//! An app:
//! 1. at the start and before a background job: [`start`] with the app's files folder and its pieces, then
//!    [`apply`] with its [`Shared`] settings;
//! 2. when `plenty_offline` or `plenty_proxy` changes: [`apply`] again (a proxy that can't be used comes back in plain
//!    words, to say);
//! 3. in its Settings' `Ctx`: `privacy: privacy_round::privacy(pieces, genuine, now, offset)` (Is this app genuine? is
//!    [`genuine`] on the phone, asked once);
//! 4. in its Settings action: `if privacy_round::action(id) { return; }` (What this app sent's Clear this list);
//! 5. shares files with `files::share_files` / `share_file` as before: Share privately and plain file names are
//!    applied there ([`prepared`]).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use plenty_ui::privacy::{Pieces, Privacy, SentLine, CLEAR_SENT};
use plenty_ui::shared::Shared;

/// What this app sent's list, in the app's files folder (never synced or sent).
pub const SENT_FILE: &str = "privacy-sent.json";

static DIR: OnceLock<PathBuf> = OnceLock::new();
/// The pieces the app turned on ([`start`]): Share privately and plain names act only in an app that shows them.
static PIECES: Mutex<Option<Pieces>> = Mutex::new(None);
/// (Share privately, plain file names), as last applied: off until the app turns them on and applies its settings.
static SWITCHES: Mutex<(bool, bool)> = Mutex::new((false, false));
/// Lock exports and backups, as last applied (in an app that shows it).
static LOCK_EXPORTS: Mutex<bool> = Mutex::new(false);

/// The app's files folder (`phone.files()`, where What this app sent's list is kept) and the pieces it turns on
/// (the same as its Settings' `Ctx` shows: [`online_pieces`] and its own).
pub fn start(files_dir: Option<PathBuf>, pieces: Pieces) {
    if let Some(d) = files_dir {
        let _ = DIR.set(d);
    }
    if let Ok(mut p) = PIECES.lock() {
        *p = Some(pieces);
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

/// Offline mode and the proxy from the settings, What this app sent's recorder, and the sharing switches: at the
/// start, when they change, and before a background job. A proxy that can't be used is refused: its problem, in
/// plain words, to say.
pub fn apply(shared: &Shared) -> Option<String> {
    let pieces = PIECES.lock().ok().and_then(|p| *p).unwrap_or_default();
    if let Ok(mut s) = SWITCHES.lock() {
        *s = (
            pieces.share_privately && shared.share_privately,
            pieces.plain_names && shared.plain_names,
        );
    }
    if let Ok(mut l) = LOCK_EXPORTS.lock() {
        *l = pieces.lock_exports && shared.lock_exports;
    }
    let problem = plenty_sync::outside::set(shared.offline, &shared.proxy)
        .err()
        .map(|e| e.to_string());
    plenty_sync::outside::set_recorder(DIR.get().map(|d| {
        let p = d.join(SENT_FILE);
        Box::new(move |address: &str| {
            let _ = plenty_privacy::sent::record_in(&p, address, now_ms());
        }) as Box<dyn Fn(&str) + Send + Sync>
    }));
    problem
}

/// (Share privately, plain file names), as last applied (both off in an app that doesn't show them).
pub fn share_switches() -> (bool, bool) {
    SWITCHES.lock().map(|s| *s).unwrap_or((false, false))
}

/// Whether exports and backups are locked now (Lock exports and backups is on, in an app that shows it): ask for a
/// password, then [`lock_file`].
pub fn lock_exports() -> bool {
    LOCK_EXPORTS.lock().map(|l| *l).unwrap_or(false)
}

/// Locks an export (Your data's Choose what to export, Export everything, a backup) with a password in the open age
/// format, streamed: `file.zip` becomes `file.zip.age` beside it, and the unlocked one is removed. Gives the locked
/// file; the problem in plain words when it couldn't (the unlocked one is then kept).
pub fn lock_file(path: &Path, password: &str) -> Result<PathBuf, String> {
    if password.is_empty() {
        return Err(plenty_privacy::PrivacyError::NoPassword.to_string());
    }
    let name = plenty_privacy::lock::locked_name(&file_name(path));
    let to = path.with_file_name(name);
    let done = (|| -> Result<(), plenty_privacy::PrivacyError> {
        let input = std::fs::File::open(path)?;
        let output = std::fs::File::create(&to)?;
        plenty_privacy::lock::lock(
            password,
            std::io::BufReader::new(input),
            std::io::BufWriter::new(output),
        )?;
        Ok(())
    })();
    match done {
        Ok(()) => {
            let _ = std::fs::remove_file(path);
            Ok(to)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&to);
            Err(e.to_string())
        }
    }
}

/// What this app sent's Clear this list.
pub fn clear_sent() {
    if let Some(d) = DIR.get() {
        let _ = std::fs::remove_file(d.join(SENT_FILE));
    }
}

/// A Settings action the privacy round answers itself (Clear this list): true when it was one.
pub fn action(id: &str) -> bool {
    if id == CLEAR_SENT {
        clear_sent();
        true
    } else {
        false
    }
}

/// What Settings › Privacy and security and About show of the privacy round: the app's `pieces`, Is this app
/// genuine? (`genuine`, None for no row), and What this app sent, with now and the phone's offset from UTC (ms).
pub fn privacy(pieces: Pieces, genuine: Option<bool>, now: i64, offset: i64) -> Privacy {
    let sent = DIR
        .get()
        .map(|d| plenty_privacy::sent::SentLog::load(&d.join(SENT_FILE)).summary())
        .unwrap_or_default()
        .into_iter()
        .map(|x| SentLine {
            host: x.host,
            times: x.times,
            last: x.last,
        })
        .collect();
    Privacy {
        pieces,
        genuine,
        sent,
        now: (now, offset),
    }
}

/// The pieces every app that goes online turns on (offline mode, a proxy or Tor, What this app sent), with Share
/// privately and plain file names when it shares files. Apps add their own (rough location, clipboard, private
/// notifications, lock exports, keep for).
///
/// ```
/// let p = plenty_shell::privacy_round::online_pieces(true);
/// assert!(p.offline && p.proxy && p.sent && p.share_privately && p.plain_names);
/// assert!(!plenty_shell::privacy_round::online_pieces(false).share_privately);
/// ```
pub fn online_pieces(shares_files: bool) -> Pieces {
    Pieces {
        offline: true,
        proxy: true,
        sent: true,
        share_privately: shares_files,
        plain_names: shares_files,
        ..Pieces::default()
    }
}

/// Files about to be shared, as the switches say: with Share privately, a copy with the hidden details (location,
/// camera, author) taken out; with plain file names, named `photo-1.jpg`, `document-1.pdf`… Copies go beside the
/// originals (the shared folder, swept after a day); a file that can't be cleaned goes as it is. Each with its type.
pub fn prepared(files: &[(PathBuf, String)]) -> Vec<(PathBuf, String)> {
    let (private, plain) = share_switches();
    prepared_with(files, private, plain)
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// [`prepared`] with the switches given.
pub fn prepared_with(
    files: &[(PathBuf, String)],
    private: bool,
    plain: bool,
) -> Vec<(PathBuf, String)> {
    if !private && !plain {
        return files.to_vec();
    }
    let originals: Vec<String> = files.iter().map(|(p, _)| file_name(p)).collect();
    let refs: Vec<&str> = originals.iter().map(String::as_str).collect();
    let names = if plain {
        plenty_privacy::names::plain_names(&refs)
    } else {
        originals.clone()
    };
    files
        .iter()
        .zip(names)
        .map(|((path, mime), name)| {
            let Some(dir) = path.parent() else {
                return (path.clone(), mime.clone());
            };
            // in a folder of its own, so a plain name never meets another file's
            let folder = dir.join(format!("shared-{}", now_ms()));
            if std::fs::create_dir_all(&folder).is_err() {
                return (path.clone(), mime.clone());
            }
            let to = folder.join(&name);
            let ok = if private {
                plenty_privacy::strip::strip_file(path, &to, &file_name(path)).is_ok()
            } else {
                std::fs::copy(path, &to).is_ok()
            };
            if ok {
                (to, mime.clone())
            } else {
                (path.clone(), mime.clone())
            }
        })
        .collect()
}

/// Is this app genuine? (About): Some(true) signed with the Plenty app key alone, Some(false) not Plenty Software's
/// own build, None when the phone didn't say.
#[cfg(target_os = "android")]
pub fn genuine(phone: &crate::phone::Phone) -> Option<bool> {
    match plenty_privacy::genuine::verdict(&crate::signer::digests(phone)) {
        plenty_privacy::genuine::Genuine::Yes => Some(true),
        plenty_privacy::genuine::Genuine::NotOurs => Some(false),
        plenty_privacy::genuine::Genuine::Unknown => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn files_go_with_plain_names_and_without_hidden_details() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("IMG_20261214_183012.jpg");
        let b = dir.path().join("Sam's tax return.pdf");
        std::fs::write(&a, b"not really a picture").unwrap();
        std::fs::write(&b, b"%PDF-1.4 not really").unwrap();
        let files = vec![
            (a.clone(), "image/jpeg".to_string()),
            (b.clone(), "application/pdf".to_string()),
        ];
        assert_eq!(
            prepared_with(&files, false, false),
            files,
            "both off: as they are"
        );
        let out = prepared_with(&files, false, true);
        assert_eq!(file_name(&out[0].0), "photo-1.jpg");
        assert_eq!(file_name(&out[1].0), "document-1.pdf");
        assert_eq!(out[1].1, "application/pdf");
        assert_eq!(std::fs::read(&out[0].0).unwrap(), b"not really a picture");
        // a picture that can't be cleaned still goes, as it is or as a plain copy
        let private = prepared_with(&files, true, false);
        assert_eq!(private.len(), 2);
        assert!(private.iter().all(|(p, _)| p.exists()));
        assert!(a.exists() && b.exists(), "the originals stay");
    }

    #[test]
    fn an_export_locks_in_the_age_format() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("Plenty Notes.zip");
        std::fs::write(&f, b"our things").unwrap();
        assert!(lock_file(&f, "").is_err(), "no password");
        assert!(f.exists());
        let locked = lock_file(&f, "kettle reef harbour").unwrap();
        assert_eq!(file_name(&locked), "Plenty Notes.zip.age");
        assert!(!f.exists(), "the unlocked copy goes");
        let bytes = std::fs::read(&locked).unwrap();
        assert!(plenty_privacy::lock::is_locked(&bytes));
        assert!(
            !lock_exports(),
            "off until an app that shows it turns it on"
        );
    }

    #[test]
    fn clear_this_list_is_answered_here() {
        assert_eq!(
            share_switches(),
            (false, false),
            "off until the app turns them on"
        );
        assert!(action(CLEAR_SENT));
        assert!(!action("something_else"));
        let p = privacy(online_pieces(false), Some(true), 5, 0);
        assert_eq!(p.genuine, Some(true));
        assert!(p.pieces.offline);
        assert_eq!(p.now, (5, 0));
    }
}
