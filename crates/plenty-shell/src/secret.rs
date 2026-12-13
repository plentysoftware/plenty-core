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
