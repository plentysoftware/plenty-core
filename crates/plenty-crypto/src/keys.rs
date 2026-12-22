//! P-256 keys as Plenty writes them (SPKI and PKCS#8, DER, base64url), ECDH, HKDF-SHA256 and AES-256-GCM.
//!
//! ```
//! use plenty_crypto::keys::{hkdf32, Key};
//! let k: Key = hkdf32(b"secret", b"salt", b"info");
//! assert_eq!(k.bytes().len(), 32);
//! ```

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use hkdf::Hkdf;
use p256::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePublicKey};
use p256::{PublicKey, SecretKey};
use rand_core::{OsRng, RngCore};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::CryptoError;

/// A 256-bit key that wipes itself. It never prints.
#[derive(Clone)]
pub struct Key(Zeroizing<[u8; 32]>);

impl Key {
    /// From a 32-byte array that wipes itself.
    pub(crate) fn from_array(bytes: Zeroizing<[u8; 32]>) -> Key {
        Key(bytes)
    }

    /// From 32 bytes.
    ///
    /// ```
    /// assert!(plenty_crypto::keys::Key::from_slice(&[7; 32]).is_ok());
    /// ```
    pub fn from_slice(bytes: &[u8]) -> Result<Key, CryptoError> {
        let arr: [u8; 32] = bytes.try_into().map_err(|_| CryptoError::BadEncoding)?;
        Ok(Key(Zeroizing::new(arr)))
    }

    /// The bytes (for a test, or to hand to another format).
    ///
    /// ```
    /// assert_eq!(plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap().bytes(), &[1; 32]);
    /// ```
    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// A P-256 public key from SPKI DER.
///
/// ```
/// assert!(plenty_crypto::keys::public_from_spki(&[1, 2, 3]).is_err());
/// ```
pub fn public_from_spki(spki: &[u8]) -> Result<PublicKey, CryptoError> {
    PublicKey::from_public_key_der(spki).map_err(|_| CryptoError::BadKey)
}

/// A P-256 key's SPKI DER.
///
/// ```
/// let k = plenty_crypto::keys::new_secret();
/// assert_eq!(plenty_crypto::keys::spki(&k.public_key()).len(), 91);
/// ```
pub fn spki(public: &PublicKey) -> Vec<u8> {
    public
        .to_public_key_der()
        .map(|d| d.as_bytes().to_vec())
        .unwrap_or_default()
}

/// A P-256 private key from PKCS#8 DER (only ever the server's own, or a test's).
///
/// ```
/// assert!(plenty_crypto::keys::secret_from_pkcs8(&[0; 10]).is_err());
/// ```
pub fn secret_from_pkcs8(pkcs8: &[u8]) -> Result<SecretKey, CryptoError> {
    SecretKey::from_pkcs8_der(pkcs8).map_err(|_| CryptoError::BadKey)
}

/// A private key as PKCS#8 DER (the Plenty Connect server's `keys.json` `boxKey.priv`, as Node's
/// `privateKey.export({ type: 'pkcs8', format: 'der' })` keeps it; Node reads this back).
///
/// ```
/// let s = plenty_crypto::keys::new_secret();
/// let der = plenty_crypto::keys::pkcs8(&s).unwrap();
/// assert_eq!(plenty_crypto::keys::secret_from_pkcs8(&der).unwrap().to_bytes(), s.to_bytes());
/// ```
pub fn pkcs8(secret: &SecretKey) -> Result<Vec<u8>, CryptoError> {
    use p256::pkcs8::EncodePrivateKey;
    secret
        .to_pkcs8_der()
        .map(|d| d.as_bytes().to_vec())
        .map_err(|_| CryptoError::BadKey)
}

/// A new random P-256 key (a box's one-off key; a server's own key): 32 bytes from the system, tried again in the
/// rare case they aren't a valid key (zero, or not below the curve's order), so every valid key is equally likely.
///
/// ```
/// let a = plenty_crypto::keys::new_secret();
/// assert_ne!(a.to_bytes(), plenty_crypto::keys::new_secret().to_bytes());
/// ```
pub fn new_secret() -> SecretKey {
    loop {
        let mut bytes = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(&mut bytes[..]);
        if let Ok(key) = SecretKey::from_slice(&bytes[..]) {
            return key;
        }
    }
}

/// ECDH: the shared secret's x-coordinate, as Node's `diffieHellman` and Java's `KeyAgreement` give it.
///
/// ```
/// let (a, b) = (plenty_crypto::keys::new_secret(), plenty_crypto::keys::new_secret());
/// assert_eq!(plenty_crypto::keys::ecdh(&a, &b.public_key()), plenty_crypto::keys::ecdh(&b, &a.public_key()));
/// ```
pub fn ecdh(mine: &SecretKey, theirs: &PublicKey) -> Zeroizing<[u8; 32]> {
    let shared = p256::ecdh::diffie_hellman(mine.to_nonzero_scalar(), theirs.as_affine());
    let bytes: [u8; 32] = (*shared.raw_secret_bytes()).into();
    Zeroizing::new(bytes)
}

/// HKDF-SHA256 for 32 bytes. An empty salt means 32 zero bytes (RFC 5869), as the Kotlin code does.
///
/// ```
/// assert_eq!(plenty_crypto::keys::hkdf32(b"k", b"", b"i").bytes(), plenty_crypto::keys::hkdf32(b"k", &[0; 32], b"i").bytes());
/// ```
pub fn hkdf32(ikm: &[u8], salt: &[u8], info: &[u8]) -> Key {
    let zero = [0u8; 32];
    let hk = Hkdf::<Sha256>::new(Some(if salt.is_empty() { &zero } else { salt }), ikm);
    let mut out = Zeroizing::new([0u8; 32]);
    // 32 bytes is always a valid HKDF-SHA256 length
    if hk.expand(info, &mut out[..]).is_err() {
        out.fill(0);
    }
    Key(out)
}

/// Random bytes from the system.
///
/// ```
/// assert_eq!(plenty_crypto::keys::random_bytes(12).len(), 12);
/// ```
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    OsRng.fill_bytes(&mut v);
    v
}

/// AES-256-GCM, giving `ciphertext | tag` (16) as Java and RustCrypto do.
///
/// ```
/// use plenty_crypto::keys::{gcm_seal, gcm_open, Key};
/// let k = Key::from_slice(&[3; 32]).unwrap();
/// let sealed = gcm_seal(&k, &[0; 12], b"hi", b"").unwrap();
/// assert_eq!(gcm_open(&k, &[0; 12], &sealed, b"").unwrap(), b"hi");
/// ```
pub fn gcm_seal(key: &Key, iv: &[u8], plain: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if iv.len() != 12 {
        return Err(CryptoError::BadEncoding);
    }
    let cipher = Aes256Gcm::new_from_slice(key.bytes()).map_err(|_| CryptoError::BadKey)?;
    let nonce: [u8; 12] = iv.try_into().map_err(|_| CryptoError::BadEncoding)?;
    cipher
        .encrypt(&Nonce::from(nonce), Payload { msg: plain, aad })
        .map_err(|_| CryptoError::TooBig)
}

/// Opens `ciphertext | tag` (16) made by [`gcm_seal`] (or Java, or Node with the tag at the end).
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[3; 32]).unwrap();
/// assert!(plenty_crypto::keys::gcm_open(&k, &[0; 12], &[1; 20], b"").is_err());
/// ```
pub fn gcm_open(key: &Key, iv: &[u8], sealed: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if iv.len() != 12 || sealed.len() < 16 {
        return Err(CryptoError::DoesNotOpen);
    }
    let cipher = Aes256Gcm::new_from_slice(key.bytes()).map_err(|_| CryptoError::BadKey)?;
    let nonce: [u8; 12] = iv.try_into().map_err(|_| CryptoError::DoesNotOpen)?;
    cipher
        .decrypt(&Nonce::from(nonce), Payload { msg: sealed, aad })
        .map_err(|_| CryptoError::DoesNotOpen)
}
