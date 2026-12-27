//! Scheduled backups (the Kotlin `PlentyBackups`): the app's whole export, daily or weekly, locked with the backup
//! password when one is set, the newest few kept ([`default_keep`]: 7 a day, 4 a week; the person can choose). Deciding is here; the shell runs it on schedule, reaches the
//! folder, and keeps the password sealed by the Keystore.
//!
//! ```
//! use plenty_backup::schedule::{due, Every, DAY};
//! assert!(!due(Every::Daily, 0, DAY - 2 * 60 * 60 * 1000));
//! assert!(due(Every::Daily, 0, DAY - 60 * 60 * 1000));
//! ```

use std::io::{Read, Write};

use crate::BackupError;

/// Kept when backing up once a day, unless the person chose (Declan, 14 December 2026).
pub const KEEP_DAILY: usize = 7;
/// Kept when backing up once a week, unless the person chose.
pub const KEEP_WEEKLY: usize = 4;
/// How often a new install backs up (once a folder is chosen).
pub const DEFAULT_EVERY: Every = Every::Daily;
/// The choices offered for how many to keep.
pub const KEEP_CHOICES: [usize; 7] = [2, 3, 4, 5, 7, 10, 14];
/// The feature a Plenty Connect server lists when it takes a backup copy of any size (streamed; it counts towards
/// the person's storage). Without it the copy is sent whole and only up to [`TO_CONNECT_MAX`].
pub const ANY_SIZE_FEATURE: &str = "backup-any-size";

/// How many to keep: the person's choice when they made one, otherwise 7 for daily and 4 for weekly.
///
/// ```
/// use plenty_backup::schedule::{default_keep, Every};
/// assert_eq!(default_keep(Every::Daily, None), 7);
/// assert_eq!(default_keep(Every::Weekly, None), 4);
/// assert_eq!(default_keep(Every::Weekly, Some(10)), 10);
/// ```
pub fn default_keep(every: Every, chosen: Option<usize>) -> usize {
    match chosen {
        Some(n) if n >= 1 => n.min(100),
        _ => match every {
            Every::Weekly => KEEP_WEEKLY,
            _ => KEEP_DAILY,
        },
    }
}
/// A day, in ms.
pub const DAY: i64 = 24 * 60 * 60 * 1000;
/// A locked file's ending.
pub const LOCKED: &str = ".locked";
/// The biggest backup sent to Plenty Connect (sent whole).
pub const TO_CONNECT_MAX: u64 = 8 * 1024 * 1024;

/// How often.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    /// Never.
    Off,
    /// Every day.
    Daily,
    /// Every week.
    Weekly,
}

impl Every {
    /// The days between backups.
    pub fn days(self) -> i64 {
        match self {
            Every::Off => 0,
            Every::Daily => 1,
            Every::Weekly => 7,
        }
    }

    /// From the name kept on the phone (`OFF`, `DAILY`, `WEEKLY`); anything else is off.
    pub fn from_name(name: &str) -> Every {
        match name {
            "DAILY" => Every::Daily,
            "WEEKLY" => Every::Weekly,
            _ => Every::Off,
        }
    }
}

/// Whether a backup is due (an hour's slack, as the check runs twice a day).
pub fn due(every: Every, last: i64, now: i64) -> bool {
    every != Every::Off && now - last >= every.days() * DAY - 60 * 60 * 1000
}

/// A backup's name: `plenty-budget-2026-12-09-0400.json` (the export's own ending, up to 8 letters). `local` is the
/// phone's local date and time as `yyyy-MM-dd-HHmm`.
///
/// ```
/// assert_eq!(plenty_backup::schedule::name_for("budget", "x.json", "2026-12-09-0400"), "plenty-budget-2026-12-09-0400.json");
/// ```
pub fn name_for(kind: &str, export_name: &str, local: &str) -> String {
    let ending = export_name
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| !e.is_empty() && e.chars().count() <= 8)
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    format!("plenty-{kind}-{local}{ending}")
}

/// Which of the folder's files to remove after a backup: this app's, beyond the newest `keep` (by name, newest
/// first).
pub fn to_remove(names: &[String], kind: &str, keep: usize) -> Vec<String> {
    let start = format!("plenty-{kind}-");
    let mut mine: Vec<&String> = names.iter().filter(|n| n.starts_with(&start)).collect();
    mine.sort_by(|a, b| b.cmp(a));
    mine.into_iter().skip(keep.max(1)).cloned().collect()
}

/// Locks a backup with the backup password as it's written (any size), the same locked file as Kotlin's
/// `PlentyProtect.lockTo`.
pub fn lock(
    password: &str,
    input: &mut impl Read,
    out: &mut impl Write,
) -> Result<(), BackupError> {
    let salt = plenty_crypto::keys::random_bytes(16);
    let prefix = plenty_crypto::keys::random_bytes(7);
    plenty_crypto::locked::lock_stream_with(
        password,
        &salt,
        &prefix,
        plenty_crypto::locked::ROUNDS,
        input,
        out,
    )
    .map_err(|_| BackupError::Lock)
}

/// Where a backup goes, and what stops it, in the shell's words for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// To the folder only.
    Folder,
    /// To the folder and a copy to Plenty Connect.
    FolderAndConnect,
    /// To Plenty Connect only.
    Connect,
}

/// What to do with a backup of `size` bytes, or why not (plain words). `any_size`: the server lists
/// [`ANY_SIZE_FEATURE`], so the copy there has no size limit of its own (it counts towards the person's storage).
pub fn plan(
    has_folder: bool,
    to_connect: bool,
    has_password: bool,
    size: u64,
    any_size: bool,
) -> Result<Plan, &'static str> {
    if !has_folder && !to_connect {
        return Err("Choose a backup folder first, or turn on a copy on Plenty Connect.");
    }
    if !to_connect {
        return Ok(Plan::Folder);
    }
    // only locked, and only when small enough to send whole (bigger ones stay in the folder)
    if !has_password {
        return if has_folder {
            Ok(Plan::Folder)
        } else {
            Err("A copy on Plenty Connect needs a backup password, so your server can't read it. Set one above.")
        };
    }
    if any_size || size <= TO_CONNECT_MAX {
        return Ok(if has_folder {
            Plan::FolderAndConnect
        } else {
            Plan::Connect
        });
    }
    if has_folder {
        Ok(Plan::Folder)
    } else {
        Err("This backup is too big to send to Plenty Connect. Choose a backup folder for it.")
    }
}

/// Makes one backup into a folder, as the Kotlin `PlentyBackups.run` does for its folder: the export written whole
/// (locked with `password` when there is one, the name then ending in [LOCKED]), then this app's backups beyond the
/// newest `keep` removed. `write` makes a file in the folder, `list` names the folder's files and `remove` takes one
/// away (a failed removal is left for next time). Gives the backup's name.
///
/// ```
/// use std::cell::RefCell;
/// let made = RefCell::new(Vec::new());
/// let name = plenty_backup::schedule::run(
///     b"{}", "history", "x.json", "2026-12-13-1600", None, 7,
///     |_| Ok(Box::new(std::io::sink())),
///     || Ok(vec![]),
///     |n| { made.borrow_mut().push(n.to_string()); Ok(()) },
/// ).unwrap();
/// assert_eq!(name, "plenty-history-2026-12-13-1600.json");
/// ```
#[allow(clippy::too_many_arguments)]
pub fn run<'a>(
    export: &[u8],
    kind: &str,
    export_name: &str,
    local: &str,
    password: Option<&str>,
    keep: usize,
    write: impl FnOnce(&str) -> std::io::Result<Box<dyn Write + 'a>>,
    list: impl FnOnce() -> std::io::Result<Vec<String>>,
    mut remove: impl FnMut(&str) -> std::io::Result<()>,
) -> Result<String, BackupError> {
    let mut name = name_for(kind, export_name, local);
    if password.is_some() {
        name.push_str(LOCKED);
    }
    let mut out = write(&name).map_err(|_| BackupError::Write)?;
    match password {
        Some(p) => lock(p, &mut &export[..], &mut out)?,
        None => out.write_all(export).map_err(|_| BackupError::Write)?,
    }
    out.flush().map_err(|_| BackupError::Write)?;
    drop(out);
    if let Ok(names) = list() {
        for old in to_remove(&names, kind, keep) {
            let _ = remove(&old);
        }
    }
    Ok(name)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {

    #[test]
    fn run_keeps_seven_a_day_and_locks_with_the_password() {
        use std::cell::RefCell;
        let names: Vec<String> = (0..10)
            .map(|i| format!("plenty-history-2026-12-{:02}-0400.json", i + 1))
            .chain(["plenty-notes-2026-12-01-0400.json".to_string()])
            .collect();
        let gone = RefCell::new(Vec::new());
        let written = std::rc::Rc::new(RefCell::new(Vec::new()));
        struct Into(std::rc::Rc<RefCell<Vec<u8>>>);
        impl std::io::Write for Into {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.borrow_mut().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let w2 = written.clone();
        let name = run(
            b"{\"a\":1}",
            "history",
            "x.json",
            "2026-12-13-1600",
            Some("pass word"),
            KEEP_DAILY,
            move |_| Ok(Box::new(Into(w2))),
            || Ok(names.clone()),
            |n| {
                gone.borrow_mut().push(n.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(name, "plenty-history-2026-12-13-1600.json.locked");
        // the three oldest of this app's go (seven kept a day); another app's stays
        assert_eq!(
            *gone.borrow(),
            vec![
                "plenty-history-2026-12-03-0400.json".to_string(),
                "plenty-history-2026-12-02-0400.json".to_string(),
                "plenty-history-2026-12-01-0400.json".to_string()
            ]
        );
        let locked = written.borrow().clone();
        assert!(!locked.windows(5).any(|w| w == b"\"a\":1"));
        let mut back = Vec::new();
        plenty_crypto::locked::unlock_stream(&mut &locked[..], "pass word", &mut back).unwrap();
        assert_eq!(back, b"{\"a\":1}");
    }

    #[test]
    fn run_says_so_when_the_folder_cant_be_written() {
        let r = run(
            b"{}",
            "history",
            "x.json",
            "2026-12-13-1600",
            None,
            KEEP_DAILY,
            |_| Err(std::io::Error::other("gone")),
            || Ok(vec![]),
            |_| Ok(()),
        );
        assert!(matches!(r, Err(BackupError::Write)));
    }

    use super::*;

    #[test]
    fn keeps_the_newest_of_this_app() {
        let mut names: Vec<String> = (1..=10)
            .map(|d| format!("plenty-notes-2026-12-{d:02}-0400.json"))
            .collect();
        names.push("plenty-todo-2026-01-01-0000.json".into());
        names.push("holiday.jpg".into());
        assert_eq!(
            to_remove(&names, "notes", KEEP_DAILY),
            vec![
                "plenty-notes-2026-12-03-0400.json".to_string(),
                "plenty-notes-2026-12-02-0400.json".to_string(),
                "plenty-notes-2026-12-01-0400.json".to_string()
            ]
        );
        // seven a day, four a week (Declan, 14 December 2026)
        assert_eq!(
            to_remove(&names, "notes", default_keep(Every::Daily, None)).len(),
            3
        );
        assert_eq!(
            to_remove(&names, "notes", default_keep(Every::Weekly, None)).len(),
            6
        );
        assert_eq!(
            to_remove(&names, "notes", 0).len(),
            9,
            "at least the newest stays"
        );
    }

    #[test]
    fn where_it_goes() {
        assert!(plan(false, false, true, 1, false).is_err());
        assert_eq!(plan(true, true, false, 1, false), Ok(Plan::Folder));
        assert!(plan(false, true, false, 1, false).is_err());
        assert_eq!(plan(false, true, true, 1, false), Ok(Plan::Connect));
        assert!(plan(false, true, true, TO_CONNECT_MAX + 1, false).is_err());
        assert_eq!(
            plan(true, true, true, TO_CONNECT_MAX + 1, false),
            Ok(Plan::Folder)
        );
        // a server that takes any size: no limit of its own
        assert_eq!(
            plan(true, true, true, 5 * 1024 * 1024 * 1024, true),
            Ok(Plan::FolderAndConnect)
        );
        assert_eq!(
            name_for("wallet", "cards", "2026-12-13-0930"),
            "plenty-wallet-2026-12-13-0930"
        );
    }

    #[test]
    fn a_locked_backup_opens_with_the_password() {
        let mut out = Vec::new();
        lock("bin night kettle", &mut &b"my backup"[..], &mut out).unwrap();
        assert_eq!(
            plenty_crypto::locked::unlock(&out, "bin night kettle").unwrap(),
            b"my backup"
        );
    }
}
