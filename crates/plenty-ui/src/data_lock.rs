//! Lock the data on this phone (Plenty Core 0.35.0; feature C4, outside review SEC-05; the redesign's page 21): the
//! switch, its default and its words. On by default for anyone joined to Plenty Connect, off for someone who isn't
//! (they can turn it on). The sealing is `plenty_store::Store::lock_data` under the key from
//! `plenty_shell::secret::data_key`, through `plenty_shell::secret::apply_data_lock`.
//!
//! ```
//! use plenty_ui::data_lock;
//! assert!(data_lock::is_on(None, true), "on by default when joined");
//! assert!(!data_lock::is_on(None, false), "off by default when not");
//! assert!(!data_lock::is_on(Some(false), true), "the person's own choice is kept");
//! ```

use crate::settings::{Page, Row};
use crate::words::{fill, word};

/// The switch's settings key (this phone's own: never in Send my settings or an export).
pub const KEY: &str = "plenty_data_lock";

/// Whether the data is locked: the person's own choice when they made one (`kept`), otherwise on when joined.
pub fn is_on(kept: Option<bool>, joined: bool) -> bool {
    kept.unwrap_or(joined)
}

/// The switch for Privacy and security, with the line under it saying why it's on or off ("On, because you're
/// joined to Plenty Connect"); `app` is the app's short name for its ⓘ.
pub fn row(app: &str, on: bool, joined: bool, chosen: bool) -> Row {
    let line = match (on, joined && !chosen) {
        (true, true) => "plenty_core_data_lock_on_joined",
        (true, false) => "plenty_core_data_lock_on",
        (false, _) if !joined => "plenty_core_data_lock_off_alone",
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
            "On, because you're joined to Plenty Connect"
        );
        assert_eq!(
            line(&row("Talk", false, false, false)),
            "Off: this phone isn't joined"
        );
        assert_eq!(line(&row("Talk", false, true, true)), "Off");
        assert_eq!(line(&row("Talk", true, false, true)), "On");
        let (title, body, ok) = turn_off_question("Talk");
        assert_eq!(title, "Turn off locking?");
        assert!(body.starts_with("Talk's data on this phone"));
        assert_eq!(ok, "Turn off");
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
