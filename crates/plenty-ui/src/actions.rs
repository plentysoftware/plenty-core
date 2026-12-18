//! What a shared Settings row's action does (Plenty Core 0.10.2): plain rules, no phone. Each app performs the
//! answer through its own phone glue (open a link, copy, confirm, open one of Android's own settings pages).
//!
//! ```
//! use plenty_ui::actions::{action, Do};
//! let app = plenty_ui::settings::App { help_page: Some("https://github.com/plentysoftware/plenty-calculator#help".into()), ..plenty_ui::actions::test_app() };
//! assert_eq!(action("source", &app, "13"), Some(Do::Open("https://github.com/plentysoftware/plenty-calculator".into())));
//! assert!(matches!(action("version", &app, "13"), Some(Do::Copy(_))));
//! ```

use crate::settings::App;
use crate::words::word;

/// Plenty Software's website.
pub const WEBSITE: &str = "https://plentysoftware.org";
/// The privacy policy (the same for every app).
pub const PRIVACY: &str = crate::first_open::PRIVACY_URL;
/// The GPL-3.0's text.
pub const LICENCE: &str = "https://www.gnu.org/licenses/gpl-3.0.html";
/// The id of Help's Plenty Software row ([crate::shared::Nav::tap] answers it with `Tapped::Open(WEBSITE)`).
pub const PLENTY_SOFTWARE: &str = "plenty_software";
/// Where feedback goes.
pub const FEEDBACK: &str = "support@plentysoftware.org";

/// One of Android's own settings pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Accessibility (the phone's own: TalkBack, text size).
    Accessibility,
    /// This app's notifications.
    Notifications,
    /// This app's details (permissions).
    AppDetails,
}

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Open this address (a web page or a `mailto:`).
    Open(String),
    /// Copy this text, then say "Copied".
    Copy(String),
    /// Open one of Android's own settings pages.
    System(System),
    /// Ask first (title, words, the button's words, dangerous?), then do the action `then`.
    Confirm {
        /// The dialog's title.
        title: String,
        /// What it does.
        body: String,
        /// The main button's words.
        button: String,
        /// Red: it can't be undone.
        danger: bool,
        /// The action id to do once confirmed.
        then: String,
    },
    /// Put the shared settings back as they started (the app keeps its data).
    ResetSettings,
    /// Show the app's own Help page (Plenty Core 0.33.0: the Slint `HelpScreen` with [`crate::help::items`]; its
    /// More help on the web opens [`crate::help::web_page`], never the GitHub README).
    Help,
    /// Show Send feedback's form (Plenty Core 0.33.0: the Slint `FeedbackScreen` with [`crate::feedback::Form`]),
    /// not the email chooser straight away.
    Feedback,
}

/// The repo, from the app's help page (`…/plenty-calculator#help`).
pub fn repo(app: &App) -> Option<String> {
    app.help_page.as_deref().map(|h| {
        h.split('#')
            .next()
            .unwrap_or(h)
            .trim_end_matches('/')
            .to_string()
    })
}

/// What the shared row `id` does, or None when it isn't one of these (the app's own, or one the app handles itself:
/// the data pages, App lock). `_android`, the phone's Android version, is kept for the apps that pass it (Send
/// feedback's details are `feedback::details` in its form since 0.33.0).
pub fn action(id: &str, app: &App, _android: &str) -> Option<Do> {
    let w = |k: &str| word(k).to_string();
    Some(match id {
        "help" => Do::Help,
        // the app's page on plentysoftware.org (HelpScreen's More help on the web)
        "help_web" => Do::Open(crate::help::web_page(app)),
        "source" => Do::Open(repo(app).unwrap_or_else(|| WEBSITE.into())),
        "whats_new" => Do::Open(
            repo(app)
                .map(|r| format!("{r}/releases"))
                .unwrap_or_else(|| WEBSITE.into()),
        ),
        "privacy_link" => Do::Open(PRIVACY.into()),
        "licence" => Do::Open(LICENCE.into()),
        "made_by" | "plenty_software" => Do::Open(WEBSITE.into()),
        "version" => Do::Copy(app.version.clone()),
        "core_version" => Do::Copy(crate::CORE_VERSION.into()),
        "feedback" => Do::Feedback,
        "phone_accessibility" => Do::System(System::Accessibility),
        "android_notifications" => Do::System(System::Notifications),
        "android_permissions" => Do::System(System::AppDetails),
        "reset_settings" => Do::Confirm {
            title: w("plenty_reset_settings"),
            body: w("plenty_reset_settings_info"),
            button: w("plenty_reset"),
            danger: true,
            then: "reset_settings_now".into(),
        },
        "reset_settings_now" => Do::ResetSettings,
        _ => return None,
    })
}

/// An App for examples and tests.
pub fn test_app() -> App {
    App {
        name: "Plenty Calculator".into(),
        description: String::new(),
        connect: false,
        other_sync: false,
        backups: true,
        bin: true,
        own: vec![],
        notifications: false,
        permissions: false,
        advanced: false,
        help_page: None,
        version: "0.21.0".into(),
        home_assistant: false,
        widgets: vec![],
        bottom_bar: false,
        export: Default::default(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn every_link_and_copy() {
        let app = App {
            help_page: Some("https://github.com/plentysoftware/plenty-calculator#help".into()),
            ..test_app()
        };
        assert_eq!(
            action("whats_new", &app, "16"),
            Some(Do::Open(
                "https://github.com/plentysoftware/plenty-calculator/releases".into()
            ))
        );
        assert_eq!(action("help", &app, "16"), Some(Do::Help));
        assert_eq!(
            action("help_web", &app, "16"),
            Some(Do::Open(
                "https://plentysoftware.org/apps/calculator/#help".into()
            ))
        );
        assert_eq!(
            action("version", &app, "16"),
            Some(Do::Copy("0.21.0".into()))
        );
        assert_eq!(action("feedback", &app, "16"), Some(Do::Feedback));
        assert!(matches!(
            action("reset_settings", &app, "16"),
            Some(Do::Confirm { danger: true, .. })
        ));
        assert_eq!(
            action("reset_settings_now", &app, "16"),
            Some(Do::ResetSettings)
        );
        assert_eq!(action("calc_export", &app, "16"), None);
    }
}
