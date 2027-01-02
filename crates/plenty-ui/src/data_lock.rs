//! Lock the data on this phone (Plenty Core 0.35.0; feature C4, outside review SEC-05; the redesign's page 21): the
//! switch, its default and its words. On by default for everyone since Plenty Core 0.35.5 (Declan, 2 Jan 2027: "all
//! the Plenty apps, all the data should be encrypted within the app"; until then only for someone joined to Plenty
//! Connect); someone can still turn it off, after a question. The sealing is `plenty_store::Store::lock_data` under
//! the key from `plenty_shell::secret::data_key`, through `plenty_shell::secret::apply_data_lock_checked`, which also
//! starts the store again when that key was lost for good ([`started_again`], [`kept_aside`]).
//!
//! ```
//! use plenty_ui::data_lock;
//! assert!(data_lock::is_on(None, true), "on by default when joined");
//! assert!(data_lock::is_on(None, false), "and when not (0.35.5)");
//! assert!(!data_lock::is_on(Some(false), true), "the person's own choice is kept");
//! ```

use crate::settings::{Page, Row};
use crate::words::{fill, word};

/// The switch's settings key (this phone's own: never in Send my settings or an export).
pub const KEY: &str = "plenty_data_lock";

/// Whether the data is locked: the person's own choice when they made one (`kept`), otherwise on, joined or not
/// (Plenty Core 0.35.5; `joined` is kept so apps need no change, and only the switch's line uses it).
pub fn is_on(kept: Option<bool>, joined: bool) -> bool {
    let _ = joined;
    kept.unwrap_or(true)
}

/// The switch for Privacy and security, with the line under it saying why it's on or off ("On, because you're
/// joined to Plenty Connect"); `app` is the app's short name for its ⓘ.
pub fn row(app: &str, on: bool, joined: bool, chosen: bool) -> Row {
    // on by default says so; a choice made says only On or Off (being joined no longer changes the default)
    let _ = joined;
    let line = match (on, chosen) {
        (true, false) => "plenty_core_data_lock_on_default",
        (true, true) => "plenty_core_data_lock_on",
        (false, _) => "plenty_core_data_lock_off",
    };
    Row::Toggle {
        title: word("plenty_core_data_lock").to_string(),
        info: Some(fill("plenty_core_data_lock_info", &[app])),
        key: KEY,
        on,
        summary: Some(word(line).to_string()),
    }
}

/// Puts the switch into Privacy and security, straight after Hide from screenshots (or at the end of its first
/// section when that isn't there).
pub fn add_to_privacy(page: &mut Page, row: Row) {
    for section in &mut page.sections {
        if let Some(i) = section.rows.iter().position(
            |r| matches!(r.base(), Row::Toggle { key, .. } if *key == "plenty_secure_screen"),
        ) {
            section.rows.insert(i + 1, row);
            return;
        }
    }
    if let Some(first) = page.sections.first_mut() {
        first.rows.push(row);
    }
}

/// What turning it off asks, once (the family's pattern 5: Cancel is the safe choice): the title, the words and the
/// button.
pub fn turn_off_question(app: &str) -> (String, String, String) {
    (
        word("plenty_core_data_lock_off_title").to_string(),
        fill("plenty_core_data_lock_off_body", &[app]),
        word("plenty_core_data_lock_off_confirm").to_string(),
    )
}

/// What the app shows once when its data key was lost for good and the store started again
/// (`plenty_shell::secret::Applied::StartedAgain`): the title, the words, and the main button with its id. Joined,
/// everything is coming back from Plenty Connect and the button is Got it (`got_it`); not joined, the main button
/// is Bring in a backup (`bring_in_backup`, the app's own import), with Got it beside it.
pub fn started_again(app: &str, joined: bool) -> (String, String, (String, &'static str)) {
    let (body, button, id) = if joined {
        (
            "plenty_core_data_started_again_joined",
            "plenty_got_it",
            "got_it",
        )
    } else {
        (
            "plenty_core_data_started_again_alone",
            "plenty_welcome_backup_yes",
            "bring_in_backup",
        )
    };
    (
        word("plenty_core_data_started_again_title").to_string(),
        fill(body, &[app]),
        (word(button).to_string(), id),
    )
}

/// Settings › Your data's section for the old copies kept when the data key was lost
/// (`plenty_store::Store::kept_aside`: each folder's stamp, `20270102-101500`, UTC), one row each to remove it;
/// None when there are none. A tap on a row asks [`remove_question`] first. The row's id is fixed per copy, so
/// `id` is `kept_aside` and the app finds the stamp by the row's place (the same order as given).
pub fn kept_aside(stamps: &[String]) -> Option<crate::settings::Section> {
    if stamps.is_empty() {
        return None;
    }
    Some(crate::settings::Section {
        label: Some(word("plenty_core_data_kept_aside_label").to_string()),
        rows: stamps
            .iter()
            .map(|st| Row::Action {
                title: fill("plenty_core_data_kept_aside", &[&stamp_words(st)]),
                info: Some(word("plenty_core_data_kept_aside_info").to_string()),
                id: "kept_aside",
                value: None,
                danger: true,
                icon: Some("bin"),
            })
            .collect(),
    })
}

/// What removing a kept copy asks (Cancel is the safe choice): the title, the words and the button.
pub fn remove_question(stamp: &str) -> (String, String, String) {
    (
        word("plenty_core_data_kept_aside_remove_title").to_string(),
        fill(
            "plenty_core_data_kept_aside_remove_body",
            &[&stamp_words(stamp)],
        ),
        word("plenty_core_data_kept_aside_remove_confirm").to_string(),
    )
}

/// A kept copy's stamp as a date: `20270102-101500` is "2 Jan 2027"; anything else as it is.
pub fn stamp_words(stamp: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let day = stamp
        .get(0..8)
        .filter(|d| d.bytes().all(|b| b.is_ascii_digit()));
    let parsed = day.and_then(|d| {
        let y: u32 = d.get(0..4)?.parse().ok()?;
        let m: usize = d.get(4..6)?.parse().ok()?;
        let dd: u32 = d.get(6..8)?.parse().ok()?;
        let name = MONTHS.get(m.checked_sub(1)?)?;
        (1..=31).contains(&dd).then(|| format!("{dd} {name} {y}"))
    });
    parsed.unwrap_or_else(|| stamp.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_why() {
        let line = |r: &Row| match r {
            Row::Toggle { summary, .. } => summary.clone().unwrap(),
            _ => panic!("a switch"),
        };
        assert_eq!(
            line(&row("Talk", true, true, false)),
            "On, as it is for everyone"
        );
        assert_eq!(
            line(&row("Talk", true, false, false)),
            "On, as it is for everyone"
        );
        assert_eq!(line(&row("Talk", false, true, true)), "Off");
        assert_eq!(line(&row("Talk", false, false, true)), "Off");
        assert_eq!(line(&row("Talk", true, false, true)), "On");
        let (title, body, ok) = turn_off_question("Talk");
        assert_eq!(title, "Turn off locking?");
        assert!(body.starts_with("Talk's data on this phone"));
        assert_eq!(ok, "Turn off");
    }

    #[test]
    fn on_by_default_for_everyone() {
        assert!(is_on(None, true));
        assert!(is_on(None, false));
        assert!(!is_on(Some(false), false));
        assert!(is_on(Some(true), false));
    }

    #[test]
    fn a_lost_key_says_what_happened_and_offers_a_backup_when_not_joined() {
        let (title, body, (button, id)) = started_again("Talk", true);
        assert_eq!(title, "This phone's key for your data changed");
        assert!(body.contains("Talk is getting everything again from Plenty Connect"));
        assert!(body.contains("kept, sealed, until you remove it in Settings › Your data"));
        assert_eq!((button.as_str(), id), ("Got it", "got_it"));
        let (_, body, (button, id)) = started_again("Talk", false);
        assert!(body.contains("Talk started again, empty. Bring in a backup"));
        assert_eq!(
            (button.as_str(), id),
            ("Bring in a backup", "bring_in_backup")
        );
    }

    #[test]
    fn kept_copies_are_listed_to_remove_after_a_question() {
        assert!(kept_aside(&[]).is_none());
        let s = kept_aside(&["20270102-101500".to_string(), "odd".to_string()]).unwrap();
        assert_eq!(s.rows.len(), 2);
        match s.rows.first().unwrap() {
            Row::Action { title, danger, .. } => {
                assert_eq!(title, "Old copy from 2 Jan 2027");
                assert!(*danger);
            }
            _ => panic!("an action"),
        }
        assert_eq!(stamp_words("odd"), "odd");
        assert_eq!(stamp_words("20271399-000000"), "20271399-000000");
        let (title, body, ok) = remove_question("20270102-101500");
        assert_eq!(title, "Remove the old copy?");
        assert!(body.starts_with("The old copy from 2 Jan 2027 will be deleted"));
        assert_eq!(ok, "Remove");
    }

    #[test]
    fn it_sits_after_hide_from_screenshots() {
        let mut p = crate::settings::privacy(false, 30_000, true, &[]);
        add_to_privacy(&mut p, row("Talk", true, true, false));
        let rows = &p.sections.first().unwrap().rows;
        let at = rows
            .iter()
            .position(|r| matches!(r, Row::Toggle { key, .. } if *key == KEY))
            .unwrap();
        let before = rows.get(at - 1).unwrap().base();
        assert!(matches!(before, Row::Toggle { key, .. } if *key == "plenty_secure_screen"));
    }
}
