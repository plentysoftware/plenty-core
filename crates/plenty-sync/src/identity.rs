//! Which phone and which install an app is, as the server sees it (the Kotlin `Connect.group` and `Connect.install`).
//! The shell reads Android's ID and the no-backup file; the rules for both are here, so every app works them out the
//! same way as the Kotlin apps on the same phone.

use plenty_crypto::encoding::{b64u, sha256};

/// The file in the app's no-backup folder that keeps its install id, as the Kotlin apps name it.
pub const INSTALL_FILE: &str = "plenty_connect_install";

/// The phone's group from Android's ID for this signing key: hashed so the ID itself never leaves the phone, the same
/// for every Plenty app on the phone. None when Android gives nothing.
///
/// ```
/// assert_eq!(
///     plenty_sync::identity::group_for("9774d56d682e549c").as_deref(),
///     Some("uTt07YusuR6b8oQurUd60xwNizblACAD")
/// );
/// assert_eq!(plenty_sync::identity::group_for("  "), None);
/// ```
pub fn group_for(android_id: &str) -> Option<String> {
    if android_id.trim().is_empty() {
        return None;
    }
    let hash = b64u(&sha256(
        format!("plenty-connect-device\n{android_id}").as_bytes(),
    ));
    Some(hash.chars().take(32).collect())
}

/// A saved install id, when it's one the Kotlin app would accept (16 to 64 of `A-Z a-z 0-9 _ -`, after trimming).
pub fn saved_install(text: &str) -> Option<String> {
    let t = text.trim();
    let ok = (16..=64).contains(&t.len())
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then(|| t.to_string())
}

/// A new install id: 16 random bytes, as the Kotlin app makes one.
pub fn new_install() -> String {
    b64u(&plenty_crypto::keys::random_bytes(16))
}

/// What the server calls this phone until it's renamed there ("Pixel 8", "Samsung SM-S921B"), from Android's model
/// and maker as the Kotlin `Connect.deviceName` puts them together: the maker (first letter capital) before the model,
/// unless the model already starts with it.
///
/// ```
/// use plenty_sync::identity::device_name;
/// assert_eq!(device_name(Some("Pixel 9a"), Some("Google")), "Google Pixel 9a");
/// assert_eq!(device_name(Some("SM-S921B"), Some("samsung")), "Samsung SM-S921B");
/// assert_eq!(device_name(Some("OnePlus 12"), Some("OnePlus")), "OnePlus 12");
/// assert_eq!(device_name(None, None), "Phone");
/// ```
pub fn device_name(model: Option<&str>, maker: Option<&str>) -> String {
    let model = model.unwrap_or("Phone");
    let maker = maker.unwrap_or("");
    if maker.is_empty() || model.to_lowercase().starts_with(&maker.to_lowercase()) {
        return model.to_string();
    }
    let mut c = maker.chars();
    let first: String = c
        .next()
        .map(|f| f.to_uppercase().collect())
        .unwrap_or_default();
    format!("{first}{} {model}", c.as_str())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_group_matches_the_kotlin_apps() {
        // worked out the Kotlin way: b64u(sha256("plenty-connect-device\n" + id)).take(32)
        assert_eq!(
            group_for("a1b2c3d4e5f60718").unwrap(),
            "6GC7OUThh979R4S4LaTrcTbAjpQ1FYUY"
        );
        assert_eq!(group_for(""), None);
    }

    #[test]
    fn an_install_id_is_kept_only_when_the_kotlin_app_would_keep_it() {
        let made = new_install();
        assert_eq!(made.len(), 22);
        assert_eq!(saved_install(&format!("{made}\n")), Some(made));
        assert_eq!(saved_install("short"), None);
        assert_eq!(saved_install("has spaces in it here!"), None);
        assert_eq!(saved_install(&"a".repeat(65)), None);
    }
}
