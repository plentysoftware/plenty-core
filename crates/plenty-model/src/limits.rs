//! The limits phones and the server work to (protocol.md; `plenty-connect/src/api.mjs`, `parcels.mjs`).
//!
//! ```
//! assert_eq!(plenty_model::limits::MAX_CHANGES_PER_SEND, 1000);
//! ```

/// Changes in one POST /api/v1/sync.
pub const MAX_CHANGES_PER_SEND: usize = 1000;
/// Changes in one GET /api/v1/sync unless asked for fewer.
pub const DEFAULT_READ: usize = 500;
/// Files bigger than this are read and written a piece at a time (the family's `PlentyFiles.BIG`).
pub const BIG: u64 = 8 * 1024 * 1024;
/// The biggest parcel, unless an admin changes it.
pub const PARCEL_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// How much may wait for one person, and from one person, unless an admin changes it.
pub const PARCEL_PER_PERSON_BYTES: u64 = 10 * 1024 * 1024 * 1024;
/// Days a parcel waits before it goes.
pub const PARCEL_DAYS: u32 = 7;
/// How long an app keeps every change, so it can be undone, unless the person picks another (Plenty Core 0.35.0,
/// C2: 7 days, in hours).
pub const HISTORY_DEFAULT_HOURS: i64 = 7 * 24;
/// The choices for how long changes are kept: 24 hours, 3 days, 7 days (the default), 14 days, 30 days.
pub const HISTORY_CHOICES_HOURS: [i64; 5] = [24, 3 * 24, 7 * 24, 14 * 24, 30 * 24];
/// Backups each phone keeps (the newest).
pub const BACKUPS_KEPT: usize = 8;
/// How far a phone's clock may be off (ms).
pub const CLOCK_SKEW_MS: i64 = 10 * 60 * 1000;
