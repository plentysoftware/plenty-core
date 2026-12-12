//! Phone-to-phone sync's cryptography (the Kotlin `SyncCrypto`; sync-engine.md): pairing two phones with a QR code,
//! the six-digit code both screens show, each app's key for the pair, and each sync round's keys and frames.
//!
//! `sha256(…)` and `hmac(key, …)` here take each part as its length (4 bytes, big-endian) then the part, so parts
//! can't run into each other. HKDF-SHA256 for 32 bytes; an empty salt means 32 zero bytes.
//!
//! ```
//! use plenty_crypto::pairing::short_code;
//! assert_eq!(short_code(&[1; 32], &[2; 32]).len(), 6);
//! ```

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::encoding::b64u;
use crate::keys::{gcm_open, gcm_seal, hkdf32, Key};
use crate::CryptoError;

const PAIR_INFO: &str = "plenty-pair-v1";
const SESSION_INFO: &str = "plenty-sync-v1";

fn len(part: &[u8]) -> [u8; 4] {
    u32::try_from(part.len()).unwrap_or(u32::MAX).to_be_bytes()
}

/// SHA-256 over parts, each with its length first.
///
/// ```
/// assert_ne!(plenty_crypto::pairing::sha256_parts(&[b"ab", b"c"]), plenty_crypto::pairing::sha256_parts(&[b"a", b"bc"]));
/// ```
pub fn sha256_parts(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(len(p));
        h.update(p);
    }
    h.finalize().into()
}

/// HMAC-SHA256 over parts, each with its length first.
///
/// ```
/// assert_eq!(plenty_crypto::pairing::hmac_parts(b"k", &[b"x"]).len(), 32);
/// ```
pub fn hmac_parts(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let Ok(mut m) = <Hmac<Sha256> as Mac>::new_from_slice(key) else {
        return [0; 32];
    };
    for p in parts {
        m.update(&len(p));
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

/// What both phones agree on while pairing: the app, both keys (SPKI) and the one-time secret from the QR code.
///
/// ```
/// assert_eq!(plenty_crypto::pairing::transcript(b"s", "notes", b"a", b"b").len(), 32);
/// ```
pub fn transcript(secret: &[u8], app: &str, shower_spki: &[u8], scanner_spki: &[u8]) -> [u8; 32] {
    sha256_parts(&[
        PAIR_INFO.as_bytes(),
        app.as_bytes(),
        shower_spki,
        scanner_spki,
        secret,
    ])
}

/// The scanning phone's proof that it saw the QR code.
///
/// ```
/// assert_eq!(plenty_crypto::pairing::proof(b"s", "notes", b"a", b"b", "id", "name").len(), 32);
/// ```
pub fn proof(
    secret: &[u8],
    app: &str,
    shower_spki: &[u8],
    scanner_spki: &[u8],
    scanner_id: &str,
    scanner_name: &str,
) -> [u8; 32] {
    hmac_parts(
        secret,
        &[
            PAIR_INFO.as_bytes(),
            app.as_bytes(),
            shower_spki,
            scanner_spki,
            scanner_id.as_bytes(),
            scanner_name.as_bytes(),
        ],
    )
}

/// The pair's root key: what both phones keep.
///
/// ```
/// assert_eq!(plenty_crypto::pairing::root(&[1; 32], &[2; 32]).bytes().len(), 32);
/// ```
pub fn root(shared_secret: &[u8], transcript: &[u8]) -> Key {
    hkdf32(
        shared_secret,
        transcript,
        format!("{PAIR_INFO} root").as_bytes(),
    )
}

/// The six-digit code both screens show while pairing.
///
/// ```
/// assert!(plenty_crypto::pairing::short_code(&[1; 32], &[2; 32]).chars().all(|c| c.is_ascii_digit()));
/// ```
pub fn short_code(root: &[u8], transcript: &[u8]) -> String {
    let b = hkdf32(root, transcript, format!("{PAIR_INFO} code").as_bytes());
    let n = u32::from_be_bytes([b.bytes()[0], b.bytes()[1], b.bytes()[2], b.bytes()[3]]);
    format!("{:06}", n % 1_000_000)
}

/// The key the pairing's last messages are sealed with (one each way).
///
/// ```
/// let (a, b) = (plenty_crypto::pairing::pair_message_key(&[1; 32], &[2; 32], true), plenty_crypto::pairing::pair_message_key(&[1; 32], &[2; 32], false));
/// assert_ne!(a.bytes(), b.bytes());
/// ```
pub fn pair_message_key(root: &[u8], transcript: &[u8], from_shower: bool) -> Key {
    hkdf32(
        root,
        transcript,
        format!(
            "{PAIR_INFO} {}",
            if from_shower { "shower" } else { "scanner" }
        )
        .as_bytes(),
    )
}

/// An app's own key for a pair: a pair made in Notes is no use to Wallet unless offered there on purpose.
///
/// ```
/// assert_ne!(plenty_crypto::pairing::app_key(&[1; 32], "notes").bytes(), plenty_crypto::pairing::app_key(&[1; 32], "wallet").bytes());
/// ```
pub fn app_key(root: &[u8], app: &str) -> Key {
    hkdf32(root, b"", format!("{SESSION_INFO} app:{app}").as_bytes())
}

/// The pair's id: the same on both phones, never sent anywhere.
///
/// ```
/// assert_eq!(plenty_crypto::pairing::pair_id(&[1; 32]).len(), 16);
/// ```
pub fn pair_id(root: &[u8]) -> String {
    b64u(hkdf32(root, b"", format!("{PAIR_INFO} id").as_bytes()).bytes())
        .chars()
        .take(16)
        .collect()
}

/// The name a phone gives itself on the Wi-Fi for one pair on one day (it changes daily).
///
/// ```
/// assert!(plenty_crypto::pairing::discovery_name(&[1; 32], 20434, "TestPhone001").starts_with('p'));
/// ```
pub fn discovery_name(app_key: &[u8], day: i64, phone: &str) -> String {
    let h = hmac_parts(
        app_key,
        &[b"nsd", day.to_string().as_bytes(), phone.as_bytes()],
    );
    let hex: String = h.iter().take(6).map(|b| format!("{b:02x}")).collect();
    format!("p{hex}")
}

/// Which pair a round is for, without saying so to anyone else.
///
/// ```
/// assert_eq!(plenty_crypto::pairing::hint(&[1; 32], &[2; 32]).len(), 16);
/// ```
pub fn hint(app_key: &[u8], nonce: &[u8]) -> [u8; 16] {
    let h = hmac_parts(app_key, &[b"hint", nonce]);
    let mut out = [0u8; 16];
    out.copy_from_slice(h.get(..16).unwrap_or(&[0; 16]));
    out
}

/// One sync round's keys.
pub struct SessionKeys {
    /// Seals what the phone that started sends.
    pub i2r: Key,
    /// Seals what the other phone sends back.
    pub r2i: Key,
    /// The starting phone's MAC key.
    pub mac_i: Key,
    /// The other phone's MAC key.
    pub mac_r: Key,
    /// What both phones agreed on for the round.
    pub transcript: [u8; 32],
}

/// The keys for one round, from the app key, a fresh ECDH secret and the round's opening messages.
///
/// ```
/// let s = plenty_crypto::pairing::session(&[1; 32], &[2; 32], b"hello", &[3; 32], b"eph");
/// assert_ne!(s.i2r.bytes(), s.r2i.bytes());
/// ```
pub fn session(
    app_key: &[u8],
    dh: &[u8],
    hello1: &[u8],
    nonce_r: &[u8],
    eph_r: &[u8],
) -> SessionKeys {
    let th = sha256_parts(&[SESSION_INFO.as_bytes(), hello1, nonce_r, eph_r]);
    let ikm = [app_key, dh].concat();
    let k = |what: &str| hkdf32(&ikm, &th, format!("{SESSION_INFO} {what}").as_bytes());
    SessionKeys {
        i2r: k("i2r"),
        r2i: k("r2i"),
        mac_i: k("mac i"),
        mac_r: k("mac r"),
        transcript: th,
    }
}

/// One direction of a conversation: AES-256-GCM with the frame number in the nonce (4 zero bytes, then the number,
/// 8 bytes, big-endian) and `label|number` as associated data. Frames open only in the order they were sealed.
pub struct Channel {
    key: Key,
    label: String,
    counter: u64,
}

impl Channel {
    /// A channel with this key and label (`i2r`, `r2i`, `pair-s` or `pair-c`).
    ///
    /// ```
    /// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
    /// let (mut a, mut b) = (plenty_crypto::pairing::Channel::new(k.clone(), "i2r"), plenty_crypto::pairing::Channel::new(k, "i2r"));
    /// let f = a.seal(b"hi").unwrap();
    /// assert_eq!(b.open(&f).unwrap(), b"hi");
    /// assert!(b.open(&f).is_err(), "a replayed frame doesn't open");
    /// ```
    pub fn new(key: Key, label: &str) -> Channel {
        Channel {
            key,
            label: label.to_string(),
            counter: 0,
        }
    }

    fn iv(n: u64) -> Vec<u8> {
        [&[0u8; 4][..], &n.to_be_bytes()[..]].concat()
    }

    /// Seals the next frame.
    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let n = self.counter;
        self.counter = n.checked_add(1).ok_or(CryptoError::TooBig)?;
        gcm_seal(
            &self.key,
            &Channel::iv(n),
            plain,
            format!("{}|{n}", self.label).as_bytes(),
        )
    }

    /// Opens the next frame; one that was changed, replayed, dropped or reordered doesn't open.
    pub fn open(&mut self, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let n = self.counter;
        let plain = gcm_open(
            &self.key,
            &Channel::iv(n),
            sealed,
            format!("{}|{n}", self.label).as_bytes(),
        )?;
        self.counter = n.checked_add(1).ok_or(CryptoError::TooBig)?;
        Ok(plain)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::encoding::unb64u;
    use crate::keys::{ecdh, public_from_spki, secret_from_pkcs8};
    use plenty_testkit::{load, Writer};

    fn b(v: &serde_json::Value) -> Vec<u8> {
        unb64u(v.as_str().unwrap()).unwrap()
    }

    #[test]
    fn the_kotlin_phone_sync_vectors() {
        let v = load("phone-sync", Writer::Kotlin).unwrap().json;
        let app = v["app"].as_str().unwrap();
        let scanner = secret_from_pkcs8(&b(&v["scanner_pkcs8"])).unwrap();
        let shower_spki = b(&v["shower_spki"]);
        let shared = ecdh(&scanner, &public_from_spki(&shower_spki).unwrap());
        assert_eq!(&shared[..], &b(&v["ecdh_secret"])[..]);
        let secret = b(&v["pairing_secret"]);
        let th = transcript(&secret, app, &shower_spki, &b(&v["scanner_spki"]));
        assert_eq!(&th[..], &b(&v["transcript"])[..]);
        assert_eq!(
            &proof(
                &secret,
                app,
                &shower_spki,
                &b(&v["scanner_spki"]),
                v["proof_scanner_id"].as_str().unwrap(),
                v["proof_scanner_name"].as_str().unwrap()
            )[..],
            &b(&v["proof"])[..]
        );
        let r = root(&shared[..], &th);
        assert_eq!(&r.bytes()[..], &b(&v["root"])[..]);
        assert_eq!(
            short_code(r.bytes(), &th),
            v["short_code"].as_str().unwrap()
        );
        assert_eq!(
            &pair_message_key(r.bytes(), &th, true).bytes()[..],
            &b(&v["pair_key_shower"])[..]
        );
        assert_eq!(
            &pair_message_key(r.bytes(), &th, false).bytes()[..],
            &b(&v["pair_key_scanner"])[..]
        );
        let ak = app_key(r.bytes(), app);
        assert_eq!(&ak.bytes()[..], &b(&v["app_key"])[..]);
        assert_eq!(pair_id(r.bytes()), v["pair_id"].as_str().unwrap());
        assert_eq!(
            discovery_name(
                ak.bytes(),
                v["discovery_day"].as_i64().unwrap(),
                v["discovery_phone"].as_str().unwrap()
            ),
            v["discovery_name"].as_str().unwrap()
        );
        assert_eq!(
            &hint(ak.bytes(), &b(&v["hint_nonce"]))[..],
            &b(&v["hint"])[..]
        );
        let s = &v["session"];
        let dh = ecdh(
            &secret_from_pkcs8(&b(&s["dh_device_pkcs8"])).unwrap(),
            &public_from_spki(&b(&s["dh_other_spki"])).unwrap(),
        );
        assert_eq!(&dh[..], &b(&s["dh"])[..]);
        let keys = session(
            ak.bytes(),
            &dh[..],
            &b(&s["hello1"]),
            &b(&s["nonce_r"]),
            &b(&s["eph_r"]),
        );
        assert_eq!(&keys.transcript[..], &b(&s["transcript"])[..]);
        for (name, k) in [
            ("i2r", &keys.i2r),
            ("r2i", &keys.r2i),
            ("mac_i", &keys.mac_i),
            ("mac_r", &keys.mac_r),
        ] {
            assert_eq!(&k.bytes()[..], &b(&s[name])[..], "{name}");
        }
        let frame_key = |label: &str| match label {
            "i2r" => keys.i2r.clone(),
            "r2i" => keys.r2i.clone(),
            "pair-s" => pair_message_key(r.bytes(), &th, true),
            _ => pair_message_key(r.bytes(), &th, false),
        };
        for (label, frames) in v["frames"].as_object().unwrap() {
            let mut opener = Channel::new(frame_key(label), label);
            let mut sealer = Channel::new(frame_key(label), label);
            for f in frames.as_array().unwrap() {
                let sealed = b(&f["sealed"]);
                assert_eq!(
                    opener.open(&sealed).unwrap(),
                    f["plain"].as_str().unwrap().as_bytes(),
                    "{label}"
                );
                assert_eq!(
                    sealer
                        .seal(f["plain"].as_str().unwrap().as_bytes())
                        .unwrap(),
                    sealed,
                    "{label} rebuilds exactly"
                );
            }
        }
    }
}
