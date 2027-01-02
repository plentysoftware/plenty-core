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

/// Lock the data on this phone (Plenty Core 0.35.0, C4): the app's own data key, made once on this phone and kept
/// wrapped by a Keystore key that never leaves the Keystore (`PlentySecret.dataKey`), so a copy of the phone's
/// storage can't open what's sealed with it. It never leaves the phone, never goes in a backup, an export or Send my
/// settings; a new phone gets everything back from Plenty Connect or a backup instead.
pub fn data_key(phone: &Phone) -> Result<plenty_crypto::keys::Key, String> {
    let bytes = phone.with("the data key couldn't be opened", |env, c| {
        let cls = class(env, c, CLASS)?;
        let got = env
            .call_static_method(
                &cls,
                "dataKey",
                "(Landroid/content/Context;)[B",
                &[JValue::Object(c)],
            )?
            .l()?;
        if got.is_null() {
            return Ok(None);
        }
        let arr = jni::objects::JByteArray::from(got);
        Ok(Some(env.convert_byte_array(&arr)?))
    })?;
    let bytes =
        bytes.ok_or_else(|| "This phone's key store didn't open the data key.".to_string())?;
    plenty_crypto::keys::Key::from_slice(&bytes)
        .map_err(|_| "The data key isn't whole.".to_string())
}

/// What the Keystore says of the kept data key, without making anything (Plenty Core 0.35.5): see
/// [`plenty_store::datakey::KeyState`]. A failure to ask at all is taken as failing, which changes nothing.
pub fn data_key_state(phone: &Phone) -> plenty_store::datakey::KeyState {
    let code = phone.with("the data key's state couldn't be read", |env, c| {
        let cls = class(env, c, CLASS)?;
        env.call_static_method(
            &cls,
            "dataKeyState",
            "(Landroid/content/Context;)I",
            &[JValue::Object(c)],
        )?
        .i()
    });
    plenty_store::datakey::KeyState::from_code(code.unwrap_or(-1))
}

/// What [`apply_data_lock_checked`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// Locked or opened as asked: how many records changed.
    Done(usize),
    /// The data key was gone for good (a new phone, a restore, a factory reset) and the store held what it sealed:
    /// the old copy is kept whole in `kept` (never deleted; Settings › Your data removes it when the person asks),
    /// the store started again empty under a new key, and everything comes back from Plenty Connect or a backup.
    /// Show `plenty_ui::data_lock::started_again`.
    StartedAgain {
        /// The folder the old copy is kept in.
        kept: std::path::PathBuf,
    },
}

/// Lock the data on this phone, on or off, for an app's store, saying what it did (Plenty Core 0.35.5; see
/// [`apply_data_lock`]). Before anything, the Keystore is asked whether the kept key still opens
/// ([`data_key_state`]): failing just now, nothing changes and it says to try again later; gone for good with
/// nothing sealed, a new key is made; gone with the store holding what it sealed, the store starts again
/// ([`plenty_store::Store::start_again`]: the old copy kept whole beside it) under a new key.
pub fn apply_data_lock_checked(
    phone: &Phone,
    store: &plenty_store::Store,
    on: bool,
) -> Result<Applied, String> {
    use plenty_store::datakey::{step, Step};
    if !on && !store.holds_sealed() {
        // off, with nothing sealed: plain as it is, no key asked for
        return store
            .set_data_key(None)
            .map(|()| Applied::Done(0))
            .map_err(|e| e.to_string());
    }
    let mut kept = None;
    match step(data_key_state(phone), store.holds_sealed()) {
        Step::UseKey => {}
        Step::TryLater => {
            return Err(plenty_ui::words::word("plenty_core_data_key_later").to_string())
        }
        Step::NewKey => forget_data_key(phone)?,
        Step::StartAgain => {
            let stamp = stamp_now();
            let folder = store.start_again(&stamp).map_err(|e| e.to_string())?;
            forget_data_key(phone)?;
            kept = Some(folder);
        }
    }
    let n = apply_data_lock(phone, store, on)?;
    Ok(match kept {
        Some(kept) => Applied::StartedAgain { kept },
        None => Applied::Done(n),
    })
}

/// The dead data key moved aside in the preferences (never deleted) and its Keystore key removed, so the next
/// [`data_key`] makes a new one.
fn forget_data_key(phone: &Phone) -> Result<(), String> {
    let stamp = stamp_now();
    let ok = phone.with("the old data key couldn't be set aside", |env, c| {
        let cls = class(env, c, CLASS)?;
        let st = env.new_string(&stamp)?;
        env.call_static_method(
            &cls,
            "dataKeyStartAgain",
            "(Landroid/content/Context;Ljava/lang/String;)Z",
            &[JValue::Object(c), JValue::Object(&st)],
        )?
        .z()
    })?;
    if ok {
        Ok(())
    } else {
        Err("This phone's key store didn't make a new data key.".into())
    }
}

/// Now as a folder stamp, in UTC: `20270102-101500`.
fn stamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rest = secs % 86_400;
    let (y, m, d) = civil(days);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Days since 1970-01-01 as (year, month, day) (Howard Hinnant's days-from-civil, backwards).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// Lock the data on this phone, on or off, for an app's store (Plenty Core 0.35.0, C4; the whole of it since
/// 0.35.2; on by default for everyone since 0.35.5, `plenty_ui::data_lock::is_on`): on, the data key is set,
/// everything kept plain is sealed (a step at a time, so stopping part-way loses nothing), the kept files with it,
/// and the database file is encrypted whole; the shared folder's plain copies for other apps are emptied. Off,
/// everything is opened back to plain. Call it straight after `Store::open`, before anything is read (an encrypted
/// file reads nothing until it has run), and again when the switch changes; run it off the screen's thread (sealing
/// thousands takes a moment). Gives how many records changed. [`apply_data_lock_checked`] also starts the store
/// again, keeping the old copy, when the key was lost for good: use that one at the app's start.
pub fn apply_data_lock(
    phone: &Phone,
    store: &plenty_store::Store,
    on: bool,
) -> Result<usize, String> {
    if !on && !store.database_sealed() {
        let (_, sealed) = store.data_counts().map_err(|e| e.to_string())?;
        if sealed == 0 {
            return store
                .set_data_key(None)
                .map(|()| 0)
                .map_err(|e| e.to_string());
        }
    }
    let key = data_key(phone)?;
    if on {
        crate::files::clear_shared(phone);
        store.lock_data(key).map_err(|e| e.to_string())
    } else {
        store.set_data_key(Some(key)).map_err(|e| e.to_string())?;
        store.unlock_data().map_err(|e| e.to_string())
    }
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
