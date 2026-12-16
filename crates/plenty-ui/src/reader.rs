//! The reader view (Plenty Bookmarks handover §5.10 and §12.1 #2; News uses it too): how it looks (text size, line
//! spacing, theme and font, each kept as a small number), where you're up to as the page scrolls, and its Text and
//! theme panel's words. The page itself is `ReaderView` in `plenty.slint`, drawing Markdown blocks (an article's
//! HTML becomes Markdown with `plenty_links::readable::markdown`, then `plenty_ui::markdown::blocks`).

/// Text size and line spacing go from 1 to this (3 is the middle).
pub const STEPS: i64 = 5;

/// The reader's theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadTheme {
    /// As the app.
    App,
    /// Light.
    Light,
    /// Dark.
    Dark,
    /// True black.
    Black,
}

impl ReadTheme {
    /// From the kept word (`app`, `light`, `dark`, `black`).
    pub fn from_key(s: &str) -> ReadTheme {
        match s {
            "light" => ReadTheme::Light,
            "dark" => ReadTheme::Dark,
            "black" => ReadTheme::Black,
            _ => ReadTheme::App,
        }
    }

    /// The kept word.
    pub fn key(self) -> &'static str {
        match self {
            ReadTheme::App => "app",
            ReadTheme::Light => "light",
            ReadTheme::Dark => "dark",
            ReadTheme::Black => "black",
        }
    }
}

/// How the reader looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The text's size compared with the app's (1.0 the same).
    pub scale: f32,
    /// Space between lines and paragraphs, in px.
    pub gap: f32,
    /// The page's colour.
    pub page: u32,
    /// The words' colour.
    pub text: u32,
    /// Quiet words (the line above the title).
    pub quiet: u32,
    /// A serif font.
    pub serif: bool,
}

/// The look for the kept choices: `size` and `spacing` from 1 to [`STEPS`], the theme, the font (`serif` or not),
/// and whether the app itself is light (for "As the app").
pub fn look(
    size: i64,
    spacing: i64,
    theme: ReadTheme,
    serif: bool,
    app_light: bool,
    app_page: u32,
) -> Look {
    let size = size.clamp(1, STEPS);
    let spacing = spacing.clamp(1, STEPS);
    let scale = [0.85_f32, 0.95, 1.1, 1.25, 1.45]
        .get((size - 1) as usize)
        .copied()
        .unwrap_or(1.1);
    let gap = [6.0_f32, 10.0, 14.0, 20.0, 28.0]
        .get((spacing - 1) as usize)
        .copied()
        .unwrap_or(14.0);
    let (page, text, quiet) = match theme {
        ReadTheme::Light => (0xF4F1EA, 0x1B1B1B, 0x5C5C5C),
        ReadTheme::Dark => (0x1C1C1E, 0xE8E8E8, 0xA8B0BD),
        ReadTheme::Black => (0x000000, 0xD9D9D9, 0xA8B0BD),
        ReadTheme::App if app_light => (app_page, 0x1B1B1B, 0x5C5C5C),
        ReadTheme::App => (app_page, 0xD9D9D9, 0xA8B0BD),
    };
    Look {
        scale,
        gap,
        page,
        text,
        quiet,
        serif,
    }
}

/// Where you're up to (0 to 100) from how far the page has scrolled.
///
/// ```
/// assert_eq!(plenty_ui::reader::progress(500.0, 2000.0, 1000.0), 50);
/// assert_eq!(plenty_ui::reader::progress(0.0, 500.0, 1000.0), 100, "it all fits");
/// ```
pub fn progress(scrolled: f32, content: f32, view: f32) -> i64 {
    let room = content - view;
    if room <= 1.0 {
        return 100;
    }
    ((scrolled.max(0.0) / room).clamp(0.0, 1.0) * 100.0).round() as i64
}

/// How far to scroll to be back where you were up to.
pub fn scroll_for(progress: i64, content: f32, view: f32) -> f32 {
    (content - view).max(0.0) * (progress.clamp(0, 100) as f32 / 100.0)
}

/// The line above the title: "home-assistant.io · 8 min read · kept 12 December 2026".
pub fn meta_line(site: &str, minutes: usize, kept: &str) -> String {
    let mut parts = vec![site.to_string()];
    if minutes > 0 {
        parts.push(crate::words::fill(
            "plenty_core_min_read",
            &[&minutes.to_string()],
        ));
    }
    if !kept.is_empty() {
        parts.push(crate::words::fill("plenty_core_kept_on", &[kept]));
    }
    parts.join(" · ")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn looks() {
        let mid = look(3, 3, ReadTheme::Black, false, false, 0);
        assert_eq!(mid.page, 0);
        assert!((mid.scale - 1.1).abs() < 0.01);
        assert!(look(9, 9, ReadTheme::Light, true, false, 0).scale > mid.scale);
        assert_eq!(
            look(1, 1, ReadTheme::App, false, true, 0xFFFFFF).text,
            0x1B1B1B
        );
        assert_eq!(ReadTheme::from_key(ReadTheme::Dark.key()), ReadTheme::Dark);
    }

    #[test]
    fn where_you_are() {
        assert_eq!(progress(0.0, 3000.0, 1000.0), 0);
        assert_eq!(progress(2000.0, 3000.0, 1000.0), 100);
        assert_eq!(progress(5000.0, 3000.0, 1000.0), 100);
        assert_eq!(progress(-5.0, 3000.0, 1000.0), 0);
        assert!((scroll_for(50, 3000.0, 1000.0) - 1000.0).abs() < 0.1);
        assert_eq!(
            meta_line("e.com", 8, "12 December 2026"),
            "e.com · 8 min read · kept 12 December 2026"
        );
    }
}
