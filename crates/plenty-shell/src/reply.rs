//! Answering another app that asked for files (Plenty Core branch `files-core`, for Plenty Files' "choose a file"
//! and Plenty Gallery's "choose a photo"): Android's `GET_CONTENT`, `PICK`, `OPEN_DOCUMENT`, `CREATE_DOCUMENT` and
//! the ringtone picker open the app with a question; [`asked`] reads it (read by [`read_asked`], plain Rust tested
//! on the computer), the app shows its own screens for choosing, then [`give`] hands back one or more files (or
//! [`cancel`] nothing) and the app closes, back to the app that asked. The shell's small `PlentyReply` does the
//! Android part. The files go through the shell's `PlentyFiles` provider, so they must be covered by the app's
//! `res/xml/plenty_file_paths.xml`; each answer only lets the asking app read them (and write the one it asked to
//! make). The app's manifest gives the `<intent-filter>`s for the questions it answers (docs/SHELL.md "Reply").
//!
//! ```
//! use plenty_shell::reply::{read_asked, Question};
//! let a = read_asked(r#"{"action":"android.intent.action.GET_CONTENT","types":["image/*"],"multiple":true}"#).unwrap();
//! assert_eq!(a.question, Question::Choose);
//! assert!(a.multiple && a.takes("image/png") && !a.takes("text/plain"));
//! ```

use serde_json::Value;

/// What another app asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// One file to read (or several, with [`Asked::multiple`]): `GET_CONTENT`, `PICK`, `OPEN_DOCUMENT`.
    Choose,
    /// A new file to write, named [`Asked::title`]: `CREATE_DOCUMENT`.
    Make,
    /// A sound for a ringtone, notification or alarm: the ringtone picker.
    Ringtone,
}

/// The question, as asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// What's asked.
    pub question: Question,
    /// The types it takes ("image/*", "application/pdf"); empty for any.
    pub types: Vec<String>,
    /// Several may be given.
    pub multiple: bool,
    /// The name it suggests for a new file.
    pub title: Option<String>,
}

impl Asked {
    /// Whether a file of this type may be given (a "*" matches any; the ringtone picker takes sounds).
    pub fn takes(&self, mime: &str) -> bool {
        if self.question == Question::Ringtone {
            return mime.starts_with("audio/") || mime == "application/ogg";
        }
        if self.types.is_empty() {
            return true;
        }
        let mime = mime.to_ascii_lowercase();
        self.types.iter().any(|t| {
            let t = t.trim().to_ascii_lowercase();
            if t == "*/*" || t == "*" || t.is_empty() {
                return true;
            }
            match t.split_once('/') {
                Some((major, "*")) => mime.split_once('/').is_some_and(|(m, _)| m == major),
                _ => t == mime,
            }
        })
    }

    /// The type to hand back for a new file: the one asked, when it names one.
    pub fn new_file_type(&self) -> String {
        self.types
            .iter()
            .find(|t| !t.contains('*'))
            .cloned()
            .unwrap_or_else(|| "application/octet-stream".to_string())
    }
}

/// Reads `PlentyReply.asked`'s JSON (None for a plain open, or anything else).
pub fn read_asked(json: &str) -> Option<Asked> {
    let v: Value = serde_json::from_str(json).ok()?;
    let question = match v.get("action")?.as_str()? {
        "android.intent.action.GET_CONTENT"
        | "android.intent.action.PICK"
        | "android.intent.action.OPEN_DOCUMENT" => Question::Choose,
        "android.intent.action.CREATE_DOCUMENT" => Question::Make,
        "android.intent.action.RINGTONE_PICKER" => Question::Ringtone,
        _ => return None,
    };
    let mut types: Vec<String> = v
        .get("types")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|t| t.len() <= 200)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    types.dedup();
    let title = v
        .get("title")
        .and_then(Value::as_str)
        .map(|t| t.chars().take(255).collect::<String>())
        .filter(|t| !t.trim().is_empty());
    Some(Asked {
        question,
        types,
        multiple: question == Question::Choose
            && v.get("multiple").and_then(Value::as_bool).unwrap_or(false),
        title,
    })
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JValue};

    use crate::phone::{class, Phone};

    const REPLY: &str = "org.plentysoftware.shell.PlentyReply";

    /// What another app asked the app for, when it was opened to answer one (None for a plain open).
    pub fn asked(phone: &Phone) -> Option<super::Asked> {
        let json = phone
            .with_screen("the question couldn't be read", |env, a| {
                let cls = class(env, a, REPLY)?;
                let got = env
                    .call_static_method(
                        &cls,
                        "asked",
                        "(Landroid/app/Activity;)Ljava/lang/String;",
                        &[JValue::Object(a)],
                    )?
                    .l()?;
                let s: String = env.get_string(&jni::objects::JString::from(got))?.into();
                Ok(s)
            })
            .unwrap_or_default();
        super::read_asked(&json)
    }

    /// Hands these files back to the app that asked, and closes (`write`: it may write them; a missing one is made
    /// empty first). False when it couldn't.
    pub fn give(phone: &Phone, paths: &[String], mime: &str, write: bool) -> bool {
        phone
            .with_screen("Those couldn't be handed back", |env, a| {
                let cls = class(env, a, REPLY)?;
                let arr =
                    env.new_object_array(paths.len() as i32, "java/lang/String", JObject::null())?;
                for (i, p) in paths.iter().enumerate() {
                    let s = env.new_string(p)?;
                    env.set_object_array_element(&arr, i as i32, s)?;
                }
                let m = env.new_string(mime)?;
                env.call_static_method(
                    &cls,
                    "give",
                    "(Landroid/app/Activity;[Ljava/lang/String;Ljava/lang/String;Z)Z",
                    &[
                        JValue::Object(a),
                        JValue::Object(&arr),
                        JValue::Object(&m),
                        JValue::Bool(u8::from(write)),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Hands back nothing and closes.
    pub fn cancel(phone: &Phone) {
        let _ = phone.with_screen("the app couldn't close", |env, a| {
            let cls = class(env, a, REPLY)?;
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
pub use android::{asked, cancel, give};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn questions_read_as_the_java_writes_them() {
        let a = read_asked(r#"{"action":"android.intent.action.CREATE_DOCUMENT","types":["text/plain"],"multiple":true,"title":"notes.txt"}"#).unwrap();
        assert_eq!(a.question, Question::Make);
        assert!(!a.multiple);
        assert_eq!(a.title.as_deref(), Some("notes.txt"));
        assert_eq!(a.new_file_type(), "text/plain");
        let r =
            read_asked(r#"{"action":"android.intent.action.RINGTONE_PICKER","types":[]}"#).unwrap();
        assert!(r.takes("audio/mpeg") && !r.takes("image/png"));
        let any = read_asked(r#"{"action":"android.intent.action.PICK","types":["*/*"]}"#).unwrap();
        assert!(any.takes("application/zip"));
        let two = read_asked(r#"{"action":"android.intent.action.GET_CONTENT","types":["image/*","application/pdf"]}"#).unwrap();
        assert!(two.takes("application/pdf") && two.takes("IMAGE/JPEG") && !two.takes("video/mp4"));
        assert_eq!(read_asked(""), None);
        assert_eq!(
            read_asked(r#"{"action":"android.intent.action.VIEW"}"#),
            None
        );
    }
}
