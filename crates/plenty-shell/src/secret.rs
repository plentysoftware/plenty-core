//! Secrets sealed by the Keystore (docs/SHELL.md "Secret"): the backup password, kept as the Kotlin
//! `PlentyBackupLock` keeps it (its Keystore alias and preferences file), so a password set by an old app carries
//! over. The secret itself never goes in a log.

use jni::objects::{JObject, JString, JValue};

use crate::phone::{class, Phone};

const CLASS: &str = "org.plentysoftware.shell.PlentySecret";
/// The backup password's Keystore alias, preferences file and entry (the Kotlin `PlentyBackupLock`).
const BACKUP: (&str, &str, &str) = (
    "plenty_backup_lock",
    "plenty_backup_password",
    "plenty_backup_password",
);

/// Whether a backup password is set.
pub fn has_backup_password(phone: &Phone) -> bool {
    let (file, _, pref) = BACKUP;
    phone
        .with("the backup password couldn't be checked", |env, c| {
            let cls = class(env, c, CLASS)?;
            let (f, p) = (env.new_string(file)?, env.new_string(pref)?);
            env.call_static_method(
                &cls,
                "has",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Z",
                &[JValue::Object(c), JValue::Object(&f), JValue::Object(&p)],
            )?
            .z()
        })
        .unwrap_or(false)
}

/// Sets the backup password, or forgets it with None.
pub fn set_backup_password(phone: &Phone, password: Option<&str>) -> Result<(), String> {
    let (file, alias, pref) = BACKUP;
    let ok = phone.with("the backup password couldn't be kept", |env, c| {
        let cls = class(env, c, CLASS)?;
        let (f, a, p) = (env.new_string(file)?, env.new_string(alias)?, env.new_string(pref)?);
        let v = match password {
            Some(s) => JObject::from(env.new_string(s)?),
            None => JObject::null(),
        };
        env.call_static_method(
            &cls,
            "set",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
            &[JValue::Object(c), JValue::Object(&f), JValue::Object(&a), JValue::Object(&p), JValue::Object(&v)],
        )?
        .z()
    })?;
    if ok {
        Ok(())
    } else {
        Err("The backup password couldn't be kept safely on this phone.".into())
    }
}

/// The backup password, if one is set and the Keystore opens it.
pub fn backup_password(phone: &Phone) -> Option<String> {
    let (file, alias, pref) = BACKUP;
    phone
        .with("the backup password couldn't be read", |env, c| {
            let cls = class(env, c, CLASS)?;
            let (f, a, p) = (env.new_string(file)?, env.new_string(alias)?, env.new_string(pref)?);
            let got = env
                .call_static_method(
                    &cls,
                    "get",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(c), JValue::Object(&f), JValue::Object(&a), JValue::Object(&p)],
                )?
                .l()?;
            if got.is_null() {
                return Ok(None);
            }
            let s: String = env.get_string(&JString::from(got))?.into();
            Ok(Some(s))
        })
        .ok()
        .flatten()
}

/// The preferences file other secrets are kept in (Plenty Core branch `weather-core`).
const SECRETS_FILE: &str = "plenty_secrets";

/// Whether `name` is a plain secret name: letters, digits and `_`, 1 to 40 of them.
pub fn plain_name(name: &str) -> bool {
    (1..=40).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Keeps an app's own secret by name (Weather's Open-Meteo key, `om_key`), sealed the same way as the backup
/// password under its own Keystore key (alias `plenty_secret_<name>`, in the preferences file `plenty_secrets`);
/// None forgets it. The secret never goes in a log (Plenty Core branch `weather-core`).
pub fn keep(phone: &Phone, name: &str, secret: Option<&str>) -> Result<(), String> {
    if !plain_name(name) {
        return Err("That secret's name isn't a plain one.".into());
    }
    let alias = format!("plenty_secret_{name}");
    let ok = phone.with("the secret couldn't be kept", |env, c| {
        let cls = class(env, c, CLASS)?;
        let (f, a, p) = (env.new_string(SECRETS_FILE)?, env.new_string(&alias)?, env.new_string(name)?);
        let v = match secret {
            Some(s) => JObject::from(env.new_string(s)?),
            None => JObject::null(),
        };
        env.call_static_method(
            &cls,
            "set",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
            &[JValue::Object(c), JValue::Object(&f), JValue::Object(&a), JValue::Object(&p), JValue::Object(&v)],
        )?
        .z()
    })?;
    if ok {
        Ok(())
    } else {
        Err("That couldn't be kept safely on this phone.".into())
    }
}

/// An app's own secret by name, if one is kept and the Keystore opens it.
pub fn get(phone: &Phone, name: &str) -> Option<String> {
    if !plain_name(name) {
        return None;
    }
    let alias = format!("plenty_secret_{name}");
    phone
        .with("the secret couldn't be read", |env, c| {
            let cls = class(env, c, CLASS)?;
            let (f, a, p) = (env.new_string(SECRETS_FILE)?, env.new_string(&alias)?, env.new_string(name)?);
            let got = env
                .call_static_method(
                    &cls,
                    "get",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(c), JValue::Object(&f), JValue::Object(&a), JValue::Object(&p)],
                )?
                .l()?;
            if got.is_null() {
                return Ok(None);
            }
            let s: String = env.get_string(&JString::from(got))?.into();
            Ok(Some(s))
        })
        .ok()
        .flatten()
}

/// Any other secret an app keeps sealed by its own Keystore key, in the same format (a Kotlin app's sealed secret
/// keeps opening after a rewrite): its preferences file, Keystore alias and entry. Clock's Home Assistant token is
/// `Sealed { file: "plenty_clock_ha", alias: "plenty_clock_ha", pref: "sealed" }`, as 0.20.4 kept it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sealed<'a> {
    /// The preferences file it's kept in.
    pub file: &'a str,
    /// The Keystore alias of the key that seals it.
    pub alias: &'a str,
    /// Its entry in the file.
    pub pref: &'a str,
}

impl Sealed<'_> {
    /// Whether one is kept.
    pub fn has(&self, phone: &Phone) -> bool {
        phone
            .with("a secret couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                let (f, p) = (env.new_string(self.file)?, env.new_string(self.pref)?);
                env.call_static_method(
                    &cls,
                    "has",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Z",
                    &[JValue::Object(c), JValue::Object(&f), JValue::Object(&p)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Seals and keeps it, or forgets it with None.
    pub fn set(&self, phone: &Phone, value: Option<&str>) -> Result<(), String> {
        let ok = phone.with("a secret couldn't be kept", |env, c| {
            let cls = class(env, c, CLASS)?;
            let (f, a, p) = (
                env.new_string(self.file)?,
                env.new_string(self.alias)?,
                env.new_string(self.pref)?,
            );
            let v = match value {
                Some(s) => JObject::from(env.new_string(s)?),
                None => JObject::null(),
            };
            env.call_static_method(
                &cls,
                "set",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
                &[JValue::Object(c), JValue::Object(&f), JValue::Object(&a), JValue::Object(&p), JValue::Object(&v)],
            )?
            .z()
        })?;
        if ok {
            Ok(())
        } else {
            Err("That couldn't be kept safely on this phone.".into())
        }
    }

    /// The secret, if one is kept and the Keystore opens it.
    pub fn get(&self, phone: &Phone) -> Option<String> {
        phone
            .with("a secret couldn't be read", |env, c| {
                let cls = class(env, c, CLASS)?;
                let (f, a, p) = (
                    env.new_string(self.file)?,
                    env.new_string(self.alias)?,
                    env.new_string(self.pref)?,
                );
                let got = env
                    .call_static_method(
                        &cls,
                        "get",
                        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(c), JValue::Object(&f), JValue::Object(&a), JValue::Object(&p)],
                    )?
                    .l()?;
                if got.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&JString::from(got))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
    }
}

/// The Keystore key Other ways to sync seals its pairs and folder password with (the Kotlin `SyncStore`'s
/// `plenty_sync_keys`), as `plenty_sync::phone::keep`'s [`Sealer`](plenty_sync::phone::keep::Sealer).
pub struct KeystoreSealer {
    phone: Phone,
    alias: String,
}

impl KeystoreSealer {
    /// Other ways to sync's key (`plenty_sync_keys`).
    pub fn sync(phone: &Phone) -> Result<KeystoreSealer, String> {
        Ok(KeystoreSealer {
            phone: phone.without_screen()?,
            alias: "plenty_sync_keys".into(),
        })
    }

    /// Another Keystore key in the same format (12-byte IV then AES-GCM): a Kotlin app's own sealed values, such as
    /// Plenty Music 0.20.4's sign-ins (`plenty_music_secrets`, values `ks1:` + base64), so they open after the rewrite
    /// without being typed again (Plenty Core branch `music-core`).
    pub fn named(phone: &Phone, alias: &str) -> Result<KeystoreSealer, String> {
        Ok(KeystoreSealer {
            phone: phone.without_screen()?,
            alias: alias.into(),
        })
    }

    fn call(&self, method: &str, bytes: &[u8]) -> Option<Vec<u8>> {
        self.phone
            .with("a secret couldn't be sealed or opened", |env, c| {
                let cls = class(env, c, CLASS)?;
                let a = env.new_string(&self.alias)?;
                let b = env.byte_array_from_slice(bytes)?;
                let got = env
                    .call_static_method(
                        &cls,
                        method,
                        "(Ljava/lang/String;[B)[B",
                        &[JValue::Object(&a), JValue::Object(&b)],
                    )?
                    .l()?;
                if got.is_null() {
                    return Ok(None);
                }
                let arr = jni::objects::JByteArray::from(got);
                Ok(Some(env.convert_byte_array(&arr)?))
            })
            .ok()
            .flatten()
    }
}

impl plenty_sync::phone::keep::Sealer for KeystoreSealer {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.call("sealBytes", plain)
            .ok_or_else(|| "That couldn't be kept safely on this phone.".to_string())
    }
    fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        self.call("openBytes", sealed)
    }
}
