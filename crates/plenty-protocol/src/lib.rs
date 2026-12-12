//! Plenty Connect's protocol v1 (`plenty-connect/docs/protocol.md`, `docs/api.md`): problems with their plain
//! words, error answers, and feature names. Part of Plenty Core (`docs/PLENTY-CORE.md` §9).
//!
//! ```
//! use plenty_protocol::problem::words_for;
//! assert_eq!(words_for("full"), "Your space on your Plenty Connect server is full. Make room, or ask an admin for more.");
//! ```

pub mod answer;
pub mod features;
pub mod problem;
