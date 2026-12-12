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
