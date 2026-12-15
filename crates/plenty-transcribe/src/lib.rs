//! Writing down what's said, on the phone (Plenty Core's `recorder-core`, built for Plenty Voice Recorder; Notes'
//! voice notes and Talk's call notes can use it). Nothing is sent anywhere.
//!
//! - [`queue`]: pieces of sound waiting to be written down (16-bit 16 kHz mono files named
//!   `%019d_<id>_<startMs>.pcm`, Plenty Voice Recorder 0.20.3's names), so nothing is lost if the app closes and
//!   pieces 0.20.3 left are written down by its rewrite.
//! - [`runner`]: takes the pieces in order with one model loaded (loaded again only when it changes), hands back
//!   lines with their times in the recording, keeps the end of the last piece as a hint for the next, and stops when
//!   asked. The model itself is an [`runner::Engine`]: whisper.cpp ([`whisper`], feature `whisper`) on the phone, a
//!   fake in tests.
//! - [`model`]: whisper.cpp's model check (`lmgg`) and a download pinned by size and SHA-256 that carries on where it
//!   stopped (Range), through Plenty Core's network piece.
//!
//! ```
//! use plenty_transcribe::queue::{piece_name, parse_name};
//! let n = piece_name(1_765_000_000_000_000, "6f1c2a9e-0b7d", 12_050);
//! assert_eq!(n, "0001765000000000000_6f1c2a9e-0b7d_12050.pcm");
//! assert_eq!(parse_name(&n), Some((1_765_000_000_000_000, "6f1c2a9e-0b7d".to_string(), 12_050)));
//! ```

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod model;
pub mod queue;
pub mod runner;
#[cfg(feature = "whisper")]
pub mod whisper;
