//! Send feedback's email (the Kotlin `PlentyFeedback`): the address goes in the `mailto:` link itself, because
//! several email apps (Thunderbird and K-9, so Plenty Mail too) read only the link. The details are only the app and
//! its version, Android's version and the phone's make and model: no ids, no accounts.

/// Where feedback goes.
pub const SUPPORT_EMAIL: &str = "support@plentysoftware.org";

/// The app's name as people know it, from its launcher label: a debug build's ("Gallery_debug", "Notes (debug)")
/// becomes "Plenty Gallery", "Plenty Notes".
pub fn app_display_name(label: Option<&str>) -> String {
    let raw = label.unwrap_or("").trim();
    // a trailing "debug", in brackets or after _ . - or a space, any case
    let lower = raw.to_lowercase();
    let mut clean = raw;
    if let Some(cut) = lower
        .strip_suffix(')')
        .unwrap_or(&lower)
        .trim_end()
        .strip_suffix("debug")
        .map(str::len)
    {
        let head = raw.get(..cut).unwrap_or("");
        let head = head.trim_end_matches(|c: char| c.is_whitespace() || c == '(');
        let head =
            head.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '_' | '.' | '-'));
        clean = head.trim();
    }
    if clean.is_empty() {
        return "Plenty app".into();
    }
    if clean != raw && !clean.to_lowercase().starts_with("plenty") {
        format!("Plenty {clean}")
    } else {
        clean.to_string()
    }
}

/// "Plenty Notes 0.20.0 feedback" (no version known: "Plenty Notes feedback").
pub fn subject(app: &str, version: Option<&str>) -> String {
    let app = if app.trim().is_empty() {
        "Plenty app"
    } else {
        app.trim()
    };
    match version.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => format!("{app} {v} feedback"),
        None => format!("{app} feedback"),
    }
}

/// What the tick box adds, exactly as shown before the email app opens.
pub fn details(
    app: &str,
    version: Option<&str>,
    version_code: Option<i64>,
    android: &str,
    sdk: i32,
    maker: &str,
    model: &str,
) -> String {
    let (maker, model) = (maker.trim(), model.trim());
    let phone = match (maker.is_empty(), model.is_empty()) {
        (false, false) if model.to_lowercase().starts_with(&maker.to_lowercase()) => {
            model.to_string()
        }
        (false, false) => format!("{maker} {model}"),
        (false, true) => maker.to_string(),
        (true, false) => model.to_string(),
        (true, true) => "?".into(),
    };
    let v = format!(
        "{}{}",
        version.filter(|v| !v.trim().is_empty()).unwrap_or("?"),
        version_code.map(|c| format!(" ({c})")).unwrap_or_default()
    );
    format!("App: {app} {v}\nAndroid: {android} (API {sdk})\nPhone: {phone}")
}

/// The body: a few empty lines to write in, then the details under a line, only if they were ticked.
pub fn body(details: Option<&str>) -> String {
    match details.filter(|d| !d.trim().is_empty()) {
        Some(d) => format!("\n\n\n--\n{d}"),
        None => String::new(),
    }
}

/// Percent-encodes everything but the unreserved characters, as UTF-8 (spaces are %20, never +).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// `mailto:support@plentysoftware.org?subject=…&body=…`, everything encoded (RFC 6068).
pub fn mailto(address: &str, subject: &str, body: &str) -> String {
    let mut q = vec![format!("subject={}", encode(subject))];
    if !body.is_empty() {
        q.push(format!("body={}", encode(body)));
    }
    format!(
        "mailto:{}?{}",
        encode(address).replace("%40", "@"),
        q.join("&")
    )
}

/// Send feedback's form (Plenty Core 0.33.0, the Slint `FeedbackScreen`): Settings › Send feedback opened the email
/// chooser straight away; now the app shows a form first. What it sends, and where.
///
/// ```
/// use plenty_ui::feedback::Form;
/// let app = plenty_ui::settings::App { help_page: Some("https://github.com/plentysoftware/plenty-notes#help".into()), ..plenty_ui::actions::test_app() };
/// let f = Form::new(&app, "App: Plenty Calculator 0.21.0\nAndroid: 16 (API 36)\nPhone: Pixel 9a");
/// let mail = f.email("The keypad is too small", true).unwrap();
/// assert!(mail.starts_with("mailto:support@plentysoftware.org?subject=Plenty%20Calculator%200.21.0%20feedback&body=The%20keypad"));
/// assert!(mail.contains("Pixel%209a"));
/// assert!(!f.email("The keypad is too small", false).unwrap().contains("Pixel"));
/// let issue = f.github("The keypad is too small", false).unwrap();
/// assert!(issue.starts_with("https://github.com/plentysoftware/plenty-notes/issues/new?title=The%20keypad"));
/// assert!(f.email("  ", true).is_none(), "nothing written: Write something first");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    /// The email's subject ("Plenty Notes 0.21.0 feedback").
    pub subject: String,
    /// What the tick adds, shown exactly as it's sent (from [`details`]).
    pub details: String,
    /// The app's GitHub repo, for Report on GitHub (none: that button isn't shown).
    pub repo: Option<String>,
}

impl Form {
    /// The form for `app`, with the `details` its tick adds.
    pub fn new(app: &crate::settings::App, details: &str) -> Form {
        Form {
            subject: subject(&app.name, Some(&app.version)),
            details: details.to_string(),
            repo: crate::actions::repo(app),
        }
    }

    fn text(&self, message: &str, add: bool) -> Option<String> {
        let m = message.trim();
        if m.is_empty() {
            return None;
        }
        Some(if add && !self.details.trim().is_empty() {
            format!("{m}\n\n--\n{}", self.details.trim())
        } else {
            m.to_string()
        })
    }

    /// Email it: the person's own email app, with everything filled in. None when nothing's written yet.
    pub fn email(&self, message: &str, add_details: bool) -> Option<String> {
        let body = self.text(message, add_details)?;
        Some(mailto(SUPPORT_EMAIL, &self.subject, &body))
    }

    /// Report on GitHub: a new issue on the app's repo, its title the first line (cut to 80 letters), filled in. None
    /// when nothing's written, or the app has no repo.
    pub fn github(&self, message: &str, add_details: bool) -> Option<String> {
        let body = self.text(message, add_details)?;
        let repo = self.repo.as_ref()?;
        let title: String = message
            .trim()
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(80)
            .collect();
        Some(format!(
            "{repo}/issues/new?title={}&body={}",
            encode(&title),
            encode(&body)
        ))
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    // the Kotlin PlentyFeedbackTest, case for case
    #[test]
    fn as_the_kotlin_tests() {
        assert_eq!(
            subject("Plenty Notes", Some("0.20.0")),
            "Plenty Notes 0.20.0 feedback"
        );
        assert_eq!(subject("Plenty Notes", None), "Plenty Notes feedback");
        assert_eq!(subject(" ", Some("")), "Plenty app feedback");
        assert_eq!(
            mailto(SUPPORT_EMAIL, &subject("Plenty Notes", Some("0.20.0")), ""),
            "mailto:support@plentysoftware.org?subject=Plenty%20Notes%200.20.0%20feedback"
        );
        assert_eq!(encode("café & more?"), "caf%C3%A9%20%26%20more%3F");
        assert_eq!(
            details(
                "Plenty Notes",
                Some("0.20.0"),
                Some(2000),
                "15",
                35,
                "Google",
                "Pixel 8"
            ),
            "App: Plenty Notes 0.20.0 (2000)\nAndroid: 15 (API 35)\nPhone: Google Pixel 8"
        );
        assert_eq!(body(None), "");
        assert_eq!(body(Some("x")), "\n\n\n--\nx");
        assert_eq!(app_display_name(Some("Gallery_debug")), "Plenty Gallery");
        assert_eq!(app_display_name(Some("Notes (debug)")), "Plenty Notes");
        assert_eq!(app_display_name(Some("Plenty Notes Debug")), "Plenty Notes");
        assert_eq!(app_display_name(Some("Plenty Notes")), "Plenty Notes");
        assert_eq!(app_display_name(Some("Restock")), "Restock");
        assert_eq!(app_display_name(None), "Plenty app");
        assert_eq!(app_display_name(Some("_debug")), "Plenty app");
    }
}
