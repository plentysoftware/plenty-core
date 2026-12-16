//! Links, for Plenty Bookmarks and every app that keeps or shows links (Plenty Core, branch `bookmarks-core`; the
//! Plenty Bookmarks design handover 1.0.0, §8 and §12.1).
//!
//! - [`clean`]: tracking bits out of an address (the list lives here so Talk, News and others share it), and every
//!   link in a piece of shared text.
//! - [`matchkey`]: the key that finds a link saved twice.
//! - [`details`]: a page's title, description, site, picture and icon, and the fetching rules.
//! - [`readable`]: the readable copy of an article, and its reading time.
//! - [`check`]: a link check's outcome, and the Wayback Machine's addresses.
//! - [`bookmark_files`]: Netscape HTML and XBEL both ways.
//! - [`pixels`]: tracking pixels taken out of a story's HTML before anything loads (branch `news-core`).
//!
//! Pure Rust with no network of its own (the app fetches through Plenty Core's network piece), so the same code
//! builds for WebAssembly for the browser extension later. Outside input never panics. Nothing is logged.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod bookmark_files;
pub mod check;
pub mod clean;
pub mod details;
pub mod matchkey;
pub mod pixels;
pub mod readable;
