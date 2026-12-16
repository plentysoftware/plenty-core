//! Locked containers sealed end to end (Plenty Bookmarks' locked folders, handover §9.2 and §15 item 2; Wallet's ID
//! cards and Gallery's locked album may share it). A container's records keep their `kind` and the field naming
//! their container in the open (so the server's sharing and the bin still work) and everything else sealed: the
//! server stores them but can't read them, and nor can anyone with a download of the server's data.
//!
//! - **The key** comes from a password the person sets once (PBKDF2-HMAC-SHA256, 600,000 rounds, a salt of its
//!   own), typed once on each of their phones; the phone then keeps the key under its Keystore, so the fingerprint,
//!   face or PIN opens it after that. [`Lock`] is what's kept beside the records (salt, rounds and a check), never
//!   the key or the password.
//! - **A sealed value** is `pcl1:` then base64url of iv (12) | ciphertext | tag (16), AES-256-GCM, with the record's
//!   id as associated data (so sealed data can't be moved onto another record).
//!
//! ```
//! use plenty_crypto::container::{Lock, seal, open};
//! let (lock, key) = Lock::new("kettle reef", 10_000).unwrap();
//! let s = seal(&key, "rec1", b"{\"url\":\"https://bank.example/\"}").unwrap();
//! assert!(!s.contains("bank"));
//! let again = lock.key("kettle reef").unwrap();
//! assert_eq!(open(&again, "rec1", &s).unwrap(), b"{\"url\":\"https://bank.example/\"}");
//! assert!(lock.key("wrong").is_err());
//! assert!(open(&again, "rec2", &s).is_err());
//! ```

use serde_json::{json, Value};

use crate::encoding::{b64u, unb64u};
use crate::keys::{gcm_open, gcm_seal, random_bytes, Key};
use crate::locked::password_key;
use crate::CryptoError;

/// Rounds new locks take.
pub const ROUNDS: u32 = 600_000;
/// Fewest rounds a lock may say it has.
pub const MIN_ROUNDS: u32 = 10_000;
/// Most rounds a lock may say it has (so a lock from elsewhere can't tie the phone up).
pub const MAX_ROUNDS: u32 = 5_000_000;
/// What every sealed value starts with.
pub const PREFIX: &str = "pcl1:";
const CHECK: &[u8] = b"plenty-container-check-v1";

/// What's kept beside a person's containers: enough to check a password and remake the key, never the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lock {
    /// The salt, base64url.
    pub salt: String,
    /// The rounds.
    pub rounds: u32,
    /// A known text sealed with the key: a password that opens it is the right one.
    pub check: String,
}

impl Lock {
    /// A new lock for a password: the lock to keep, and the key.
    pub fn new(password: &str, rounds: u32) -> Result<(Lock, Key), CryptoError> {
        if password.is_empty() {
            return Err(CryptoError::DoesNotOpen);
        }
        let rounds = rounds.clamp(MIN_ROUNDS, MAX_ROUNDS);
        let salt = random_bytes(16);
        let key = password_key(password, &salt, rounds);
        let check = seal(&key, "check", CHECK)?;
        Ok((
            Lock {
                salt: b64u(&salt),
                rounds,
                check,
            },
            key,
        ))
    }

    /// The key, if the password is the right one.
    pub fn key(&self, password: &str) -> Result<Key, CryptoError> {
        if !(MIN_ROUNDS..=MAX_ROUNDS).contains(&self.rounds) {
            return Err(CryptoError::NotThisFormat);
        }
        let salt = unb64u(&self.salt)?;
        let key = password_key(password, &salt, self.rounds);
        if open(&key, "check", &self.check)? == CHECK {
            Ok(key)
        } else {
            Err(CryptoError::DoesNotOpen)
        }
    }

    /// Whether a key is this lock's (one kept under the Keystore, after the password changed on another phone).
    pub fn fits(&self, key: &Key) -> bool {
        open(key, "check", &self.check).is_ok_and(|c| c == CHECK)
    }

    /// As JSON, to keep in a record.
    pub fn to_value(&self) -> Value {
        json!({ "salt": self.salt, "rounds": self.rounds, "check": self.check })
    }

    /// From JSON.
    pub fn from_value(v: &Value) -> Option<Lock> {
        Some(Lock {
            salt: v.get("salt")?.as_str()?.to_string(),
            rounds: u32::try_from(v.get("rounds")?.as_u64()?).ok()?,
            check: v.get("check")?.as_str()?.to_string(),
        })
    }
}

/// Seals bytes for one record.
pub fn seal(key: &Key, record_id: &str, plain: &[u8]) -> Result<String, CryptoError> {
    let iv = random_bytes(12);
    let sealed = gcm_seal(key, &iv, plain, record_id.as_bytes())?;
    Ok(format!("{PREFIX}{}", b64u(&[iv, sealed].concat())))
}

/// Opens a sealed value for one record.
pub fn open(key: &Key, record_id: &str, sealed: &str) -> Result<Vec<u8>, CryptoError> {
    let body = sealed
        .strip_prefix(PREFIX)
        .ok_or(CryptoError::NotThisFormat)?;
    let bytes = unb64u(body)?;
    if bytes.len() < 12 + 16 {
        return Err(CryptoError::DoesNotOpen);
    }
    let (iv, rest) = bytes.split_at(12);
    gcm_open(key, iv, rest, record_id.as_bytes())
}

/// Whether a value is sealed.
pub fn is_sealed(v: &str) -> bool {
    v.starts_with(PREFIX)
}

/// Seals a record's data, keeping `open_fields` (its `kind`, the field naming its container) in the open: the
/// rest goes into one sealed `sealed` field.
///
/// ```
/// use plenty_crypto::container::{Lock, seal_record, open_record};
/// let (_, key) = Lock::new("p", 10_000).unwrap();
/// let data = serde_json::json!({"kind":"link","folder":"f1","url":"https://bank.example/","title":"Bank"});
/// let sealed = seal_record(&key, "l1", &data, &["kind", "folder"]).unwrap();
/// assert_eq!(sealed["folder"], "f1");
/// assert!(sealed.get("url").is_none());
/// assert_eq!(open_record(&key, "l1", &sealed).unwrap(), data);
/// ```
pub fn seal_record(
    key: &Key,
    record_id: &str,
    data: &Value,
    open_fields: &[&str],
) -> Result<Value, CryptoError> {
    let Value::Object(m) = data else {
        return Err(CryptoError::NotThisFormat);
    };
    let mut open_part = serde_json::Map::new();
    let mut hidden = serde_json::Map::new();
    for (k, v) in m {
        if open_fields.contains(&k.as_str()) {
            open_part.insert(k.clone(), v.clone());
        } else {
            hidden.insert(k.clone(), v.clone());
        }
    }
    let plain = Value::Object(hidden).to_string();
    open_part.insert(
        "sealed".into(),
        Value::String(seal(key, record_id, plain.as_bytes())?),
    );
    Ok(Value::Object(open_part))
}

/// Opens a record sealed by [`seal_record`] (a record that isn't sealed comes back as it is).
pub fn open_record(key: &Key, record_id: &str, data: &Value) -> Result<Value, CryptoError> {
    let Some(sealed) = data.get("sealed").and_then(Value::as_str) else {
        return Ok(data.clone());
    };
    let plain = open(key, record_id, sealed)?;
    let hidden: Value = serde_json::from_slice(&plain).map_err(|_| CryptoError::DoesNotOpen)?;
    let mut out = serde_json::Map::new();
    if let Value::Object(m) = data {
        for (k, v) in m {
            if k != "sealed" {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    if let Value::Object(h) = hidden {
        for (k, v) in h {
            out.entry(k).or_insert(v);
        }
    }
    Ok(Value::Object(out))
}

/// Whether a record's data is sealed.
pub fn is_sealed_record(data: &Value) -> bool {
    data.get("sealed")
        .and_then(Value::as_str)
        .is_some_and(is_sealed)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_and_its_key() {
        let (lock, key) = Lock::new("bin night kettle reef", 10_000).unwrap();
        assert!(lock.fits(&key));
        let back = Lock::from_value(&lock.to_value()).unwrap();
        assert_eq!(back, lock);
        assert_eq!(
            back.key("bin night kettle reef").unwrap().bytes(),
            key.bytes()
        );
        assert!(back.key("bin night kettle").is_err());
        let (other, other_key) = Lock::new("x", 10_000).unwrap();
        assert!(!lock.fits(&other_key));
        assert!(other.fits(&other_key));
        assert!(Lock::new("", 10_000).is_err());
        let silly = Lock {
            rounds: 10,
            ..lock.clone()
        };
        assert!(silly.key("bin night kettle reef").is_err());
    }

    #[test]
    fn sealed_values_hide_and_belong_to_one_record() {
        let (_, key) = Lock::new("p", 10_000).unwrap();
        let s = seal(&key, "a", b"secret words").unwrap();
        assert!(is_sealed(&s));
        assert!(!s.contains("secret"));
        assert_eq!(open(&key, "a", &s).unwrap(), b"secret words");
        assert!(open(&key, "b", &s).is_err());
        let mut changed = s.clone();
        changed.push('A');
        assert!(open(&key, "a", &changed).is_err());
        assert!(open(&key, "a", "pcl1:").is_err());
        assert!(open(&key, "a", "nonsense").is_err());
        assert_ne!(
            seal(&key, "a", b"x").unwrap(),
            seal(&key, "a", b"x").unwrap(),
            "a new iv each time"
        );
    }

    #[test]
    fn records() {
        let (_, key) = Lock::new("p", 10_000).unwrap();
        let data = json!({"kind":"link","folder":"f","url":"https://bank.example/","tags":["money"],"note":"PIN hint"});
        let s = seal_record(&key, "l", &data, &["kind", "folder"]).unwrap();
        assert!(is_sealed_record(&s));
        assert!(!s.to_string().contains("bank"));
        assert!(!s.to_string().contains("PIN"));
        assert_eq!(open_record(&key, "l", &s).unwrap(), data);
        assert_eq!(
            open_record(&key, "l", &data).unwrap(),
            data,
            "not sealed: as it is"
        );
        assert!(open_record(&key, "other", &s).is_err());
    }
}
