//! Playing a list of songs (Plenty Core, built for Plenty Music; Voice Recorder's playlist and Notes' voice notes can
//! use it). Plain Rust that runs the same on the computer and the phone: the decoder (`plenty-audio`, symphonia, or
//! the phone's own through the shell) and the speaker (the shell's AAudio) sit behind [`engine::Song`] and the app's
//! audio callback, which calls [`engine::Engine::fill`].
//!
//! - [`gapless`]: each song's encoder delay and padding (LAME/Xing, iTunSMPB, the MP4 edit list) and the trimming.
//! - [`eq`]: the ten-band equaliser, volume levelling and the soft limiter.
//! - [`engine`]: the player itself: gapless joins, crossfade that never splits an album, fades, the clock.
//!
//! ```
//! use plenty_player::eq::levelling_db;
//! assert_eq!(levelling_db("album", Some(-3.0), Some(-6.0)), -6.0);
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

pub mod engine;
pub mod eq;
pub mod gapless;
