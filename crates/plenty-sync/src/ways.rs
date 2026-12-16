//! Sending to a device nearby when the two aren't on the same Wi-Fi (Declan's answer P3, 16 December 2026; the
//! privacy feature map's "Sending between devices when there's no shared Wi-Fi"). Same Wi-Fi first, as today; if
//! that fails, a private Wi-Fi link one phone makes for the other (Android's local-only hotspot, joined from a QR
//! code), then Bluetooth, up to 500 MB, with a warning every time. The same encryption and 6-digit check whichever
//! way. The shell makes the links (`hotspot`, `wifi_join`, `bluetooth`); these are the rules and the codes.
//!
//! - The pairing code gains two optional parts (`w=1`: this phone can make a private Wi-Fi link; `b=`: its
//!   Bluetooth address). Older Plenty apps ignore parts they don't know, so they still read new codes and stay on
//!   Wi-Fi only.
//! - A private Wi-Fi link's own code ([`HotspotCode`]) carries the link's name and password, for the other phone to
//!   join without typing.
//!
//! ```
//! use plenty_sync::ways::{bluetooth_fits, Way, ORDER, BLUETOOTH_LIMIT};
//! assert_eq!(ORDER, [Way::SameWifi, Way::PrivateWifi, Way::Bluetooth]);
//! assert!(bluetooth_fits(100 * 1024 * 1024));
//! assert!(!bluetooth_fits(BLUETOOTH_LIMIT + 1));
//! ```

/// A way to reach the other device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Both on the same Wi-Fi (today's way).
    SameWifi,
    /// A private Wi-Fi link one phone makes (a local-only hotspot with no internet; mobile data keeps working).
    PrivateWifi,
    /// A direct Bluetooth link: slow.
    Bluetooth,
}

/// The order they're tried or offered: fastest first.
pub const ORDER: [Way; 3] = [Way::SameWifi, Way::PrivateWifi, Way::Bluetooth];

/// The most one Bluetooth send may carry: 500 MB (testing may move it).
pub const BLUETOOTH_LIMIT: u64 = 500 * 1024 * 1024;

/// Bluetooth's rough speeds, slowest and fastest (bytes a second), for the warning.
pub const BLUETOOTH_SPEED: (u64, u64) = (100 * 1024, 250 * 1024);

/// Whether `bytes` may go by Bluetooth.
pub fn bluetooth_fits(bytes: u64) -> bool {
    bytes <= BLUETOOTH_LIMIT
}

/// About how many minutes `bytes` takes by Bluetooth, (quickest, slowest), each at least 1.
///
/// ```
/// let (a, b) = plenty_sync::ways::bluetooth_minutes(100 * 1024 * 1024);
/// assert_eq!((a, b), (7, 18));
/// ```
pub fn bluetooth_minutes(bytes: u64) -> (u64, u64) {
    let mins = |speed: u64| (bytes / speed.max(1)).div_ceil(60).max(1);
    (mins(BLUETOOTH_SPEED.1), mins(BLUETOOTH_SPEED.0))
}

/// The ways this device offers, added to a pairing code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extras {
    /// It can make a private Wi-Fi link (Android 8 or newer, Wi-Fi on).
    pub private_wifi: bool,
    /// Its Bluetooth address ("AA:BB:CC:DD:EE:FF"), when Bluetooth is on.
    pub bluetooth: Option<String>,
}

fn bt_ok(a: &str) -> bool {
    a.len() == 17
        && a.split(':').count() == 6
        && a.split(':')
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// A pairing code's text with `extras` added (the code itself is `phone::wire::PairOffer::link`).
///
/// ```
/// use plenty_sync::ways::{with_extras, extras_of, Extras};
/// let e = Extras { private_wifi: true, bluetooth: Some("A0:B1:C2:D3:E4:F5".into()) };
/// let link = with_extras("plentypair://v1?h=192.168.1.5:4000&s=x", &e);
/// assert_eq!(extras_of(&link), e);
/// assert_eq!(extras_of("plentypair://v1?h=192.168.1.5:4000&s=x"), Extras::default());
/// ```
pub fn with_extras(link: &str, extras: &Extras) -> String {
    let mut out = link.to_string();
    if extras.private_wifi {
        out.push_str("&w=1");
    }
    if let Some(b) = extras.bluetooth.as_deref().filter(|b| bt_ok(b)) {
        out.push_str("&b=");
        out.push_str(&b.replace(':', "%3A"));
    }
    out
}

/// The extras in a scanned pairing code (none, for an older app's code).
pub fn extras_of(link: &str) -> Extras {
    let query = link.split_once('?').map_or("", |(_, q)| q);
    let mut e = Extras::default();
    for part in query.split('&') {
        match part.split_once('=') {
            Some(("w", "1")) => e.private_wifi = true,
            Some(("b", v)) => {
                let v = v
                    .replace("%3A", ":")
                    .replace("%3a", ":")
                    .to_ascii_uppercase();
                if bt_ok(&v) {
                    e.bluetooth = Some(v);
                }
            }
            _ => {}
        }
    }
    e
}

/// What a private Wi-Fi link's QR code holds: the link's name and password, for the other phone to join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotCode {
    /// The link's name (SSID) as Android made it.
    pub name: String,
    /// Its password (WPA2 or WPA3, 8 to 63 characters).
    pub password: String,
}

/// The scheme of a private Wi-Fi link's code.
pub const HOTSPOT_SCHEME: &str = "plenty-link";

impl HotspotCode {
    /// The QR code's text.
    ///
    /// ```
    /// use plenty_sync::ways::HotspotCode;
    /// let c = HotspotCode { name: "AndroidShare_1234".into(), password: "a b&c=d!x".into() };
    /// assert_eq!(HotspotCode::parse(&c.link()), Some(c));
    /// ```
    pub fn link(&self) -> String {
        format!(
            "{HOTSPOT_SCHEME}://v1?n={}&p={}",
            crate::link::form_encode(&self.name).replace('+', "%20"),
            crate::link::form_encode(&self.password).replace('+', "%20")
        )
    }

    /// Reads a scanned code, or None.
    pub fn parse(text: &str) -> Option<HotspotCode> {
        let rest = text
            .trim()
            .strip_prefix(HOTSPOT_SCHEME)?
            .strip_prefix("://v1?")?;
        let mut name = None;
        let mut password = None;
        for part in rest.split('&') {
            let (k, v) = part.split_once('=')?;
            let v = crate::link::form_decode_pub(v)?;
            match k {
                "n" => name = Some(v),
                "p" => password = Some(v),
                _ => {}
            }
        }
        let name = name.filter(|n| (1..=32).contains(&n.len()))?;
        let password = password.filter(|p| (8..=63).contains(&p.len()))?;
        Some(HotspotCode { name, password })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn bad_codes_give_nothing() {
        assert_eq!(HotspotCode::parse("plenty-link://v1?n=x&p=short"), None);
        assert_eq!(HotspotCode::parse("plenty-link://v1?p=longenough"), None);
        assert_eq!(HotspotCode::parse("https://v1?n=x&p=longenough"), None);
        assert_eq!(
            extras_of("plentypair://v1?b=not-an-address&w=0"),
            Extras::default()
        );
    }

    #[test]
    fn bluetooth_warning_numbers() {
        assert_eq!(bluetooth_minutes(1), (1, 1));
        let (a, b) = bluetooth_minutes(BLUETOOTH_LIMIT);
        assert_eq!((a, b), (35, 86));
    }
}
