//! The one way a person types a server's details (Plenty Core 0.34.0, plan 2.10; the Standard's §7; Declan's review:
//! Music's six plain boxes, Plants' "Address" with no example). The fields are always these, in this order, each with
//! an example: Server name, Server address (at home), Server address (away from home), Username (and a password, key
//! or token). Either address alone is enough. The Slint piece is `ServerForm`; [`check`] says whether the addresses
//! will do, in words to show under them.
//!
//! ```
//! use plenty_ui::server::{check, tidy};
//! assert!(check("http://192.168.1.20:4533", "").is_ok());
//! assert!(check("", "https://music.example.com").is_ok());
//! assert!(check("", "").is_err());
//! assert_eq!(tidy(" music.example.com/ "), Some("https://music.example.com".to_string()));
//! ```

use crate::words::{fill, word};

/// Whether the addresses will do: at least one given, and each one given a web address. The problem, in words, when
/// not.
pub fn check(home: &str, away: &str) -> Result<(), String> {
    let (home, away) = (home.trim(), away.trim());
    if home.is_empty() && away.is_empty() {
        return Err(word("plenty_core_server_need_one").to_string());
    }
    for a in [home, away] {
        if !a.is_empty() && tidy(a).is_none() {
            return Err(fill("plenty_core_server_not_address", &[a]));
        }
    }
    Ok(())
}

/// An address as it's kept: trimmed, `https://` put in front of a bare name, no `/` at the end. `None` when it's
/// empty or isn't a web address (another kind of link, spaces in it, no name).
pub fn tidy(address: &str) -> Option<String> {
    let a = address.trim().trim_end_matches('/');
    if a.is_empty() || a.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = a.to_ascii_lowercase();
    let (scheme, rest) = if lower.starts_with("https://") {
        ("https://", a.get(8..)?)
    } else if lower.starts_with("http://") {
        ("http://", a.get(7..)?)
    } else if lower.contains("://") {
        return None;
    } else {
        ("https://", a)
    };
    let host_port = rest.split('/').next().unwrap_or("");
    let (host, port) = match host_port.rsplit_once(':') {
        // a port after the name (not inside an IPv6 address in brackets)
        Some((h, p)) if !p.contains(']') => (h, Some(p)),
        _ => (host_port, None),
    };
    let host_ok = !host.is_empty()
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']' | ':'));
    let port_ok =
        port.is_none_or(|p| !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit()));
    (host_ok && port_ok).then(|| format!("{scheme}{rest}"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn either_address_alone_is_enough() {
        assert!(check("http://192.168.1.20:4533", "").is_ok());
        assert!(check("", "https://music.example.com").is_ok());
        assert!(check("nas.local", "https://music.example.com/navidrome").is_ok());
    }

    #[test]
    fn neither_is_a_problem_in_words() {
        let e = check("  ", "").unwrap_err();
        assert!(e.contains("at home, away from home, or both"), "{e}");
    }

    #[test]
    fn a_bad_address_is_named() {
        let e = check("ftp://files.example.com", "").unwrap_err();
        assert!(e.contains("ftp://files.example.com"), "{e}");
        assert!(check("", "my server").is_err());
        assert!(check("", "https://").is_err());
        assert!(check("", "https://example.com:99999999").is_err());
    }

    #[test]
    fn addresses_are_kept_tidy() {
        assert_eq!(
            tidy("music.example.com/"),
            Some("https://music.example.com".into())
        );
        assert_eq!(
            tidy("HTTP://192.168.1.20:4533"),
            Some("http://192.168.1.20:4533".into())
        );
        assert_eq!(
            tidy("https://[fd00::1]:8443/app"),
            Some("https://[fd00::1]:8443/app".into())
        );
        assert_eq!(tidy(""), None);
        assert_eq!(tidy("mailto:someone@example.com"), None);
    }

    #[test]
    fn the_form_has_the_standards_words() {
        assert_eq!(word("plenty_core_server_name"), "Server name");
        assert_eq!(
            word("plenty_core_server_home"),
            "Server address (at home, optional)"
        );
        assert_eq!(
            word("plenty_core_server_away"),
            "Server address (away from home)"
        );
        assert_eq!(word("plenty_core_server_user"), "Username");
        assert_eq!(
            fill("plenty_core_server_example", &["https://music.example.com"]),
            "For example, https://music.example.com"
        );
    }
}
