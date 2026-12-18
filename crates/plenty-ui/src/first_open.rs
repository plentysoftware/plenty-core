//! First open (the Standard's §5.3; the Kotlin `PlentyWelcome`): the app's name and the privacy promise, then a
//! backup or a fresh start, and joining Plenty Connect. "Use Plenty Connect?" comes first when another Plenty app on
//! this phone is already joined: one tap, no QR code.

use crate::words::{fill, word};

/// One step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Welcome to the app.
    Welcome,
    /// The privacy promise.
    Privacy,
    /// Use Plenty Connect? (another app here is joined).
    Connect,
    /// Bring in a backup?
    Backup,
    /// Join your household server?
    Join,
}

/// The steps, in order: Use Plenty Connect? only when another app here is joined; joining only for apps that sync.
pub fn steps(syncs: bool, joined_here: bool) -> Vec<Step> {
    let mut s = vec![Step::Welcome, Step::Privacy];
    if syncs && joined_here {
        s.push(Step::Connect);
    }
    s.push(Step::Backup);
    if syncs {
        s.push(Step::Join);
    }
    s
}

/// What a step shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// The heading.
    pub title: String,
    /// The words under it.
    pub body: String,
    /// A line in the accent (the welcome's "Free · Open source…", "Connecting as Alice").
    pub tagline: String,
    /// The promises, each a title and words.
    pub points: Vec<(String, String)>,
    /// The main button.
    pub main: String,
    /// The other choice, or "".
    pub second: String,
    /// "Step 2 of 4", for screen readers.
    pub step_label: String,
    /// What the other choice opens instead of going on: the privacy step's "Read the full privacy policy" opens
    /// [`PRIVACY_URL`] in the browser and stays on the step. None: it goes on, as the main button does.
    pub second_link: Option<String>,
    /// A link line under the buttons ("Read the privacy policy"), opening [`PRIVACY_URL`]; "" for none.
    pub link: String,
    /// Whether the app's icon shows (the first step).
    pub icon: bool,
    /// A third button, outlined, with the one-colour Plenty Connect logo: "Join Plenty Connect" on the one screen of
    /// an app that syncs (Plenty Core 0.11.0); "" for none.
    pub third: String,
    /// A card under the words (Use Plenty Connect?'s "What Clock syncs"): its title, or "" for none.
    pub card_title: String,
    /// The card's lines.
    pub card_lines: Vec<String>,
}

/// Who's joined here already, for Use Plenty Connect?: the other app's name, the household, your name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedHere {
    /// The other Plenty app's name.
    pub app: String,
    /// The household's name.
    pub house: String,
    /// Your name there.
    pub person: Option<String>,
}

/// The full privacy policy, the same for every Plenty app (the Kotlin `PlentyWelcome.PRIVACY_URL`).
pub const PRIVACY_URL: &str = "https://apps.plentysoftware.org/privacy/";

/// First open as one screen (an app with nothing to set up, such as Calculator; its design handover §5.7): the
/// app's name and its privacy promise, **Start fresh** (main), **Bring in a backup**, and a link to the privacy
/// policy. Then straight to the app.
///
/// ```
/// let s = plenty_ui::first_open::one_screen("Plenty Calculator", "Your sums stay on this phone.");
/// assert_eq!(s.main, "Start fresh");
/// assert_eq!(s.second, "Bring in a backup");
/// assert!(s.icon && !s.link.is_empty());
/// ```
pub fn one_screen(app: &str, promise: &str) -> Screen {
    Screen {
        title: app.to_string(),
        body: promise.to_string(),
        tagline: String::new(),
        points: vec![],
        main: w("plenty_welcome_backup_no"),
        second: w("plenty_welcome_backup_yes"),
        step_label: String::new(),
        icon: true,
        second_link: None,
        link: w("plenty_core_privacy_link"),
        third: String::new(),
        card_title: String::new(),
        card_lines: vec![],
    }
}

/// First open as one screen for an app that syncs (Standard 3.1.0 §6.1, Plenty Core 0.11.0): as [`one_screen`],
/// with **Join Plenty Connect** as a third, outlined button. When another Plenty app here is already joined, show
/// [`use_connect`] instead.
///
/// ```
/// let s = plenty_ui::first_open::one_screen_join("Plenty Clock", "Your alarms stay on this phone. No ads, no tracking, no account.");
/// assert_eq!(s.third, "Join Plenty Connect");
/// assert_eq!(s.link, "Read the privacy policy");
/// ```
pub fn one_screen_join(app: &str, promise: &str) -> Screen {
    Screen {
        third: w("plenty_core_join_connect"),
        ..one_screen(app, promise)
    }
}

/// "Use Plenty Connect?" (Standard 3.1.0 §6.1): who's joined here, a card of what this app syncs (`app_short` is
/// the home-screen name, `syncs` the kinds in the app's words), **Yes, use Plenty Connect** and **No, set it up
/// another way** (which goes back to the one screen).
///
/// ```
/// use plenty_ui::first_open::{use_connect, JoinedHere};
/// let here = JoinedHere { app: "Plenty To Do".into(), house: "Plenty Family".into(), person: Some("Declan".into()) };
/// let s = use_connect(&here, "Clock", &["Alarms and groups".into(), "World clocks".into()]);
/// assert_eq!(s.title, "Use Plenty Connect?");
/// assert_eq!(s.card_title, "What Clock syncs");
/// assert_eq!(s.tagline, "Connecting as Declan");
/// ```
pub fn use_connect(here: &JoinedHere, app_short: &str, syncs: &[String]) -> Screen {
    Screen {
        title: w("plenty_welcome_use_connect_title"),
        body: fill("plenty_welcome_use_connect_body", &[&here.app, &here.house]),
        tagline: here
            .person
            .as_ref()
            .map(|p| fill("plenty_welcome_use_connect_as", &[p]))
            .unwrap_or_default(),
        points: vec![],
        main: w("plenty_welcome_use_connect_yes"),
        second: w("plenty_welcome_use_connect_no"),
        step_label: String::new(),
        second_link: None,
        link: String::new(),
        icon: true,
        third: String::new(),
        card_title: fill("plenty_core_what_syncs", &[app_short]),
        card_lines: syncs.to_vec(),
    }
}

fn w(k: &str) -> String {
    word(k).to_string()
}

/// The screen for step `i` of `all`.
pub fn screen(all: &[Step], i: usize, app: &str, here: Option<&JoinedHere>) -> Screen {
    let step = all.get(i).copied().unwrap_or(Step::Join);
    let label = fill(
        "plenty_welcome_step",
        &[&(i + 1).to_string(), &all.len().to_string()],
    );
    let base = Screen {
        title: String::new(),
        body: String::new(),
        tagline: String::new(),
        points: vec![],
        main: String::new(),
        second: String::new(),
        step_label: label,
        icon: false,
        second_link: None,
        link: String::new(),
        third: String::new(),
        card_title: String::new(),
        card_lines: vec![],
    };
    match step {
        Step::Welcome => Screen {
            title: fill("plenty_welcome_title", &[app]),
            body: w("plenty_welcome_body"),
            tagline: w("plenty_welcome_free"),
            main: w("plenty_welcome_start"),
            icon: true,
            ..base
        },
        Step::Privacy => Screen {
            title: w("plenty_welcome_privacy_title"),
            body: w("plenty_welcome_privacy_body"),
            points: (1..=4)
                .map(|n| {
                    (
                        w(&format!("plenty_welcome_p{n}_title")),
                        w(&format!("plenty_welcome_p{n}")),
                    )
                })
                .collect(),
            main: w("plenty_welcome_agree"),
            second: w("plenty_welcome_read_more"),
            second_link: Some(PRIVACY_URL.to_string()),
            ..base
        },
        Step::Connect => {
            let (other, house, person) = here
                .map(|h| (h.app.as_str(), h.house.as_str(), h.person.clone()))
                .unwrap_or(("", "", None));
            Screen {
                title: w("plenty_welcome_use_connect_title"),
                body: fill("plenty_welcome_use_connect_body", &[other, house]),
                tagline: person
                    .map(|p| fill("plenty_welcome_use_connect_as", &[&p]))
                    .unwrap_or_default(),
                main: w("plenty_welcome_use_connect_yes"),
                second: w("plenty_welcome_use_connect_no"),
                ..base
            }
        }
        Step::Backup => Screen {
            title: w("plenty_welcome_backup_title"),
            body: fill("plenty_welcome_backup_body", &[app]),
            main: w("plenty_welcome_backup_no"),
            second: w("plenty_welcome_backup_yes"),
            ..base
        },
        Step::Join => Screen {
            title: w("plenty_welcome_join_title"),
            body: w("plenty_welcome_join_body"),
            main: w("plenty_welcome_join_no"),
            // the one join flow opens (Scan the QR code and Paste a join link together; Plenty Core 0.33.0)
            second: w("plenty_core_join_connect"),
            ..base
        },
    }
}

/// The crash note's words (the Kotlin `PlentyCrashNote`): (title, words, Copy details, Copied) for the app `name`.
///
/// ```
/// let (title, _, copy, _) = plenty_ui::first_open::crash_note("Plenty Notes");
/// assert_eq!((title.as_str(), copy.as_str()), ("Plenty Notes closed unexpectedly", "Copy details"));
/// ```
pub fn crash_note(name: &str) -> (String, String, String, String) {
    (
        crate::words::fill("plenty_crash_title", &[name]),
        crate::words::word("plenty_crash_body").to_string(),
        crate::words::word("plenty_crash_copy").to_string(),
        crate::words::word("plenty_crash_copied").to_string(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_and_their_words() {
        assert_eq!(
            steps(true, true),
            vec![
                Step::Welcome,
                Step::Privacy,
                Step::Connect,
                Step::Backup,
                Step::Join
            ]
        );
        assert_eq!(
            steps(false, true),
            vec![Step::Welcome, Step::Privacy, Step::Backup]
        );
        let all = steps(true, true);
        let here = JoinedHere {
            app: "Plenty To Do".into(),
            house: "Home".into(),
            person: Some("Alice".into()),
        };
        for i in 0..all.len() {
            let s = screen(&all, i, "Plenty Notes", Some(&here));
            for text in [
                &s.title,
                &s.body,
                &s.tagline,
                &s.main,
                &s.second,
                &s.step_label,
            ] {
                assert!(!text.contains("plenty_") && !text.contains('%'), "{text}");
            }
            assert!(!s.main.is_empty());
        }
        assert_eq!(
            screen(&all, 0, "Plenty Notes", None).title,
            "Welcome to Plenty Notes"
        );
        assert!(screen(&all, 2, "Plenty Notes", Some(&here))
            .tagline
            .contains("Alice"));
        assert_eq!(screen(&all, 1, "x", None).points.len(), 4);
    }
}
