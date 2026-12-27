//! The Plenty look's colours (the Kotlin `PlentyTheme`): the app colour on the bars, one accent for things you press,
//! and light, dark or true-black pages. Colours are 0xRRGGBB. Everything a person chooses in Make it yours and
//! Accessibility is in [Choices], read from the same settings keys the Kotlin apps use.

/// Follow the phone's light or dark.
pub const FOLLOW_PHONE: i32 = 0;
/// Always light.
pub const LIGHT: i32 = 1;
/// Always dark.
pub const DARK: i32 = 2;
/// Always true black.
pub const BLACK: i32 = 3;

/// The Plenty Apps family colours.
pub const FAMILY_BAR: u32 = 0x0F1F3A;
/// The family accent.
pub const FAMILY_ACCENT: u32 = 0x2FBF71;
/// Home Assistant blue.
pub const HA_BLUE: u32 = 0x18BCF2;

/// Bar colours offered first: each dark enough for white text on it.
pub const BAR_COLOURS: &[(u32, &str)] = &[
    (0x13233F, "Navy"),
    (0x1F2937, "Slate"),
    (0x0F3D2E, "Forest"),
    (0x0B4F6C, "Ocean"),
    (0x3B1E4A, "Plum"),
    (0x5A1F2B, "Wine"),
    (0x4A3B12, "Bronze"),
    (0x000000, "Black"),
];
/// Accent colours offered first: each reads on light and dark pages.
pub const ACCENT_COLOURS: &[(u32, &str)] = &[
    (0x2FBF71, "Green"),
    (0x1FB5A8, "Teal"),
    (0x4C8DF6, "Blue"),
    (0x8B6CF2, "Violet"),
    (0xE5566B, "Rose"),
    (0xF2994A, "Orange"),
    (0xE3B341, "Gold"),
    (0x8A9A5B, "Olive"),
];

const LIGHT_PAGE: u32 = 0xF4F6F9;
const LIGHT_TEXT: u32 = 0x13233F;
const DARK_PAGE: u32 = 0x0F1724;
const DARK_TEXT: u32 = 0xF2F5F9;
const WHITE: u32 = 0xFFFFFF;
const BLACK_C: u32 = 0x000000;

/// What the person chose (settings keys in brackets, as the Kotlin apps keep them).
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    /// `plenty_theme_mode`: [FOLLOW_PHONE] (Use device default), [LIGHT], [DARK] or [BLACK]. New installs start on
    /// [FOLLOW_PHONE] (Plenty Core 0.35.0; the Standard 5.0.1 §0c point 19: settings start at the device's own, and
    /// True black follows a dark phone); a choice already made, or carried over from a Kotlin app, is kept.
    pub theme_mode: i32,
    /// `plenty_widget_style`: the app's widgets 0 match the app, 1 light, 2 dark.
    pub widget_style: i32,
    /// `plenty_true_black`: a black page in dark mode (on to start with).
    pub true_black: bool,
    /// `plenty_style`: 0 the Plenty look, 1 Simple.
    pub style: i32,
    /// `plenty_band`: Simple style keeps the coloured band in dark mode.
    pub band: bool,
    /// `plenty_bar_color`, or the app's own (or the family's).
    pub bar: Option<u32>,
    /// `plenty_accent_color`, or the app's own.
    pub accent: Option<u32>,
    /// `plenty_family_colours`: every app in the family colours.
    pub family: bool,
    /// `plenty_high_contrast`.
    pub high_contrast: bool,
    /// `plenty_bold`.
    pub bold: bool,
    /// `plenty_spacing`.
    pub spacing: bool,
    /// `plenty_big_touch`.
    pub big_touch: bool,
    /// `plenty_no_swiping`.
    pub no_swiping: bool,
    /// `plenty_reduce_motion`.
    pub reduce_motion: bool,
    /// `plenty_long_messages`.
    pub long_messages: bool,
    /// `plenty_roundness`: 0 square, 1 soft, 2 normal, 3 extra.
    pub roundness: i32,
    /// `plenty_density`: 0 compact, 1 normal, 2 roomy.
    pub density: i32,
    /// `plenty_tab_labels`: 0 always, 1 only the tab you're on.
    pub tab_labels: i32,
    /// `font_size`: 0 small, 1 normal, 2 large, 3 extra large (on top of the phone's own text size).
    pub font_size: i32,
    /// `plenty_simple_mode` (Plenty Core 0.35.0, C3; off): Simple mode, inside Accessibility: bigger and calmer, with
    /// what matters kept on the main screens ([`crate::accessibility`]).
    pub simple_mode: bool,
    /// `plenty_simple_mode_locked`: Simple mode needs the app's PIN to turn off (off).
    pub simple_locked: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Choices {
            theme_mode: FOLLOW_PHONE,
            widget_style: 0,
            true_black: true,
            style: 0,
            band: true,
            bar: None,
            accent: None,
            family: false,
            high_contrast: false,
            bold: false,
            spacing: false,
            big_touch: false,
            no_swiping: false,
            reduce_motion: false,
            long_messages: false,
            roundness: 2,
            density: 1,
            tab_labels: 0,
            font_size: 1,
            simple_mode: false,
            simple_locked: false,
        }
    }
}

/// The colours and sizes a screen is drawn with, worked out from [Choices].
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// Whether it's dark.
    pub dark: bool,
    /// The page.
    pub page: u32,
    /// Text on the page.
    pub text: u32,
    /// The bars (app colour), as shown.
    pub bar: u32,
    /// Text and icons on the bars.
    pub on_bar: u32,
    /// The accent exactly as chosen: filled buttons, switches, the selected tab.
    pub accent: u32,
    /// Text and icons on the accent.
    pub on_accent: u32,
    /// The accent for text and thin lines: readable on the page.
    pub text_accent: u32,
    /// Corner factor (0 square .. 1.4 extra; 0 in Simple).
    pub corner: f32,
    /// Space factor (0.75 compact, 1 normal, 1.3 roomy).
    pub space: f32,
    /// Text size factor from `font_size`.
    pub text_size: f32,
    /// The smallest touch target, in dp (48, or 56 with bigger buttons).
    pub touch: f32,
}

impl Theme {
    /// The theme for `choices`, with `phone_dark` the phone's own light or dark, and the app's own colours.
    pub fn for_app(c: &Choices, phone_dark: bool, app_bar: u32, app_accent: u32) -> Theme {
        let dark = match c.theme_mode {
            LIGHT => false,
            DARK | BLACK => true,
            _ => phone_dark,
        };
        let simple = c.style == 1;
        let page = if c.theme_mode == BLACK || (dark && (c.true_black || simple)) {
            BLACK_C
        } else if dark {
            if c.high_contrast {
                BLACK_C
            } else {
                DARK_PAGE
            }
        } else if simple || c.high_contrast {
            WHITE
        } else {
            LIGHT_PAGE
        };
        let text = match (dark, c.high_contrast) {
            (true, true) => WHITE,
            (true, false) => DARK_TEXT,
            (false, true) => BLACK_C,
            (false, false) => LIGHT_TEXT,
        };
        let (def_bar, def_accent) = if c.family {
            (FAMILY_BAR, FAMILY_ACCENT)
        } else {
            (app_bar, app_accent)
        };
        let bar_chosen = c.bar.unwrap_or(def_bar) & 0xFFFFFF;
        // every word on an app-colour bar is plain white (Plenty Core 0.35.0; the Standard 5.0.1 §5.1, outside review
        // DES-06): a bar white doesn't reach 4.5:1 on is darkened until it does
        let bar = if simple && dark && !c.band {
            BLACK_C
        } else {
            bar_for_white(bar_chosen)
        };
        let button = c.accent.unwrap_or(def_accent) & 0xFFFFFF;
        let accent = if c.high_contrast {
            readable_accent(button, page, true)
        } else {
            button
        };
        let corner = if simple {
            0.0
        } else {
            match c.roundness {
                0 => 0.0,
                1 => 0.5,
                3 => 1.4,
                _ => 1.0,
            }
        };
        let space = match c.density {
            0 => 0.75,
            2 => 1.3,
            _ => 1.0,
        };
        let text_size = match c.font_size {
            0 => 0.85,
            2 => 1.15,
            3 => 1.3,
            _ => 1.0,
        };
        Theme {
            dark,
            page,
            text,
            bar,
            on_bar: WHITE,
            accent,
            on_accent: on_colour(accent),
            text_accent: readable_text_accent(button, page, card_on(page, dark), c.high_contrast),
            corner,
            space,
            text_size,
            touch: if c.big_touch { 56.0 } else { 48.0 },
        }
    }

    /// The theme with the family colours as the app's own.
    pub fn from(c: &Choices, phone_dark: bool) -> Theme {
        Theme::for_app(c, phone_dark, FAMILY_BAR, FAMILY_ACCENT)
    }

    /// Softer words (hints, the line under a row) on `behind`, readable at 4.5:1.
    pub fn hint_on(&self, behind: u32) -> u32 {
        readable_hint(self.text, behind, 4.5, 0.5)
    }

    /// The hint grey (`PlentyTheme.quiet`: hints, the line under a row), readable at 4.5:1 on every surface it sits
    /// on, the field surface (the lightest of the dark themes', the darkest of Light's) included (Plenty Core 0.35.0;
    /// the Standard 5.0.1 §5.3, outside review DES-05). True black's is `#9A9C9F` (was `#87898C`: 3.7:1 on the
    /// field), Dark's `#A0A2A5`, Light's `#5D687C`; with high contrast, 7:1.
    ///
    /// ```
    /// use plenty_ui::theme::{contrast, field_on, Choices, Theme};
    /// let t = Theme::from(&Choices::default(), true);
    /// assert_eq!(t.hint(), 0x9A9C9F);
    /// assert!(contrast(t.hint(), field_on(t.page, t.dark)) >= 4.5);
    /// ```
    pub fn hint(&self) -> u32 {
        let field = field_on(self.page, self.dark);
        match (self.page, self.text) {
            (BLACK_C, DARK_TEXT) => 0x9A9C9F,
            (DARK_PAGE, DARK_TEXT) => 0xA0A2A5,
            (LIGHT_PAGE, LIGHT_TEXT) => 0x5D687C,
            _ => {
                // high contrast's text is plain white or black: its hints reach 7:1
                let needed = if self.text == WHITE || self.text == BLACK_C {
                    7.0
                } else {
                    4.5
                };
                softest_readable(self.text, field, needed)
            }
        }
    }
}

/// `bar` darkened (toward black, a little at a time) until plain white reads on it at 4.5:1; a bar white already
/// reads on is kept exactly (Plenty Core 0.35.0, DES-06).
///
/// ```
/// use plenty_ui::theme::{bar_for_white, contrast};
/// assert_eq!(bar_for_white(0x13233F), 0x13233F);
/// assert!(contrast(0xFFFFFF, bar_for_white(0xF2C94C)) >= 4.5);
/// ```
pub fn bar_for_white(bar: u32) -> u32 {
    let mut c = bar & 0xFFFFFF;
    let mut step = 0;
    while contrast(WHITE, c) < 4.5 && step < 60 {
        c = mix(c, BLACK_C, 0.04);
        step += 1;
    }
    c
}

/// `text` faded toward `behind` as far as it can go (half the way at most, in hundredths) while still reading at
/// `needed`:1 on it.
pub fn softest_readable(text: u32, behind: u32, needed: f64) -> u32 {
    for i in (0..=50).rev() {
        let c = mix(text, behind, i as f32 / 100.0);
        if contrast(c, behind) >= needed {
            return c;
        }
    }
    if contrast(text, behind) >= needed {
        text
    } else {
        on_colour(behind)
    }
}

/// An app's own colours laid over the person's theme at runtime (Plenty Core branch `joey-core`, for Little Joey's
/// night look: warm amber on black, with no white or blue light). Each colour is kept only where it still reads at
/// 4.5:1; anything that wouldn't is made readable the family's way. The person's chosen theme is never changed: the
/// app draws with the overlaid theme while its overlay is on.
///
/// ```
/// use plenty_ui::theme::{contrast, Choices, Overlay, Theme};
/// let t = Theme::from(&Choices::default(), true);
/// let night = Overlay { page: 0x000000, text: 0xC98A5C, bar: 0x2A140C, on_bar: 0xC98A5C, accent: 0x5A2A14, on_accent: 0xE0A070 };
/// let n = t.overlay(&night);
/// assert_eq!((n.page, n.text, n.bar, n.accent), (0x000000, 0xC98A5C, 0x2A140C, 0x5A2A14));
/// assert!(contrast(n.on_accent, n.accent) >= 4.5);
/// assert_eq!(n.corner, t.corner);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlay {
    /// The page.
    pub page: u32,
    /// Text on the page.
    pub text: u32,
    /// The bars.
    pub bar: u32,
    /// Text and icons on the bars.
    pub on_bar: u32,
    /// Filled buttons, switches, the chosen tab.
    pub accent: u32,
    /// Text and icons on the accent.
    pub on_accent: u32,
}

/// `want` on `behind` if it reads at 4.5:1, else the family's readable choice.
fn kept_or_readable(want: u32, behind: u32, fallback: impl Fn() -> u32) -> u32 {
    if contrast(want, behind) >= 4.5 {
        want
    } else {
        fallback()
    }
}

impl Theme {
    /// This theme with an app's own colours laid over it ([`Overlay`]); sizes, corners and spacing stay the
    /// person's.
    pub fn overlay(&self, o: &Overlay) -> Theme {
        let page = o.page & 0xFFFFFF;
        let dark = luminance(page) < 0.2;
        let text = kept_or_readable(o.text & 0xFFFFFF, page, || {
            readable_hint(o.text & 0xFFFFFF, page, 4.5, 0.0)
        });
        let bar = o.bar & 0xFFFFFF;
        let on_bar = kept_or_readable(o.on_bar & 0xFFFFFF, bar, || {
            readable_hint(o.on_bar & 0xFFFFFF, bar, 4.5, 0.0)
        });
        let accent = o.accent & 0xFFFFFF;
        let on_accent = kept_or_readable(o.on_accent & 0xFFFFFF, accent, || {
            readable_hint(o.on_accent & 0xFFFFFF, accent, 4.5, 0.0)
        });
        // thin accent lines and accent words: the on-accent colour where it reads on the page, else the text
        let text_accent = kept_or_readable(on_accent, page, || text);
        Theme {
            dark,
            page,
            text,
            bar,
            on_bar,
            accent,
            on_accent,
            text_accent,
            ..self.clone()
        }
    }
}

fn channel(c: u32) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative luminance (WCAG).
pub fn luminance(c: u32) -> f64 {
    0.2126 * channel((c >> 16) & 0xFF)
        + 0.7152 * channel((c >> 8) & 0xFF)
        + 0.0722 * channel(c & 0xFF)
}

/// The contrast ratio of two colours (WCAG).
///
/// ```
/// assert!((plenty_ui::theme::contrast(0xFFFFFF, 0x000000) - 21.0).abs() < 0.01);
/// ```
pub fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a) + 0.05, luminance(b) + 0.05);
    if la > lb {
        la / lb
    } else {
        lb / la
    }
}

/// `from` moved `amount` of the way to `to` (each channel cut to a whole number, as Kotlin's `toInt`).
pub fn mix(from: u32, to: u32, amount: f32) -> u32 {
    let ch = |shift: u32| {
        let (f, t) = (
            ((from >> shift) & 0xFF) as i32,
            ((to >> shift) & 0xFF) as i32,
        );
        (f + ((t - f) as f32 * amount) as i32).clamp(0, 255) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// White or black, whichever reads better on `c`.
pub fn on_colour(c: u32) -> u32 {
    if contrast(WHITE, c) >= contrast(BLACK_C, c) {
        WHITE
    } else {
        BLACK_C
    }
}

/// The accent as shown on `page`: darkened or lightened until it reads (3:1, or 4.5:1 with high contrast).
pub fn readable_accent(accent: u32, page: u32, high_contrast: bool) -> u32 {
    let needed = if high_contrast { 4.5 } else { 3.0 };
    let towards = if luminance(page) > 0.5 {
        BLACK_C
    } else {
        WHITE
    };
    let mut c = accent & 0xFFFFFF;
    let mut step = 0;
    while contrast(c, page) < needed && step < 20 {
        c = mix(c, towards, 0.08);
        step += 1;
    }
    c
}

/// The card colour a theme draws on its page (true black's cards, dark's, light's white), as the glue sets it.
pub fn card_on(page: u32, dark: bool) -> u32 {
    if dark {
        if page & 0xFFFFFF == 0 {
            0x1C1C1E
        } else {
            0x1B2433
        }
    } else {
        WHITE
    }
}

/// Edition 5's raised surface (Plenty Core 0.34.8; the Standard 5.0.0 §0c A3): dialogs, menus and sheets, one step
/// above the cards (True black `#26272A`, Dark `#232E40`, Light white with a shadow), as the glue sets it.
///
/// ```
/// use plenty_ui::theme::raised_on;
/// assert_eq!(raised_on(0x000000, true), 0x26272A);
/// assert_eq!(raised_on(0xF4F6F9, false), 0xFFFFFF);
/// ```
pub fn raised_on(page: u32, dark: bool) -> u32 {
    if dark {
        if page & 0xFFFFFF == 0 {
            0x26272A
        } else {
            0x232E40
        }
    } else {
        WHITE
    }
}

/// Edition 5's field and key surface (Plenty Core 0.34.8; the Standard 5.0.0 §0c A3): text boxes inside content,
/// second buttons and dial keys (True black `#303135`, Dark `#2D394D`, Light `#E9EDF2`), as the glue sets it.
///
/// ```
/// use plenty_ui::theme::field_on;
/// assert_eq!(field_on(0x000000, true), 0x303135);
/// assert_eq!(field_on(0xF4F6F9, false), 0xE9EDF2);
/// ```
pub fn field_on(page: u32, dark: bool) -> u32 {
    if dark {
        if page & 0xFFFFFF == 0 {
            0x303135
        } else {
            0x2D394D
        }
    } else {
        0xE9EDF2
    }
}

/// The blue of every ⓘ information icon, in every app, never the accent (Plenty Core 0.34.8; Declan, 26 Dec): `#4DA3FF`
/// on the dark themes and `#1F6FD1` on Light, each at least 4.5:1 on its page, cards and pop-ups.
///
/// ```
/// assert_eq!(plenty_ui::theme::info_on(true), 0x4DA3FF);
/// assert_eq!(plenty_ui::theme::info_on(false), 0x1F6FD1);
/// ```
pub fn info_on(dark: bool) -> u32 {
    if dark {
        0x4DA3FF
    } else {
        0x1F6FD1
    }
}

/// The faint line between rows in a card (Plenty Core 0.34.8; Declan's feedback 20, the Standard 5.0.0 §0c B11), as
/// 0xAARRGGBB: white at 5% on the dark themes, navy (Light's text) at 5% on Light.
///
/// ```
/// assert_eq!(plenty_ui::theme::line_on(true), 0x0DFF_FFFF);
/// assert_eq!(plenty_ui::theme::line_on(false), 0x0D13_233F);
/// ```
pub fn line_on(dark: bool) -> u32 {
    let base = if dark { WHITE } else { LIGHT_TEXT };
    (0x0D << 24) | base
}

/// The accent as text (values, links, outlined buttons, section words) on both the page and its cards: lightened or
/// darkened until it reads at 4.5:1 on each (7:1 with high contrast), Standard 3.1.0 §5.3 (Plenty Core 0.11.0).
/// Filled buttons keep the accent itself.
pub fn readable_text_accent(accent: u32, page: u32, card: u32, high_contrast: bool) -> u32 {
    let needed = if high_contrast { 7.0 } else { 4.5 };
    let towards = if luminance(page) > 0.5 {
        BLACK_C
    } else {
        WHITE
    };
    let mut c = accent & 0xFFFFFF;
    let mut step = 0;
    while (contrast(c, page) < needed || contrast(c, card) < needed) && step < 30 {
        c = mix(c, towards, 0.06);
        step += 1;
    }
    c
}

/// The accent's shade for accent words and icons on `behind` (a dark card or bar), lightened (or darkened) until it
/// reads at 4.5:1, as body text must; the accent itself stays for fills. Since 0.11.0 every app's text accent does
/// this ([`readable_text_accent`]); this stays for one colour behind.
///
/// ```
/// use plenty_ui::theme::{contrast, accent_text_shade};
/// let shade = accent_text_shade(0x0B6E4F, 0x000000);
/// assert!(contrast(shade, 0x000000) >= 4.5);
/// assert!(contrast(accent_text_shade(0x0B6E4F, 0x1C1C1E), 0x1C1C1E) >= 4.5);
/// ```
pub fn accent_text_shade(accent: u32, behind: u32) -> u32 {
    let towards = if luminance(behind) > 0.5 {
        BLACK_C
    } else {
        WHITE
    };
    let mut c = accent & 0xFFFFFF;
    let mut step = 0;
    while contrast(c, behind) < 4.5 && step < 40 {
        c = mix(c, towards, 0.05);
        step += 1;
    }
    c
}

/// Softer words in `text`'s colour, faded toward `behind` as far as they can while still reading at `needed`:1.
pub fn readable_hint(text: u32, behind: u32, needed: f64, softest: f32) -> u32 {
    let mut amount = softest;
    while amount > 0.0 {
        let c = mix(text, behind, amount);
        if contrast(c, behind) >= needed {
            return c;
        }
        amount -= 0.05;
    }
    if contrast(text, behind) >= needed {
        text
    } else {
        on_colour(behind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_for_each_choice() {
        // new installs: the device's own (Plenty Core 0.35.0, the Standard 5.0.1 §0c point 19): true black on a dark
        // phone, light on a light one
        assert_eq!(Theme::from(&Choices::default(), true).page, BLACK_C);
        assert_eq!(Theme::from(&Choices::default(), false).page, LIGHT_PAGE);
        // Follow phone, carried over from a Kotlin app, still follows the phone
        let c = Choices {
            theme_mode: FOLLOW_PHONE,
            ..Choices::default()
        };
        assert_eq!(Theme::from(&c, true).page, BLACK_C);
        assert_eq!(Theme::from(&c, false).page, LIGHT_PAGE);
        let no_black = Choices {
            true_black: false,
            ..c.clone()
        };
        assert_eq!(Theme::from(&no_black, true).page, DARK_PAGE);
        let simple_light = Choices {
            style: 1,
            ..c.clone()
        };
        assert_eq!(Theme::from(&simple_light, false).page, WHITE);
        let simple_dark_no_band = Choices {
            style: 1,
            band: false,
            ..c.clone()
        };
        assert_eq!(Theme::from(&simple_dark_no_band, true).bar, BLACK_C);
        assert_eq!(
            Theme::from(
                &Choices {
                    theme_mode: BLACK,
                    ..Choices::default()
                },
                false
            )
            .page,
            BLACK_C
        );
    }

    /// Every family app's own bar colour (the Standard 5.0.1 §3), with plain white words (DES-06).
    const APP_BARS: &[(u32, &str)] = &[
        (0x13233F, "Talk"),
        (0x0E4A4A, "Phone"),
        (0x1E4FB3, "Messages"),
        (0xC0265E, "Contacts"),
        (0x2E2A6B, "Calendar"),
        (0x3D1F5C, "Notes"),
        (0x2A2823, "To Do"),
        (0x6E1F33, "Budget"),
        (0x3B4A57, "Clock"),
        (0xB3471D, "Calculator"),
        (0x8C1D2C, "Voice Recorder"),
        (0x5C3A21, "Wallet"),
        (0x8A5A14, "Files"),
        (0x1D4ED8, "Music"),
        (0x2E4A2A, "Recipes"),
        (0x1D5FA6, "Weather"),
        (0xA9481F, "Warranty"),
        (0x2A2F36, "Gallery"),
        (0x2D6A45, "Plants"),
        (0x000000, "Camera"),
        (0x0F766E, "Bookmarks"),
        (0x5E35B1, "Code Scanner"),
        (0xC2452D, "Find"),
        (0x2F4A5E, "News"),
        (0x0F7A6C, "Health"),
        (0x0F1F3A, "Plenty Connect"),
        (0xB95B3F, "Little Joey"),
        (0x164E7A, "Refuel"),
        (0x0B6E99, "Mail"),
        (0x37653F, "Maps"),
        (0x0B5C7A, "Browser"),
        (0x1B3278, "Watch"),
    ];

    #[test]
    fn white_reads_on_every_app_bar_in_every_theme() {
        for (bar, name) in APP_BARS {
            for mode in [LIGHT, DARK, BLACK] {
                for high_contrast in [false, true] {
                    let c = Choices {
                        theme_mode: mode,
                        high_contrast,
                        ..Choices::default()
                    };
                    let t = Theme::for_app(&c, true, *bar, FAMILY_ACCENT);
                    assert_eq!(t.on_bar, WHITE, "{name}");
                    assert_eq!(t.bar, *bar, "{name}'s own colour is kept");
                    assert!(contrast(t.on_bar, t.bar) >= 4.5, "white on {name}");
                }
            }
        }
        // a light bar the person picks is darkened until white reads
        let c = Choices {
            bar: Some(0xFFE08A),
            ..Choices::default()
        };
        let t = Theme::from(&c, true);
        assert_eq!(t.on_bar, WHITE);
        assert!(contrast(WHITE, t.bar) >= 4.5);
    }

    #[test]
    fn hints_read_on_every_surface_of_every_theme() {
        let (black, dark, light) = (
            Theme::from(&Choices::default(), true),
            Theme::from(
                &Choices {
                    theme_mode: DARK,
                    true_black: false,
                    ..Choices::default()
                },
                true,
            ),
            Theme::from(
                &Choices {
                    theme_mode: LIGHT,
                    ..Choices::default()
                },
                false,
            ),
        );
        assert_eq!(black.hint(), 0x9A9C9F);
        assert_eq!(dark.hint(), 0xA0A2A5);
        assert_eq!(light.hint(), 0x5D687C);
        for mode in [LIGHT, DARK, BLACK, FOLLOW_PHONE] {
            for (high_contrast, true_black, style) in [
                (false, true, 0),
                (false, false, 0),
                (true, false, 0),
                (true, true, 0),
                (false, false, 1),
            ] {
                for phone_dark in [true, false] {
                    let c = Choices {
                        theme_mode: mode,
                        high_contrast,
                        true_black,
                        style,
                        ..Choices::default()
                    };
                    let t = Theme::from(&c, phone_dark);
                    let h = t.hint();
                    for behind in [
                        t.page,
                        card_on(t.page, t.dark),
                        raised_on(t.page, t.dark),
                        field_on(t.page, t.dark),
                    ] {
                        assert!(
                            contrast(h, behind) >= 4.5,
                            "{h:06x} on {behind:06x} ({c:?})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_offered_colour_reads() {
        for (bar, name) in BAR_COLOURS {
            assert!(contrast(WHITE, *bar) >= 4.5, "white on {name}");
        }
        for (accent, name) in ACCENT_COLOURS {
            for page in [LIGHT_PAGE, DARK_PAGE, BLACK_C, WHITE] {
                assert!(
                    contrast(readable_accent(*accent, page, false), page) >= 3.0,
                    "{name} on {page:06x}"
                );
                assert!(
                    contrast(readable_accent(*accent, page, true), page) >= 4.5,
                    "{name} high contrast on {page:06x}"
                );
            }
            assert!(
                contrast(on_colour(*accent), *accent) >= 4.5,
                "text on {name}"
            );
        }
        let t = Theme::from(&Choices::default(), false);
        assert!(contrast(t.hint_on(0xFFFFFF), 0xFFFFFF) >= 4.5);
    }

    #[test]
    fn accent_text_reads_at_four_and_a_half_on_page_and_card() {
        // Files' green and Plants' terracotta failed 4.5:1 as text on true black (their handovers)
        for accent in [0x1E6B47, 0xB04F2C, 0x2F5D50, 0x6E1F33] {
            for (page, dark) in [(BLACK_C, true), (DARK_PAGE, true), (LIGHT_PAGE, false)] {
                let card = card_on(page, dark);
                let t = readable_text_accent(accent, page, card, false);
                assert!(contrast(t, page) >= 4.5, "{accent:06x} on {page:06x}");
                assert!(contrast(t, card) >= 4.5, "{accent:06x} on card {card:06x}");
            }
        }
        let t = Theme::for_app(&Choices::default(), true, 0x8A5A14, 0x1E6B47);
        assert!(contrast(t.text_accent, t.page) >= 4.5);
        assert_eq!(t.accent, 0x1E6B47, "the filled buttons keep the accent");
    }

    #[test]
    fn a_second_buttons_words_read_on_the_field() {
        // the tonal Cancel's words (Plenty Core 0.34.8): the text accent made readable on the field colour too
        for accent in [FAMILY_ACCENT, 0x17A35B, 0xFFD166, 0x0B6E4F, 0xE3B341] {
            for (page, dark) in [(BLACK_C, true), (DARK_PAGE, true), (LIGHT_PAGE, false)] {
                let card = card_on(page, dark);
                let field = field_on(page, dark);
                let t = readable_text_accent(accent, page, card, false);
                let on_field = readable_text_accent(t, field, field, false);
                assert!(
                    contrast(on_field, field) >= 4.5,
                    "{accent:06x} on field {field:06x}"
                );
                assert_ne!(raised_on(page, dark), field);
            }
        }
    }

    #[test]
    fn the_info_blue_reads_on_every_surface() {
        for (page, dark) in [(BLACK_C, true), (DARK_PAGE, true), (LIGHT_PAGE, false)] {
            let blue = info_on(dark);
            for behind in [page, card_on(page, dark), raised_on(page, dark)] {
                assert!(contrast(blue, behind) >= 4.5, "{blue:06x} on {behind:06x}");
            }
        }
        // the information card is the plain card whatever the app's accent (a 16% accent tint took it to 3.86 with
        // Connect's green on Light, 3.98 with Phone's yellow on Dark)
        for mode in [LIGHT, DARK, BLACK] {
            let c = Choices {
                theme_mode: mode,
                ..Choices::default()
            };
            for (accent, name) in ACCENT_COLOURS {
                let t = Theme::for_app(&c, false, FAMILY_BAR, *accent);
                let info_card = card_on(t.page, t.dark);
                assert!(
                    contrast(info_on(t.dark), info_card) >= 4.5,
                    "the ⓘ on {name}'s information card, theme {mode}"
                );
            }
        }
    }

    #[test]
    fn gold_becomes_readable_on_light_pages() {
        let gold = 0xE3B341;
        assert!(contrast(gold, LIGHT_PAGE) < 3.0);
        assert!(contrast(readable_accent(gold, LIGHT_PAGE, false), LIGHT_PAGE) >= 3.0);
    }

    #[test]
    fn the_select_bar_reads_on_every_app_colour() {
        // the select bar is the app's own bar (SelectBar draws PlentyTheme.bar, never a lighter tint of it), so its
        // count and actions are plain white at 4.5:1 for every app colour, the Standard 5.0.2 table's newer apps
        // included (a tinted select bar in two designs gave white 3.4 to 3.6:1 on Tools' olive and Launcher's grey)
        let apps = [
            (0x852F7A, 0x7CC8F8), // Docs
            (0x6E6A8F, 0xFFC46B), // Launcher
            (0x7C3AED, 0x7BE0C3), // Keyboard
            (0x6B6A1A, 0xF2E94E), // Tools
            (0x3E7A1E, 0xFFC857), // Pets
            (0x7A6A4F, 0xFF9A5C), // Garage
            (0x0B5C7A, 0xFF8F70), // Browser
            (0x1B3278, 0xF4B942), // Watch
            (0x5E35B1, 0x4DD0E1), // Scan
            (0xB95B3F, 0xF2A779), // Little Joey
            (0xF2C94C, 0x13233F), // a light made-up bar, darkened
        ];
        for (bar, accent) in apps {
            for dark in [true, false] {
                let t = Theme::for_app(&Choices::default(), dark, bar, accent);
                assert_eq!(
                    t.on_bar & 0xFFFFFF,
                    WHITE,
                    "{bar:06x}: words on the bar are plain white"
                );
                assert!(
                    contrast(WHITE, t.bar) >= 4.5,
                    "{bar:06x}: white on {:06x}",
                    t.bar
                );
            }
        }
    }
}
