//! The Plenty look (`docs/PLENTY-CORE.md` §12, the Standard's §5 to §8 and §13): the theme's colours and the
//! person's choices in Make it yours and Accessibility, the region's formats, the shared words, and (on Slint) the
//! pieces every screen is made of. Apps use these only: no app draws its own bar, dialog, menu or Settings page.
//!
//! ```
//! use plenty_ui::theme::{Choices, Theme};
//! let t = Theme::from(&Choices::default(), true);
//! assert_eq!(t.page, 0x000000, "a dark phone starts on true black");
//! ```

/// The Plenty Core version this app is built with (About shows it under the app's own version).
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod accessibility;
pub mod action_card;
pub mod actions;
pub mod add_to_calendar;
pub mod arrange;
pub mod ask;
pub mod band;
pub mod bin;
/// The brake on mass deletes: the question and its words (Plenty Core 0.35.0, ENG-10).
pub mod brake;
pub mod bulk;
pub mod busy;
pub mod calendar;
pub mod chart;
pub mod chips;
pub mod choose;
/// A sync clash side by side: Keep mine, Keep theirs or Keep both (Plenty Core 0.35.0, K8).
pub mod clash;
pub mod colour;
pub mod data_lock;
pub mod days;
pub mod emoji;
pub mod feedback;
/// Start work that waits for the app's first frame (Plenty Core 0.34.4).
pub mod first_frame;
pub mod first_open;
pub mod folders;
pub mod form;
pub mod format;
pub mod foundations;
pub mod frames;
pub mod glue;
pub mod help;
/// Undo everywhere, one thing brought back, and change history: the words (Plenty Core 0.35.0, C2).
pub mod history;
pub mod household;
pub mod icons;
pub mod join;
pub mod join_start;
pub mod joining;
pub mod keypad;
pub mod list_detail;
pub mod list_pick;
pub mod lock;
pub mod locked;
pub mod map;
pub mod markdown;
pub mod menu;
pub mod pages;
pub mod people;
pub mod person_look;
pub mod pick;
pub mod picker;
pub mod picture;
pub mod pinch;
pub mod pins;
pub mod printed;
pub mod privacy;
pub mod privacy_pages;
pub mod protect;
pub mod qr;
pub mod quick;
pub mod reach;
pub mod reader;
pub mod receipts;
pub mod region;
pub mod safety;
pub mod scan;
pub mod screenshots;
pub mod select;
pub mod send_once;
pub mod server;
pub mod settings;
pub mod setup;
pub mod setup_steps;
pub mod share;
pub mod share_menu;
pub mod shared;
pub mod shared_rows;
pub mod stats;
pub mod suggest;
pub mod sync_needs;
pub mod sync_status;
pub mod tabs;
pub mod tags;
pub mod theme;
pub mod things;
pub mod tiles;
pub mod timing;
pub mod tools;
pub mod topbar;
pub mod transfer;
pub mod viewfinder;
pub mod warning;
pub mod waveform;
pub mod whats_new;
pub mod wheel;
pub mod when;
pub mod widget_look;
pub mod words;

/// Where the Slint pieces are (`ui/plenty.slint`, which re-exports the piece files in `ui/pieces/`, and the icons),
/// for an app's build script to give to Slint as the `@plenty` library.
///
/// ```
/// assert!(plenty_ui::slint_dir().join("plenty.slint").exists());
/// ```
pub fn slint_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")
}
