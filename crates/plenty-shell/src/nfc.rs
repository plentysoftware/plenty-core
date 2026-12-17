//! NFC stickers (Plenty Core, branch `joey-core`, for Little Joey's stickers; Plenty Code Scanner's NFC later). A
//! sticker holds one NDEF link, `plenty-<app>:<what>` (Little Joey's `plenty-littlejoey:log/nappy-wet`). Tapping it
//! opens the app through its manifest's `NDEF_DISCOVERED` filter for its own scheme, and [`opened_with`] gives the
//! `<what>`. Writing a sticker from Settings: [`write`] waits for the next sticker held to the phone (Android's reader
//! mode, only while the app is open), and [`write_result`] says how it went. Nothing else on a sticker is read, and
//! nothing is sent anywhere (docs/SHELL.md "NFC").
//!
//! Plenty Code Scanner reads and writes any tag (branch `codes-core`): [`android::start_reading`] reads every tag held to
//! the phone while the app is open ([`android::take_tag`] gives its [`TagRead`]: kind, size, bytes used, whether it can
//! be written, its id and its NDEF message as bytes, which `plenty_codes::ndef` reads); [`android::write_message`]
//! writes an NDEF message (formatting an empty tag, and locking it after the app's one question), and
//! [`android::write_outcome`] says how it went in the words the app needs.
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

/// A tag read while the app was open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagRead {
    /// "NTAG215", "MIFARE Ultralight", "MIFARE Classic", "ISO-DEP" or "NFC tag".
    pub kind: String,
    /// Bytes it holds (0 when unknown).
    pub size: u32,
    /// Bytes used by its message.
    pub used: u32,
    /// It can be written (not locked).
    pub writable: bool,
    /// Its id (shown only in "Show the raw text").
    pub id: String,
    /// The NDEF message (empty for a blank tag).
    pub ndef: Vec<u8>,
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Bytes as the hex the shell takes.
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl TagRead {
    /// Reads the shell's line: `kind|size|used|writable|id|ndef` (numbers in decimal, id and NDEF in hex).
    ///
    /// ```
    /// use plenty_shell::nfc::TagRead;
    /// let t = TagRead::from_line("NTAG215|504|46|1|04a1|d10101550174").unwrap();
    /// assert_eq!((t.kind.as_str(), t.size, t.used, t.writable), ("NTAG215", 504, 46, true));
    /// assert_eq!(t.ndef, vec![0xd1, 1, 1, 0x55, 1, 0x74]);
    /// assert!(TagRead::from_line("junk").is_none());
    /// ```
    pub fn from_line(line: &str) -> Option<TagRead> {
        let mut p = line.split('|');
        let kind = p.next()?.trim();
        let size = p.next()?.parse().ok()?;
        let used = p.next()?.parse().ok()?;
        let writable = p.next()? == "1";
        let id = p.next()?.to_string();
        let ndef = unhex(p.next()?)?;
        (!kind.is_empty() && kind.len() <= 40 && id.len() <= 64).then(|| TagRead {
            kind: kind.to_string(),
            size,
            used,
            writable,
            id,
            ndef,
        })
    }
}

/// How writing a message went (Plenty Code Scanner's words).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Still waiting for a tag ("Hold a tag to the back of the phone").
    Waiting,
    /// "Written · 62 of 504 bytes used".
    Written {
        /// Bytes used.
        used: u32,
        /// Bytes the tag holds.
        size: u32,
    },
    /// "This tag's too small: it holds 137 bytes".
    TooSmall(u32),
    /// "This tag's locked".
    Locked,
    /// "Moved too soon. Hold it still and try again".
    MovedTooSoon,
    /// "This tag can't take a message" (not NDEF, or anything else).
    Failed,
}

impl Outcome {
    /// Reads the shell's line: `wait`, `done <used> <size>`, `small <size>`, `locked`, `moved`, `failed`.
    ///
    /// ```
    /// use plenty_shell::nfc::Outcome;
    /// assert_eq!(Outcome::from_line("done 62 504"), Outcome::Written { used: 62, size: 504 });
    /// assert_eq!(Outcome::from_line("small 137"), Outcome::TooSmall(137));
    /// assert_eq!(Outcome::from_line("wait"), Outcome::Waiting);
    /// assert_eq!(Outcome::from_line("??"), Outcome::Failed);
    /// ```
    pub fn from_line(line: &str) -> Outcome {
        let mut p = line.split_whitespace();
        let n = |x: Option<&str>| x.and_then(|v| v.parse().ok()).unwrap_or(0);
        match p.next() {
            Some("wait") => Outcome::Waiting,
            Some("done") => Outcome::Written {
                used: n(p.next()),
                size: n(p.next()),
            },
            Some("small") => Outcome::TooSmall(n(p.next())),
            Some("locked") => Outcome::Locked,
            Some("moved") => Outcome::MovedTooSoon,
            _ => Outcome::Failed,
        }
    }

    /// The words to show.
    pub fn words(&self) -> String {
        match self {
            Outcome::Waiting => "Hold a tag to the back of the phone".into(),
            Outcome::Written { used, size } => format!("Written · {used} of {size} bytes used"),
            Outcome::TooSmall(size) => format!("This tag's too small: it holds {size} bytes"),
            Outcome::Locked => "This tag's locked".into(),
            Outcome::MovedTooSoon => "Moved too soon. Hold it still and try again".into(),
            Outcome::Failed => "This tag can't take a message".into(),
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

    fn line(phone: &Phone, method: &str, what: &str) -> Option<String> {
        phone
            .with_screen(what, |env, a| {
                let cls = class(env, a, NFC)?;
                let v = env
                    .call_static_method(&cls, method, "()Ljava/lang/String;", &[])?
                    .l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let out: String = env.get_string(&JString::from(v))?.into();
                Ok(Some(out))
            })
            .ok()
            .flatten()
    }

    fn screen_call(phone: &Phone, method: &str, what: &str) -> Result<(), String> {
        phone.with_screen(what, |env, a| {
            let cls = class(env, a, NFC)?;
            env.call_static_method(
                &cls,
                method,
                "(Landroid/app/Activity;)V",
                &[JValue::Object(a)],
            )?;
            Ok(())
        })
    }

    /// Whether the phone has NFC at all (on or off).
    pub fn has_nfc(phone: &Phone) -> bool {
        phone
            .with("NFC couldn't be checked", |env, c| {
                let cls = class(env, c, NFC)?;
                env.call_static_method(
                    &cls,
                    "hasNfc",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Reads every tag held to the phone while the app's screen is open (Android's reader mode), until
    /// [`stop_reading`].
    pub fn start_reading(phone: &Phone) -> Result<(), String> {
        screen_call(phone, "startReading", "tags couldn't be read")
    }

    /// Stops reading tags.
    pub fn stop_reading(phone: &Phone) -> Result<(), String> {
        screen_call(phone, "stopReading", "tag reading couldn't stop")
    }

    /// The last tag read, once.
    pub fn take_tag(phone: &Phone) -> Option<super::TagRead> {
        super::TagRead::from_line(&line(phone, "takeTag", "the tag couldn't be read")?)
    }

    /// The NDEF message the app was opened with (a tag tapped while it was closed, `NDEF_DISCOVERED`), once.
    pub fn opened_with_message(phone: &Phone) -> Option<Vec<u8>> {
        let hex = phone
            .with_screen("the tag couldn't be read", |env, a| {
                let cls = class(env, a, NFC)?;
                let v = env
                    .call_static_method(
                        &cls,
                        "takeMessage",
                        "(Landroid/app/Activity;)Ljava/lang/String;",
                        &[JValue::Object(a)],
                    )?
                    .l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let out: String = env.get_string(&JString::from(v))?.into();
                Ok(Some(out))
            })
            .ok()
            .flatten()?;
        super::unhex(&hex)
    }

    /// Waits for the next tag held to the phone and writes `ndef` to it (formatting an empty tag), locking it
    /// afterwards when `lock` (after the app's one question).
    pub fn write_message(phone: &Phone, ndef: &[u8], lock: bool) -> Result<(), String> {
        let hex = super::hex(ndef);
        phone.with_screen("the tag couldn't be written", |env, a| {
            let cls = class(env, a, NFC)?;
            let h = env.new_string(&hex)?;
            env.call_static_method(
                &cls,
                "writeMessage",
                "(Landroid/app/Activity;Ljava/lang/String;Z)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&h),
                    JValue::Bool(u8::from(lock)),
                ],
            )?;
            Ok(())
        })
    }

    /// How the last [`write_message`] went.
    pub fn write_outcome(phone: &Phone) -> super::Outcome {
        line(phone, "outcome", "the tag couldn't be checked")
            .map(|l| super::Outcome::from_line(&l))
            .unwrap_or(super::Outcome::Failed)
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
pub use android::{
    available, cancel, has_nfc, opened_with, opened_with_message, start_reading, stop_reading,
    take_tag, write, write_message, write_outcome, write_result,
};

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
