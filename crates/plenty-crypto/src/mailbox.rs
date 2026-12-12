//! Plenty Mail's settings backup, the `mailsettings` record (Plenty Mail's `MailBackupFormat`). A record is
//! `{v, at, device, accounts, salt, iter, iv, box}`: key = PBKDF2-HMAC-SHA256(passphrase, salt, iter);
//! box = AES-256-GCM(gzip(payload)) with the tag at the end, and the header fields as associated data so they
//! can't be swapped between backups. Passwords and sign-in tokens are never in it.
//!
//! ```
//! use plenty_crypto::mailbox::{seal, open, derive};
//! let key = derive("bin night kettle reef", &[1; 16], 100_000);
//! let rec = seal(&key, &[1; 16], 100_000, b"{}", "Alice's phone", 1, 1797052555000).unwrap();
//! assert_eq!(open(&rec, "bin night kettle reef").unwrap(), b"{}");
//! assert!(open(&rec, "not it").is_none());
//! ```

use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;
use serde_json::{json, Value};

use crate::encoding::{b64u, unb64u};
use crate::folder::gunzip;
use crate::keys::{gcm_open, gcm_seal, random_bytes, Key};
use crate::locked::password_key;
use crate::CryptoError;

/// The record's version.
pub const VERSION: i64 = 1;
/// New backups are locked with this many rounds.
pub const ITERATIONS: u32 = 600_000;
const MIN_ITERATIONS: u32 = 100_000;
const MAX_ITERATIONS: u32 = 5_000_000;
const MAX_PLAIN: u64 = 8 * 1024 * 1024;

/// The key from the passphrase.
pub fn derive(passphrase: &str, salt: &[u8], iterations: u32) -> Key {
    password_key(passphrase, salt, iterations)
}

fn header(at: i64, device: &str, accounts: i64, salt: &str, iterations: i64) -> Vec<u8> {
    format!("plenty-mail-backup\n{VERSION}\n{at}\n{device}\n{accounts}\n{salt}\n{iterations}")
        .into_bytes()
}

/// Seals a backup record around `payload` (Thunderbird's settings file and Make it yours, as JSON).
pub fn seal(
    key: &Key,
    salt: &[u8],
    iterations: u32,
    payload: &[u8],
    device: &str,
    accounts: i64,
    at: i64,
) -> Result<Value, CryptoError> {
    let salt_text = b64u(salt);
    let iv = random_bytes(12);
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(payload).map_err(|_| CryptoError::TooBig)?;
    let packed = gz.finish().map_err(|_| CryptoError::TooBig)?;
    let boxed = gcm_seal(
        key,
        &iv,
        &packed,
        &header(at, device, accounts, &salt_text, i64::from(iterations)),
    )?;
    Ok(
        json!({ "v": VERSION, "at": at, "device": device, "accounts": accounts, "salt": salt_text, "iter": iterations, "iv": b64u(&iv), "box": b64u(&boxed) }),
    )
}

/// The payload, or `None` if this passphrase doesn't open it, or it was changed, or it isn't a backup record.
pub fn open(record: &Value, passphrase: &str) -> Option<Vec<u8>> {
    if record.get("v")?.as_i64()? != VERSION {
        return None;
    }
    let salt = record.get("salt")?.as_str()?;
    let iterations = u32::try_from(record.get("iter")?.as_i64()?).ok()?;
    if !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&iterations) {
        return None;
    }
    let at = record.get("at")?.as_i64()?;
    let device = record.get("device").and_then(Value::as_str).unwrap_or("");
    let accounts = record.get("accounts").and_then(Value::as_i64).unwrap_or(0);
    let key = derive(passphrase, &unb64u(salt).ok()?, iterations);
    let iv = unb64u(record.get("iv")?.as_str()?).ok()?;
    let boxed = unb64u(record.get("box")?.as_str()?).ok()?;
    let packed = gcm_open(
        &key,
        &iv,
        &boxed,
        &header(at, device, accounts, salt, i64::from(iterations)),
    )
    .ok()?;
    gunzip(&packed, MAX_PLAIN).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn plenty_mails_settings_backup() {
        let v = load("mail-settings", Writer::Kotlin).unwrap().json;
        let pw = v["passphrase"].as_str().unwrap();
        let rec = &v["record"];
        let key = derive(
            pw,
            &unb64u(rec["salt"].as_str().unwrap()).unwrap(),
            rec["iter"].as_u64().unwrap() as u32,
        );
        assert_eq!(b64u(key.bytes()), v["key"].as_str().unwrap());
        assert_eq!(
            open(rec, pw).unwrap(),
            v["payload"].as_str().unwrap().as_bytes()
        );
        assert!(open(rec, "not the passphrase").is_none());
        assert!(
            open(&v["swapped_device_record"], pw).is_none(),
            "a changed header field doesn't open"
        );
        // what Rust seals, Rust (and the same rules) open
        let mine = seal(
            &key,
            &unb64u(rec["salt"].as_str().unwrap()).unwrap(),
            rec["iter"].as_u64().unwrap() as u32,
            b"{\"app\":\"mail\"}",
            "Alice's phone",
            1,
            1,
        )
        .unwrap();
        assert_eq!(open(&mine, pw).unwrap(), b"{\"app\":\"mail\"}");
    }
}
