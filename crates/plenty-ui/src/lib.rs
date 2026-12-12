//! The Plenty look (`docs/PLENTY-CORE.md` §12, the Standard's §5 to §8 and §13): the theme's colours and the
//! person's choices in Make it yours and Accessibility, the region's formats, the shared words, and (on Slint) the
//! pieces every screen is made of. Apps use these only: no app draws its own bar, dialog, menu or Settings page.
//!
//! ```
//! use plenty_ui::theme::{Choices, Theme};
//! let t = Theme::from(&Choices::default(), true);
//! assert_eq!(t.page, 0x000000, "true black is the default");
//! ```

pub mod region;
pub mod theme;
pub mod words;
