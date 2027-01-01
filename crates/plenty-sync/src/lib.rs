//! The client engine (`docs/PLENTY-CORE.md` §10): joining a Plenty Connect server, the signed and encrypted calls,
//! home and away addresses, files of any size, and push and pull for an app's records.
//!
//! Blocking by design: run it on a background thread (the shell schedules it), never the screen's.
//!
//! ```
//! use plenty_sync::link::JoinLink;
//! assert!(JoinLink::parse("https://example.com").is_none());
//! ```

/// Home and away server addresses, never locked to one (Plenty Core 0.34.9).
pub mod addresses;
/// The brake on mass deletes: this phone's own and the server's held deletes (Plenty Core 0.35.0, ENG-10).
pub mod brake;
pub mod budget;
pub mod calendar_bridge;
/// Sync clashes: a thing changed on two phones, both versions kept for the person (Plenty Core 0.35.0, K8).
pub mod clash;
pub mod client;
pub mod door;
/// A download that carries on where it stopped (country maps: Plenty Find, Plenty Refuel).
pub mod download;
pub mod engine;
pub mod error;
/// A family store's collection in the round (Plenty Core 0.34.3).
pub mod extras;
/// A Plenty Connect server in memory, for tests (the `testkit` feature).
#[cfg(any(test, feature = "testkit"))]
pub mod fake;
pub mod family;
/// A family store shared by the apps of one family on a phone, through the door (Plenty Core 0.34.3).
pub mod family_store;
pub mod files;
pub mod http;
pub mod identity;
/// Getting your things: every app's first pull after joining as one card (Plenty Core 0.35.4, the join-progress hook).
pub mod join_progress;
pub mod join_runner;
/// Kept on this phone after a delete from Plenty Connect only (`gone: "kept"`, Plenty Core 0.34.7).
pub mod kept_here;
pub mod kinds;
pub mod link;
pub mod live;
/// The household's maps from Plenty Connect: countries, the map token, the source order and our style (Plenty Find).
pub mod maptiles;
pub mod net;
pub mod outside;
pub mod parcels;
/// The household's people photos from Plenty Connect (`people-photos`; Plenty Find's own photo).
pub mod people_photos;
pub mod phone;
/// The home server's own certificate, pinned at join (Plenty Core 0.35.0, SEC-09).
pub mod pin;
/// Plenty Connect's privacy pages, the phone's side: role, Who saw what, Safety reset, Emergency access, the
/// household's defaults (Plenty Core 0.35.0).
pub mod privacy;
pub mod push;
pub mod removed_here;
pub mod restore;
pub mod round;
pub mod schedule;
pub mod settings_copy;
pub mod shared_contacts;
pub mod socket;
pub mod state;
#[cfg(feature = "http")]
pub mod tiles;
pub mod ways;

pub use client::{AppInfo, Client};
pub use engine::{Engine, Report};
pub use error::SyncError;

/// Time, passed in so tests are exact.
pub trait Clock: Send + Sync {
    /// Now, in ms since 1970.
    fn now_ms(&self) -> i64;
    /// Waits (between tries).
    fn sleep_ms(&self, ms: u64);
}

/// The phone's own clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0)
    }

    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}
