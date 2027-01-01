//! The family's shared data: collections, record ids, share strings, rights, records and limits.
//!
//! Part of Plenty Core (`docs/PLENTY-CORE.md` §7). Everything here matches the Node server and Kotlin shared
//! code; the test vectors (`vectors/`) are the truth, and if Rust disagrees with a vector, Rust is wrong.
//!
//! ```
//! use plenty_model::share::Share;
//! assert_eq!(Share::parse(Some("household")).format(), "household");
//! ```

pub mod collections;
pub mod credits;
pub mod extras;
pub mod family;
pub mod ids;
pub mod limits;
pub mod record;
pub mod rights;
pub mod share;
pub mod source;
