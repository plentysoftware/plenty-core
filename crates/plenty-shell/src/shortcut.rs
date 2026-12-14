//! Launcher shortcuts with their own icons, and pinning one to the home screen (docs/SHELL.md "Shortcuts"): Wallet's
//! "Add to home screen" for one card and its most-used cards on the icon's menu (`card-<id>`), through Android's
//! own `ShortcutManager` and the shell's small `PlentyShortcut`. Each opens the app at its place (read with
//! `widget::opened_at`). Ids are kept, so a shortcut someone pinned from the older app is updated, not lost.
//!
//! An icon is the app's own drawable, or a [`ShortcutIcon::Badge`]: a round badge in a colour with up to three
//! letters, drawn as Wallet 0.20.4 drew a card's (the letters bold, a third of the badge high, centred).
//!
//! ```
//! use plenty_shell::shortcut::{Shortcut, ShortcutIcon};
//! let s = Shortcut::new("card-42", "FreshMart Rewards", "card:42")
//!     .icon(ShortcutIcon::Badge { colour: 0xFF1E5FB4, on: 0xFFFFFFFF, letters: "FR".into() });
//! assert!(s.to_json().contains("\"letters\":\"FR\""));
//! ```

use serde::Serialize;

/// The longest a shortcut's short label is (Wallet 0.20.4 cut a card's name to 24 characters).
pub const SHORT_MAX: usize = 24;

/// The longest its long label is.
pub const LONG_MAX: usize = 100;

/// The most letters a badge shows.
pub const LETTERS_MAX: usize = 3;

/// A shortcut's icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutIcon {
    /// The app's own icon.
    App,
    /// One of the app's drawables, by name (`w_ic_add`).
    Drawable(String),
    /// A round badge in `colour` (0xAARRGGBB) with `letters` in `on`.
    Badge {
        /// The badge's colour.
        colour: u32,
        /// The letters' colour.
        on: u32,
        /// Up to [`LETTERS_MAX`] letters ("FR").
        letters: String,
    },
}

/// One launcher shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// Its id (Wallet: `card-<id>`, the older app's).
    pub id: String,
    /// Its label (cut to [`SHORT_MAX`] characters on the icon).
    pub label: String,
    /// Its longer label, where the launcher has room (cut to [`LONG_MAX`]); the label when empty.
    pub long_label: String,
    /// The place it opens the app at (`plenty_open`).
    pub place: String,
    /// Its icon.
    pub icon: ShortcutIcon,
}

#[derive(Serialize)]
struct Wire<'a> {
    id: &'a str,
    label: String,
    long: String,
    open: &'a str,
    drawable: &'a str,
    badge: Option<u32>,
    on: u32,
    letters: String,
}

fn plain(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect()
}

impl Shortcut {
    /// A shortcut with the app's icon.
    pub fn new(id: &str, label: &str, place: &str) -> Shortcut {
        Shortcut {
            id: id.into(),
            label: label.into(),
            long_label: String::new(),
            place: place.into(),
            icon: ShortcutIcon::App,
        }
    }

    /// The same with this icon.
    pub fn icon(mut self, icon: ShortcutIcon) -> Shortcut {
        self.icon = icon;
        self
    }

    /// Whether Android would take it: a plain id and a label.
    pub fn usable(&self) -> bool {
        !self.id.is_empty()
            && self.id.chars().count() <= 200
            && !self.id.chars().any(char::is_control)
            && !self.label.trim().is_empty()
    }

    /// As the shell's `PlentyShortcut` reads it: labels cut, a badge's letters cut to [`LETTERS_MAX`].
    pub fn to_json(&self) -> String {
        let long = if self.long_label.trim().is_empty() {
            &self.label
        } else {
            &self.long_label
        };
        let (drawable, badge, on, letters) = match &self.icon {
            ShortcutIcon::App => ("", None, 0, String::new()),
            ShortcutIcon::Drawable(d) => (d.as_str(), None, 0, String::new()),
            ShortcutIcon::Badge {
                colour,
                on,
                letters,
            } => ("", Some(*colour), *on, plain(letters, LETTERS_MAX)),
        };
        serde_json::to_string(&Wire {
            id: &self.id,
            label: plain(&self.label, SHORT_MAX),
            long: plain(long, LONG_MAX),
            open: &self.place,
            drawable,
            badge,
            on,
            letters,
        })
        .unwrap_or_default()
    }
}

/// The shortcuts as the shell's `PlentyShortcut` reads a list of them; ones Android wouldn't take are left out.
pub fn list_json(all: &[Shortcut]) -> String {
    let items: Vec<String> = all
        .iter()
        .filter(|s| s.usable())
        .map(Shortcut::to_json)
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use super::{list_json, Shortcut};
    use crate::phone::{class, Phone};

    const SHORTCUT: &str = "org.plentysoftware.shell.PlentyShortcut";

    /// Whether the home screen takes pinned shortcuts (`ShortcutManager.isRequestPinShortcutSupported`). When it
    /// doesn't, say "Your home screen doesn't take shortcuts."
    pub fn can_pin(phone: &Phone) -> bool {
        phone
            .with("the home screen couldn't be asked", |env, c| {
                let cls = class(env, c, SHORTCUT)?;
                env.call_static_method(
                    &cls,
                    "canPin",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Asks the home screen to pin `shortcut` (`requestPinShortcut`): true when it was asked (the home screen then
    /// shows its own question), false when it doesn't take shortcuts or the shortcut isn't usable.
    pub fn pin(phone: &Phone, shortcut: &Shortcut) -> bool {
        if !shortcut.usable() {
            return false;
        }
        let json = shortcut.to_json();
        phone
            .with_screen("the shortcut couldn't be pinned", |env, a| {
                let cls = class(env, a, SHORTCUT)?;
                let j = env.new_string(&json)?;
                env.call_static_method(
                    &cls,
                    "pin",
                    "(Landroid/content/Context;Ljava/lang/String;)Z",
                    &[JValue::Object(a), JValue::Object(&j)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Sets the app's shortcuts on its icon's menu, in this order (Android shows four or five), and updates any
    /// pinned ones with the same ids. An empty list takes them all off the menu (pinned ones stay).
    pub fn set(phone: &Phone, all: &[Shortcut]) -> Result<(), String> {
        let json = list_json(all);
        phone.with("the shortcuts couldn't be set", |env, c| {
            let cls = class(env, c, SHORTCUT)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "set",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{can_pin, pin, set};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn what_the_java_reads() {
        let s = Shortcut::new("card-1", "Townsville Community Library card", "card:1").icon(
            ShortcutIcon::Badge {
                colour: 0xFF7B3FA0,
                on: 0xFFFFFFFF,
                letters: "TCLX".into(),
            },
        );
        let v: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
        assert_eq!(v["label"], "Townsville Community Lib");
        assert_eq!(v["long"], "Townsville Community Library card");
        assert_eq!(v["open"], "card:1");
        assert_eq!(v["badge"], 0xFF7B3FA0u32);
        assert_eq!(v["letters"], "TCL");
        let d: serde_json::Value = serde_json::from_str(
            &Shortcut::new("add", "Add a card", "add")
                .icon(ShortcutIcon::Drawable("w_ic_add".into()))
                .to_json(),
        )
        .unwrap();
        assert_eq!(
            (d["drawable"].as_str(), d["badge"].is_null()),
            (Some("w_ic_add"), true)
        );
    }

    #[test]
    fn unusable_ones_are_left_out() {
        let good = Shortcut::new("card-2", "Servo", "card:2");
        let no_label = Shortcut::new("card-3", "  ", "card:3");
        let no_id = Shortcut::new("", "Gift card", "card:4");
        let list: serde_json::Value =
            serde_json::from_str(&list_json(&[good, no_label, no_id])).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list_json(&[]), "[]");
    }
}
