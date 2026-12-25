//! The share menu (Plenty Core 0.34.7; Declan, 25 Dec 2026), for a contact card and anything else shareable: the one
//! centred Plenty menu over the blurred page, with
//! - **Share with a family member (Plenty Connect)**: the app's own share sheet for the thing's record
//!   ([`crate::share::Sheet`], who in the household sees it), only when the app is joined;
//! - **Share with a QR code**: the thing as a QR code over everything (a contact's vCard, or a link), as big as the
//!   screen allows, Back or Done closing it;
//! - **Share somewhere else**: Android's share sheet with the thing as a file (a contact as a `.vcf`), through the
//!   shell's FileProvider (`plenty_shell::files::shared_file`, then `share_file`).
//!
//! [`crate::share_menu_glue!`] opens it and the QR code; this holds the choices and the vCard.
//!
//! **Plenty Core 0.34.8 (Declan's feedback 3 and 4, the Standard 5.0.0 §0c B9 and C15):** the menu is roomier (72px
//! rows, each with its icon and a line saying what it does, a faint line between them), and the QR code carries the
//! logo of the app it's shared from, never another app's: the app sets its own with `set_qr_logo` (Contacts' logo
//! while Contacts shows, Talk's in Talk), and with none set the code has no logo.
//!
//! ```
//! use plenty_ui::share_menu::{file_name, vcard, ways, Way};
//! assert_eq!(ways(true), [Way::Family, Way::Qr, Way::Elsewhere]);
//! assert_eq!(ways(false), [Way::Qr, Way::Elsewhere], "not joined: no family to share with");
//! let card = vcard("Cafe Plenty", &["+61 2 5550 0100"], &["hello@example.org"]);
//! assert!(card.starts_with("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Cafe Plenty\r\n"));
//! assert_eq!(file_name("Cafe Plenty", "vcf"), "Cafe_Plenty.vcf");
//! ```

use crate::words::word;

/// One way to share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// With a family member, through Plenty Connect.
    Family,
    /// As a QR code on the screen.
    Qr,
    /// Through Android's share sheet, as a file.
    Elsewhere,
}

impl Way {
    /// Its row's words.
    pub fn label(self) -> &'static str {
        match self {
            Way::Family => word("plenty_core_share_family"),
            Way::Qr => word("plenty_core_share_qr"),
            Way::Elsewhere => word("plenty_core_share_elsewhere"),
        }
    }

    /// The line under its words, saying what it does (Plenty Core 0.34.8, the redesign's page 17).
    pub fn line(self) -> &'static str {
        match self {
            Way::Family => word("plenty_core_share_family_line"),
            Way::Qr => word("plenty_core_share_qr_line"),
            Way::Elsewhere => word("plenty_core_share_elsewhere_line"),
        }
    }

    /// Its row's icon's name ([`crate::icons::svg`]).
    pub fn icon(self) -> &'static str {
        match self {
            Way::Family => "plenty-connect",
            Way::Qr => "qr-code",
            Way::Elsewhere => "share",
        }
    }
}

/// What a screen reader hears for the logo in a QR code's middle: "Contacts logo".
///
/// ```
/// assert_eq!(plenty_ui::share_menu::logo_label("Contacts"), "Contacts logo");
/// ```
pub fn logo_label(app: &str) -> String {
    crate::words::fill("plenty_core_qr_logo", &[app])
}

/// The rows, in order: the family first when the app is joined to Plenty Connect.
pub fn ways(joined: bool) -> Vec<Way> {
    let all = [Way::Family, Way::Qr, Way::Elsewhere];
    all.into_iter()
        .filter(|w| joined || *w != Way::Family)
        .collect()
}

/// The way picked from the menu's row number (`None`: cancelled).
pub fn picked(ways: &[Way], row: Option<usize>) -> Option<Way> {
    row.and_then(|i| ways.get(i).copied())
}

/// vCard's escaping: backslash, comma, semicolon and new lines.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ',' => out.push_str("\\,"),
            ';' => out.push_str("\\;"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// A contact as a vCard 3.0 (what Android's contacts and every phone read), its name, numbers and email addresses.
pub fn vcard(name: &str, phones: &[&str], emails: &[&str]) -> String {
    let n = escaped(name);
    let mut out = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:{n}\r\nN:;{n};;;\r\n");
    for p in phones.iter().filter(|p| !p.trim().is_empty()) {
        out.push_str(&format!("TEL;TYPE=CELL:{}\r\n", escaped(p.trim())));
    }
    for e in emails.iter().filter(|e| !e.trim().is_empty()) {
        out.push_str(&format!("EMAIL:{}\r\n", escaped(e.trim())));
    }
    out.push_str("END:VCARD\r\n");
    out
}

/// A file name for the thing ("Cafe_Plenty.vcf"): letters, digits, `.`, `_` and `-` kept, as the shell's shared
/// folder keeps them; "shared" when nothing's left.
pub fn file_name(name: &str, ext: &str) -> String {
    let safe: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = if safe.trim_matches('_').is_empty() {
        "shared".to_string()
    } else {
        safe
    };
    format!("{stem}.{ext}")
}

/// Opens the share menu and the QR code for the app's window type (see [`crate::share_menu`]); the app also uses
/// [`crate::menu_glue!`], whose `open_centred` this opens, and exports `PlentyQrHost` beside `PlentyTheme`.
///
/// - `open_share(&window, title, joined, then)`: the roomy menu; `then` gets the [`Way`] picked (nothing when
///   cancelled);
/// - `open_qr(&window, title, text, line)`: `text` as a QR code over everything (false when it's too long for one),
///   with the logo `set_qr_logo` last set in its middle;
/// - `set_qr_logo(&window, svg, app)` (Plenty Core 0.34.8): the sharing app's own logo (its launcher picture as SVG)
///   and its name for screen readers ("Contacts"); an app with several faces (Talk's Phone, Messages and Contacts)
///   sets the one showing; `svg` empty takes the logo away.
///
/// ```ignore
/// plenty_ui::menu_glue!(TalkWindow);
/// plenty_ui::share_menu_glue!(TalkWindow);
/// open_share(&win, "Share Cafe Plenty", joined, move |way| match way { … });
/// ```
#[macro_export]
macro_rules! share_menu_glue {
    ($window:ty) => {
        /// Opens the share menu; `then` gets the way picked (not called when it's cancelled).
        #[allow(dead_code)]
        pub(crate) fn open_share(
            w: &$window,
            title: &str,
            joined: bool,
            then: impl FnOnce($crate::share_menu::Way) + 'static,
        ) {
            use slint::ComponentHandle;
            let ways = $crate::share_menu::ways(joined);
            let items: Vec<MenuItem> = ways
                .iter()
                .map(|way| MenuItem {
                    title: way.label().into(),
                    line: way.line().into(),
                    ticked: false,
                    danger: false,
                })
                .collect();
            let icons: Vec<slint::Image> = ways
                .iter()
                .map(|way| {
                    $crate::icons::svg(way.icon())
                        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
                        .unwrap_or_default()
                })
                .collect();
            open_centred(w, title, items, move |row| {
                if let Some(way) = $crate::share_menu::picked(&ways, row) {
                    then(way);
                }
            });
            // the roomier menu with its icons (Plenty Core 0.34.8, Declan's feedback 3)
            let g = w.global::<PlentyMenuHost>();
            g.set_icons(slint::ModelRc::new(slint::VecModel::from(icons)));
            g.set_roomy(true);
        }

        /// The sharing app's own logo in the middle of every QR code it shows (Plenty Core 0.34.8, Declan's
        /// feedback 4): `svg` its launcher picture, `app` its name for screen readers; `svg` empty for none.
        #[allow(dead_code)]
        pub(crate) fn set_qr_logo(w: &$window, svg: &[u8], app: &str) {
            use slint::ComponentHandle;
            let g = w.global::<PlentyQrHost>();
            let logo = if svg.is_empty() {
                None
            } else {
                slint::Image::load_from_svg_data(svg).ok()
            };
            g.set_has_logo(logo.is_some());
            g.set_logo(logo.unwrap_or_default());
            g.set_logo_label($crate::share_menu::logo_label(app).into());
        }

        /// Shows `text` as a QR code over everything, with `title` above and `line` under it; false when it's too
        /// long for a code.
        #[allow(dead_code)]
        pub(crate) fn open_qr(w: &$window, title: &str, text: &str, line: &str) -> bool {
            use slint::ComponentHandle;
            let Some((pw, ph, px)) = $crate::qr::rgba(text, 8) else {
                return false;
            };
            let code = slint::Image::from_rgba8(
                slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, pw, ph),
            );
            let g = w.global::<PlentyQrHost>();
            g.set_title($crate::words::no_lone_word(title).into());
            g.set_code(code);
            g.set_code_label(title.into());
            g.set_line(line.into());
            g.set_done_label($crate::words::word("plenty_core_share_done").into());
            g.set_open(true);
            true
        }
    };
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
    fn the_rows_and_the_one_picked() {
        let w = ways(true);
        assert_eq!(picked(&w, Some(1)), Some(Way::Qr));
        assert_eq!(picked(&w, None), None);
        assert_eq!(picked(&w, Some(9)), None);
        let family = "Share with a family member (Plenty Connect)";
        assert_eq!(Way::Family.label(), family);
        assert_eq!(Way::Elsewhere.label(), "Share somewhere else");
        // every row says what it does and has an icon Core has (Plenty Core 0.34.8)
        for way in ways(true) {
            assert!(!way.line().is_empty() && !way.line().starts_with("plenty_core_"));
            assert!(crate::icons::svg(way.icon()).is_some(), "{}", way.icon());
        }
        assert_eq!(logo_label("Talk"), "Talk logo");
    }

    #[test]
    fn a_vcard_escapes_what_it_must() {
        let card = vcard("Smith, Ann; Jr", &["0412 345 678", " "], &[]);
        assert!(card.contains("FN:Smith\\, Ann\\; Jr\r\n"), "{card}");
        assert!(card.contains("TEL;TYPE=CELL:0412 345 678\r\n"));
        // an empty number is left out
        assert_eq!(card.matches("TEL").count(), 1);
        assert!(card.ends_with("END:VCARD\r\n"));
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("Ann/Bob", "vcf"), "Ann_Bob.vcf");
        assert_eq!(file_name("  ", "vcf"), "shared.vcf");
        assert_eq!(file_name("Zoë", "vcf"), "Zo_.vcf");
    }
}
