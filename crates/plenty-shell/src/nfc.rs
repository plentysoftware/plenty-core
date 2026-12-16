//! NFC stickers (Plenty Core, branch `joey-core`, for Little Joey's stickers; Plenty Code Scanner's NFC later). A
//! sticker holds one NDEF link, `plenty-<app>:<what>` (Little Joey's `plenty-littlejoey:log/nappy-wet`). Tapping it
//! opens the app through its manifest's `NDEF_DISCOVERED` filter for its own scheme, and [`opened_with`] gives the
//! `<what>`. Writing a sticker from Settings: [`write`] waits for the next sticker held to the phone (Android's reader
//! mode, only while the app is open), and [`write_result`] says how it went. Nothing else on a sticker is read, and
//! nothing is sent anywhere (docs/SHELL.md "NFC").
//!
//! ```
//! use plenty_shell::nfc::{link, what};
//! assert_eq!(link("littlejoey", "log/nappy-wet").as_deref(), Some("plenty-littlejoey:log/nappy-wet"));
//! assert_eq!(what("littlejoey", "plenty-littlejoey:log/nappy-wet").as_deref(), Some("log/nappy-wet"));
//! assert_eq!(what("littlejoey", "plenty-notes:x"), None);
//! ```

/// The longest `<what>` a sticker may carry.
pub const MAX_WHAT: usize = 120;

fn ok_what(w: &str) -> bool {
    !w.is_empty()
        && w.len() <= MAX_WHAT
        && w.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./=&".contains(&b))
}

/// The link a sticker for `app` holds to mean `what` (letters, digits and `-_./=&` only).
pub fn link(app: &str, what: &str) -> Option<String> {
    (ok_what(what)
        && app
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && !app.is_empty())
    .then(|| format!("plenty-{app}:{what}"))
}

/// The `<what>` in a sticker's link, if it's `app`'s and well formed.
pub fn what(app: &str, link: &str) -> Option<String> {
    let rest = link
        .trim()
        .strip_prefix("plenty-")?
        .strip_prefix(app)?
        .strip_prefix(':')?;
    let rest = rest.trim_start_matches('/');
    ok_what(rest).then(|| rest.to_string())
}

/// How writing a sticker went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    /// Still waiting for a sticker.
    Waiting,
    /// Written.
    Done,
    /// The sticker couldn't take it (locked, too small, not NDEF).
    Failed,
}

impl Written {
    /// From the shell's number for it (0 waiting, 1 done, 2 failed).
    pub fn from_code(c: i32) -> Written {
        match c {
            1 => Written::Done,
            2 => Written::Failed,
            _ => Written::Waiting,
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::Written;
    use crate::phone::{class, Phone};

    const NFC: &str = "org.plentysoftware.shell.PlentyNfc";

    /// Whether the phone has NFC and it's turned on.
    pub fn available(phone: &Phone) -> bool {
        phone
            .with("NFC couldn't be checked", |env, c| {
                let cls = class(env, c, NFC)?;
                env.call_static_method(
                    &cls,
                    "available",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// The link of the sticker the app's screen was opened with, if it was (`NDEF_DISCOVERED`). Read once: a second
    /// call gives None until the next sticker.
    pub fn opened_with(phone: &Phone, app: &str) -> Option<String> {
        let link = phone
            .with_screen("the sticker couldn't be read", |env, a| {
                let cls = class(env, a, NFC)?;
                let v = env
                    .call_static_method(
                        &cls,
                        "takeLink",
                        "(Landroid/app/Activity;)Ljava/lang/String;",
                        &[JValue::Object(a)],
                    )?
                    .l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let s = JString::from(v);
                let out: String = env.get_string(&s)?.into();
                Ok(Some(out))
            })
            .ok()
            .flatten()?;
        super::what(app, &link)
    }

    /// Waits for the next sticker held to the phone and writes `link` to it (the screen must be open).
    pub fn write(phone: &Phone, link: &str) -> Result<(), String> {
        phone.with_screen("the sticker couldn't be written", |env, a| {
            let cls = class(env, a, NFC)?;
            let l = env.new_string(link)?;
            env.call_static_method(
                &cls,
                "write",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(a), JValue::Object(&l)],
            )?;
            Ok(())
        })
    }

    /// How the last [`write`] went.
    pub fn write_result(phone: &Phone) -> Written {
        phone
            .with("the sticker couldn't be checked", |env, c| {
                let cls = class(env, c, NFC)?;
                env.call_static_method(&cls, "result", "()I", &[])?.i()
            })
            .map(Written::from_code)
            .unwrap_or(Written::Failed)
    }

    /// Stops waiting for a sticker.
    pub fn cancel(phone: &Phone) {
        let _ = phone.with_screen("the sticker wait couldn't stop", |env, a| {
            let cls = class(env, a, NFC)?;
            env.call_static_method(
                &cls,
                "cancel",
                "(Landroid/app/Activity;)V",
                &[JValue::Object(a)],
            )?;
            Ok(())
        });
    }
}

#[cfg(target_os = "android")]
pub use android::{available, cancel, opened_with, write, write_result};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_what() {
        assert_eq!(link("littlejoey", ""), None);
        assert_eq!(link("littlejoey", "log/nappy wet"), None);
        assert_eq!(link("Little", "x"), None);
        assert_eq!(
            what("littlejoey", "plenty-littlejoey://log/bottle").as_deref(),
            Some("log/bottle")
        );
        assert_eq!(what("littlejoey", "plenty-littlejoey:"), None);
        assert_eq!(
            what(
                "littlejoey",
                &format!("plenty-littlejoey:{}", "a".repeat(200))
            ),
            None
        );
        assert_eq!(Written::from_code(1), Written::Done);
        assert_eq!(Written::from_code(0), Written::Waiting);
    }
}
