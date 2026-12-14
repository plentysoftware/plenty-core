//! Device-protected storage (docs/SHELL.md "Device-protected storage"): a small file area the app can read before the
//! phone is first unlocked after a restart, when its usual storage (and everything in it) is still locked away. For
//! what must work then: Clock's small settings, its locked copy of the alarms (`alarms-locked.json`, the Kotlin's
//! name) and the shell's alarm plan. Keep it small and keep secrets out: Android protects it with the phone's own
//! key, not the person's PIN.
//!
//! Also [`unlocked`]: whether the phone has been unlocked since it started (until then, the usual storage can't be
//! read, and the app must keep to this one).

use std::collections::BTreeMap;

/// A small set of keys and values kept as one JSON file in device-protected storage ([`values`], [`save_values`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyValues(BTreeMap<String, String>);

impl KeyValues {
    /// Empty.
    pub fn new() -> KeyValues {
        KeyValues::default()
    }

    /// From the file's text. Anything that isn't a JSON object of strings is left out (a broken file is empty, never
    /// a crash); numbers and true/false are kept as their text.
    pub fn parse(text: &str) -> KeyValues {
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text)
        else {
            return KeyValues::default();
        };
        KeyValues(
            map.into_iter()
                .filter_map(|(k, v)| match v {
                    serde_json::Value::String(s) => Some((k, s)),
                    serde_json::Value::Number(n) => Some((k, n.to_string())),
                    serde_json::Value::Bool(b) => Some((k, b.to_string())),
                    _ => None,
                })
                .collect(),
        )
    }

    /// The file's text.
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_else(|_| "{}".into())
    }

    /// The value for `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// Sets `key` to `value`.
    pub fn set(&mut self, key: &str, value: &str) {
        self.0.insert(key.to_string(), value.to_string());
    }

    /// Takes `key` away; whether it was there.
    pub fn remove(&mut self, key: &str) -> bool {
        self.0.remove(key).is_some()
    }

    /// Every key, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

/// Whether `name` is a plain file name in the area (no folders, no `..`, nothing hidden or odd), as every call here
/// insists, so nothing can reach outside it.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;

    use jni::objects::JString;

    use super::{plain_name, KeyValues};
    use crate::phone::Phone;

    /// The app's device-protected files folder (`createDeviceProtectedStorageContext().getFilesDir()`), readable
    /// before the first unlock.
    pub fn dir(phone: &Phone) -> Option<PathBuf> {
        phone
            .with("device storage couldn't be found", |env, c| {
                let protected = env
                    .call_method(c, "isDeviceProtectedStorage", "()Z", &[])?
                    .z()?;
                let dc = if protected {
                    env.new_local_ref(c)?
                } else {
                    env.call_method(
                        c,
                        "createDeviceProtectedStorageContext",
                        "()Landroid/content/Context;",
                        &[],
                    )?
                    .l()?
                };
                let dir = env
                    .call_method(&dc, "getFilesDir", "()Ljava/io/File;", &[])?
                    .l()?;
                let path: JString = env
                    .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                    .l()?
                    .into();
                let s: String = env.get_string(&path)?.into();
                Ok(PathBuf::from(s))
            })
            .ok()
    }

    /// Whether the phone has been unlocked since it started (`UserManager.isUserUnlocked`). Until it has, only this
    /// storage can be read.
    pub fn unlocked(phone: &Phone) -> bool {
        phone
            .with("the lock couldn't be checked", |env, c| {
                let name = env.new_string("user")?;
                let um = env
                    .call_method(
                        c,
                        "getSystemService",
                        "(Ljava/lang/String;)Ljava/lang/Object;",
                        &[(&name).into()],
                    )?
                    .l()?;
                if um.is_null() {
                    return Ok(true);
                }
                env.call_method(&um, "isUserUnlocked", "()Z", &[])?.z()
            })
            // when Android won't say, the usual storage is tried (and fails safely if it's locked)
            .unwrap_or(true)
    }

    fn path(phone: &Phone, name: &str) -> Option<PathBuf> {
        if !plain_name(name) {
            return None;
        }
        dir(phone).map(|d| d.join(name))
    }

    /// The file `name` (a plain name: [`plain_name`]), or None when it isn't there.
    pub fn read(phone: &Phone, name: &str) -> Option<Vec<u8>> {
        std::fs::read(path(phone, name)?).ok()
    }

    /// Writes the file `name` whole: to a new file first, then put in place, so a reader never sees half of it.
    pub fn write(phone: &Phone, name: &str, bytes: &[u8]) -> Result<(), String> {
        let to = path(phone, name).ok_or("that name can't be used in device storage")?;
        let tmp = to.with_extension("plenty-new");
        std::fs::write(&tmp, bytes)
            .map_err(|e| format!("device storage couldn't be written ({e})"))?;
        std::fs::rename(&tmp, &to).map_err(|e| format!("device storage couldn't be written ({e})"))
    }

    /// Takes the file `name` away (nothing happens when it isn't there).
    pub fn remove(phone: &Phone, name: &str) {
        if let Some(p) = path(phone, name) {
            let _ = std::fs::remove_file(p);
        }
    }

    /// The keys and values kept in the file `name` (empty when it isn't there).
    pub fn values(phone: &Phone, name: &str) -> KeyValues {
        read(phone, name)
            .and_then(|b| String::from_utf8(b).ok())
            .map(|t| KeyValues::parse(&t))
            .unwrap_or_default()
    }

    /// Keeps `values` in the file `name`.
    pub fn save_values(phone: &Phone, name: &str, values: &KeyValues) -> Result<(), String> {
        write(phone, name, values.to_json().as_bytes())
    }

    /// Moves one of the app's files from its usual folder into this one, if it's there and this one has none of that
    /// name yet (for an app whose older version kept it in the usual storage). Only when unlocked.
    pub fn move_in(phone: &Phone, name: &str) -> Result<bool, String> {
        if !unlocked(phone) {
            return Ok(false);
        }
        let (Some(to), Some(from)) = (path(phone, name), phone.files().map(|d| d.join(name)))
        else {
            return Ok(false);
        };
        if to.exists() || !from.exists() {
            return Ok(false);
        }
        std::fs::copy(&from, &to).map_err(|e| format!("the file couldn't be moved ({e})"))?;
        let _ = std::fs::remove_file(&from);
        Ok(true)
    }
}

#[cfg(target_os = "android")]
pub use android::{dir, move_in, read, remove, save_values, unlocked, values, write};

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
    fn key_values_round_trip() {
        let mut kv = KeyValues::new();
        kv.set("bar", "4281812815");
        kv.set("unlocked_once", "true");
        assert_eq!(kv.get("bar"), Some("4281812815"));
        let again = KeyValues::parse(&kv.to_json());
        assert_eq!(again, kv);
        assert!(kv.remove("bar"));
        assert!(!kv.remove("bar"));
        assert_eq!(kv.keys().collect::<Vec<_>>(), vec!["unlocked_once"]);
    }

    #[test]
    fn a_broken_file_is_empty() {
        assert_eq!(KeyValues::parse(""), KeyValues::new());
        assert_eq!(KeyValues::parse("[1]"), KeyValues::new());
        let kv = KeyValues::parse("{\"a\":\"x\",\"n\":5,\"b\":true,\"o\":{},\"l\":[1],\"z\":null}");
        assert_eq!(kv.get("a"), Some("x"));
        assert_eq!(kv.get("n"), Some("5"));
        assert_eq!(kv.get("b"), Some("true"));
        assert_eq!(kv.keys().count(), 3);
    }

    #[test]
    fn only_plain_names() {
        assert!(plain_name("alarms-locked.json"));
        assert!(plain_name("plenty_rings.json"));
        for bad in [
            "",
            "../x",
            "a/b",
            ".hidden",
            "..",
            "a b",
            "é.json",
            &"x".repeat(101),
        ] {
            assert!(!plain_name(bad), "{bad}");
        }
    }
}
