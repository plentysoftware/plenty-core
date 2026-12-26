//! The join screen (the Kotlin `ConnectJoinActivity`): what a QR code would join, where this phone would send its
//! things (each address on its own line, so a link from elsewhere can't hide it), whether the server's key was
//! checked, your name (locked when the code was made for you), then joining and what happened.

use crate::words::{fill, word};

/// Where the join is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Asking the server who the code is for.
    Checking,
    /// Ready to join; `house` from the server's answer, if it gave one.
    Ready {
        /// The household's name.
        house: Option<String>,
    },
    /// Joining.
    Joining,
    /// Joined.
    Joined {
        /// The household's name.
        house: String,
    },
    /// It didn't work: the problem in plain words.
    Failed(String),
}

/// What another Plenty app syncs, in a line (the Kotlin `ConnectFamily.whatItSyncs`), from its package
/// (`org.plentysoftware.notes`, `.debug` too): for the join screen's list and Plenty Connect's app pages. An app it
/// doesn't know reads as Maps', as in the Kotlin.
///
/// ```
/// use plenty_ui::join::what_it_syncs;
/// assert_eq!(what_it_syncs("org.plentysoftware.notes.debug"), plenty_ui::words::word("plenty_connect_syncs_notes"));
/// assert_eq!(what_it_syncs("org.example.other"), plenty_ui::words::word("plenty_connect_syncs_maps"));
/// ```
pub fn what_it_syncs(package: &str) -> String {
    const KNOWN: &[&str] = &[
        "talk",
        "phone",
        "messages",
        "contacts",
        "calendar",
        "notes",
        "todo",
        "connect",
        "clock",
        "recorder",
        "wallet",
        "music",
        "recipes",
        "files",
        "warranty",
        "gallery",
        "plants",
        "mail",
        "weather",
        "pricetracker",
        "budget",
        "restock",
    ];
    let id = package.strip_suffix(".debug").unwrap_or(package);
    let key = id.strip_prefix("org.plentysoftware.").unwrap_or("");
    let key = if KNOWN.contains(&key) { key } else { "maps" };
    w(&format!("plenty_connect_syncs_{key}"))
}

/// What the join screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// The heading.
    pub title: String,
    /// The household line, in the accent.
    pub house: String,
    /// What joining does.
    pub text: String,
    /// The home address's label and value.
    pub home: (String, String),
    /// The away address's label and value.
    pub away: (String, String),
    /// Whether the server's key will be checked against the QR code.
    pub checked_line: String,
    /// The name box's hint.
    pub name_hint: String,
    /// The line under the name box.
    pub name_note: String,
    /// The name, when the code was made for a person (then it can't be changed).
    pub locked_name: Option<String>,
    /// The button's words.
    pub button: String,
    /// What happened, or "".
    pub status: String,
    /// Whether the name box shows.
    pub show_name: bool,
    /// Whether the button can be pressed.
    pub enabled: bool,
}

fn w(k: &str) -> String {
    word(k).to_string()
}

/// The host part of an address ("192.168.1.20:8787"), as the Kotlin shows it.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

/// The screen for a link's addresses and whether it carries the key's fingerprint, the person it was made for (from
/// the server's answer), and where the join is.
pub fn view(
    home: Option<&str>,
    away: Option<&str>,
    fingerprint: bool,
    person: Option<&str>,
    state: &State,
) -> View {
    let house = match state {
        State::Checking => w("plenty_connect_checking"),
        State::Ready { house: Some(h) } | State::Joined { house: h } if !h.is_empty() => {
            fill("plenty_connect_join_house", &[h])
        }
        _ => w("plenty_connect"),
    };
    let joined = matches!(state, State::Joined { .. });
    let status = match state {
        State::Joined { house } => fill("plenty_connect_joined", &[house]),
        State::Failed(p) => p.clone(),
        _ => String::new(),
    };
    View {
        title: w("plenty_connect_join_title"),
        house,
        text: w("plenty_connect_join_text"),
        home: (
            w("plenty_core_server_home"),
            home.map(host).unwrap_or_else(|| w("plenty_connect_none")),
        ),
        away: (
            w("plenty_core_server_away"),
            away.map(host)
                .unwrap_or_else(|| w("plenty_connect_public_none")),
        ),
        checked_line: w(if fingerprint {
            "plenty_connect_join_verified"
        } else {
            "plenty_connect_join_unverified"
        }),
        name_hint: w("plenty_connect_your_name"),
        name_note: match person {
            Some(p) => fill("plenty_connect_name_locked", &[p]),
            None => w("plenty_connect_name_note"),
        },
        locked_name: person.map(str::to_string),
        button: w(if joined {
            "plenty_got_it"
        } else {
            "plenty_connect_join"
        }),
        status,
        show_name: !joined,
        enabled: !matches!(state, State::Joining | State::Checking),
    }
}

/// "Welcome back" (the Kotlin `ConnectWelcomeBack`): (title, words, Connect this app, No leave separate), for the
/// person and household another app on this phone is joined as.
///
/// ```
/// let (title, _, yes, no) = plenty_ui::join::welcome_back(Some("Declan"), Some("Home"));
/// assert_eq!((title.as_str(), yes.as_str(), no.as_str()), ("Welcome back, Declan", "Connect this app", "No, leave separate"));
/// ```
pub fn welcome_back(person: Option<&str>, house: Option<&str>) -> (String, String, String, String) {
    (
        crate::words::fill("plenty_connect_welcome_back", &[person.unwrap_or("")]),
        crate::words::fill("plenty_connect_welcome_back_ask", &[house.unwrap_or("")]),
        crate::words::word("plenty_connect_connect_this").to_string(),
        crate::words::word("plenty_connect_leave_separate").to_string(),
    )
}

/// What's said after "Connect this app": connecting, then joined (or the problem; with none, the Kotlin's words).
pub fn welcome_back_said(house: Option<&str>, result: Option<Result<(), String>>) -> String {
    match result {
        None => crate::words::word("plenty_connect_connecting").to_string(),
        Some(Ok(())) => crate::words::fill("plenty_connect_joined", &[house.unwrap_or("")]),
        Some(Err(e)) if !e.is_empty() => e,
        Some(Err(_)) => crate::words::word("plenty_connect_failed").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_join_screen_says_what_it_will_do() {
        let v = view(
            Some("http://192.168.1.20:8787/"),
            None,
            true,
            Some("Alice"),
            &State::Ready {
                house: Some("Home".into()),
            },
        );
        assert_eq!(v.home.1, "192.168.1.20:8787");
        assert!(v.house.contains("Home"));
        assert!(v.name_note.contains("Alice"));
        assert_eq!(v.locked_name.as_deref(), Some("Alice"));
        let done = view(
            None,
            Some("https://x.example"),
            false,
            None,
            &State::Joined {
                house: "Home".into(),
            },
        );
        assert!(!done.show_name && done.status.contains("Home"));
        for t in [
            &v.title,
            &v.house,
            &v.text,
            &v.checked_line,
            &v.name_hint,
            &v.name_note,
            &v.button,
            &done.status,
            &done.button,
            &done.home.1,
            &done.checked_line,
        ] {
            assert!(!t.contains("plenty_") && !t.contains('%'), "{t}");
        }
    }
}
