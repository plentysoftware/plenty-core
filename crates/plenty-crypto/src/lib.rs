//! Keys, the encrypted link ("the box"), signing and sealing, exactly as Plenty Connect's protocol v1 and the Kotlin
//! shared code do them (`docs/PLENTY-CORE.md` §8). Every format here has test vectors (`vectors/`), written by the
//! old code; if Rust disagrees with a vector, Rust is wrong.
//!
//! Private keys of a phone never come here: signing goes through [`signing::DeviceKey`], done by `plenty-shell`.
//!
//! ```
//! assert_eq!(plenty_crypto::encoding::b64u(b"hi"), "aGk");
//! ```

pub mod applock;
pub mod atrest;
pub mod boxv1;
pub mod container;
pub mod encoding;
mod error;
pub mod folder;
pub mod keys;
pub mod locked;
pub mod mailbox;
pub mod notelock;
pub mod pairing;
pub mod parcel;
pub mod signing;

pub use error::CryptoError;
