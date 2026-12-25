//! Send once (the Kotlin `SendOnce`): give one thing (a contact, a note, a place) to someone who isn't on your server.
//! Small things go inside the QR code itself, which any phone's camera reads. Too big for that, the code holds a
//! one-time link and key, and the other phone fetches it over Wi-Fi, encrypted, straight from this one. With neither,
//! "Bluetooth or another app" opens Android's share sheet. Nothing goes through any server.
//!
//! ```
//! let s = plenty_ui::send_once::plan("Bins", "Bins out on Tuesday", || None);
//! assert_eq!(s.qr.as_deref(), Some("Bins out on Tuesday"));
//! assert_eq!(s.title, "Send Bins");
//! ```

use crate::qr;
use crate::words::{fill, word};

/// What the Send once dialog shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendOnce {
    /// Its title ("Send Bins").
    pub title: String,
    /// What the QR code holds (the thing itself, or the Wi-Fi link), or none when neither fits.
    pub qr: Option<String>,
    /// What a screen reader says for the code.
    pub qr_label: String,
    /// The line under it.
    pub line: String,
    /// It goes over Wi-Fi (the app keeps the sender going until the dialog closes).
    pub wifi: bool,
    /// The main button: Android's share sheet.
    pub another_way: String,
    /// Closing it.
    pub done: String,
}

/// The dialog for sending `text` (what a code holds; for a contact, its card) called `title`. `wifi` starts the
/// Wi-Fi sender when the text is too big for a code, and gives its link (or nothing, off Wi-Fi).
pub fn plan(title: &str, text: &str, wifi: impl FnOnce() -> Option<String>) -> SendOnce {
    let (qr, line, over_wifi) = if qr::squares(text).is_some() {
        (
            Some(text.to_string()),
            word("plenty_send_once_hint").to_string(),
            false,
        )
    } else {
        match wifi().filter(|link| qr::squares(link).is_some()) {
            Some(link) => (Some(link), word("plenty_send_once_wifi").to_string(), true),
            None => (None, word("plenty_send_once_too_big").to_string(), false),
        }
    };
    SendOnce {
        // never one word alone on its last line (Plenty Core 0.34.8; "Send Pumpkin / soup" at large text)
        title: crate::words::no_lone_word(&fill("plenty_send_once_title", &[title])),
        qr,
        qr_label: fill("plenty_send_once_qr", &[title]),
        line,
        wifi: over_wifi,
        another_way: word("plenty_send_another_way").to_string(),
        done: word("plenty_done").to_string(),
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

    #[test]
    fn too_big_goes_over_wifi_or_says_so() {
        let big = "x".repeat(5000);
        let s = plan("Recipe", &big, || {
            Some("plenty-lan://192.168.1.2:4000/abc".into())
        });
        assert!(s.wifi && s.qr.as_deref() == Some("plenty-lan://192.168.1.2:4000/abc"));
        assert!(!s.line.contains("plenty_"));
        let s = plan("Recipe", &big, || None);
        assert!(s.qr.is_none() && !s.wifi && s.line.contains("Wi-Fi"));
        // the Wi-Fi sender isn't started for something small
        let s = plan("Bins", "small", || panic!("not needed"));
        assert!(!s.wifi);
    }
}
