//! Scheduled backups (the Kotlin `PlentyBackups`): the app's whole export, daily or weekly, locked with the backup
//! password when one is set, the newest [KEEP] kept. Deciding is here; the shell runs it on schedule, reaches the
//! folder, and keeps the password sealed by the Keystore.
//!
//! ```
//! use plenty_backup::schedule::{due, Every, DAY};
//! assert!(!due(Every::Daily, 0, DAY - 2 * 60 * 60 * 1000));
//! assert!(due(Every::Daily, 0, DAY - 60 * 60 * 1000));
//! ```

use std::io::{Read, Write};

use crate::BackupError;

/// How many backups of an app are kept in the folder.
pub const KEEP: usize = 8;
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

/// Which of the folder's files to remove after a backup: this app's, beyond the newest [KEEP] (by name, newest first).
pub fn to_remove(names: &[String], kind: &str) -> Vec<String> {
    let start = format!("plenty-{kind}-");
    let mut mine: Vec<&String> = names.iter().filter(|n| n.starts_with(&start)).collect();
    mine.sort_by(|a, b| b.cmp(a));
    mine.into_iter().skip(KEEP).cloned().collect()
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

/// What to do with a backup of `size` bytes, or why not (plain words).
pub fn plan(
    has_folder: bool,
    to_connect: bool,
    has_password: bool,
    size: u64,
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
    if size <= TO_CONNECT_MAX {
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_eight_of_this_app() {
        let mut names: Vec<String> = (1..=10)
            .map(|d| format!("plenty-notes-2026-12-{d:02}-0400.json"))
            .collect();
        names.push("plenty-todo-2026-01-01-0000.json".into());
        names.push("holiday.jpg".into());
        assert_eq!(
            to_remove(&names, "notes"),
            vec![
                "plenty-notes-2026-12-02-0400.json".to_string(),
                "plenty-notes-2026-12-01-0400.json".to_string()
            ]
        );
    }

    #[test]
    fn where_it_goes() {
        assert!(plan(false, false, true, 1).is_err());
        assert_eq!(plan(true, true, false, 1), Ok(Plan::Folder));
        assert!(plan(false, true, false, 1).is_err());
        assert_eq!(plan(false, true, true, 1), Ok(Plan::Connect));
        assert!(plan(false, true, true, TO_CONNECT_MAX + 1).is_err());
        assert_eq!(plan(true, true, true, TO_CONNECT_MAX + 1), Ok(Plan::Folder));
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
