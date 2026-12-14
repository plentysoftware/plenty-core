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
