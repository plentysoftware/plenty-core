//! Home-screen widgets in the new look (Plenty Core 0.35.2; N2 and T29, the redesign's pages 22, 30 and 81): one
//! widget piece for every app, in four styles. **Solid** is the theme's card; **Tinted** the chosen colour at a
//! chosen see-through; **Glass** a see-through card with a faint edge; **Clear** the words straight on the
//! wallpaper with a soft shadow. The colours are the app's, the theme's, matched to the wallpaper, or one colour;
//! corners round, soft or square; the size and what shows are the app's.
//!
//! The words always read (4.5:1, the Standard's contrast rule): [`draw`] picks light or dark words for the colour
//! the widget ends up on, and where the wallpaper behind isn't known it checks both a black and a white wallpaper.
//! When no words could read through that much see-through, it lets less through ([`Drawn::see_through`] is what it
//! used, never more than asked). Clear can only check a wallpaper whose colour it's told.
//!
//! The app keeps one [`Look`] per placed widget ([`Look::to_json`]); the settings page (`WidgetSettings` in Slint)
//! shows it with a live preview and Add to home screen, which the app answers by asking Android to pin the widget.
//!
//! ```
//! use plenty_ui::widget_look::{draw, Behind, Colours, Look, Style};
//! use plenty_ui::theme::contrast;
//! let behind = Behind::dark_theme(0x0F1F3A, 0x2FBF71);
//! let solid = draw(&Look::default(), &behind);
//! assert_eq!(solid.fill, 0x0F1F3A); // Solid, in the app's colours
//! assert_eq!(solid.see_through, 0);
//! assert!(contrast(solid.words, solid.fill) >= 4.5);
//! let glass = Look { style: Style::Glass, see_through: 60, colours: Colours::Theme, ..Look::default() };
//! let shown = draw(&glass, &behind);
//! assert!(shown.see_through <= 60);
//! assert!(shown.worst_contrast() >= 4.5);
//! assert_eq!(Look::from_json(&glass.to_json()), glass);
//! ```

use serde_json::{json, Value};

use crate::theme::{contrast, mix, softest_readable};
use crate::words::{fill, word};

/// The four styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    /// The theme's card, nothing showing through.
    #[default]
    Solid,
    /// The chosen colour, with the wallpaper showing through by [`Look::see_through`].
    Tinted,
    /// A see-through card with a faint light edge.
    Glass,
    /// No background: the words straight on the wallpaper, with a soft shadow.
    Clear,
}

impl Style {
    /// Every style, in the order the settings page shows them.
    pub const ALL: [Style; 4] = [Style::Solid, Style::Tinted, Style::Glass, Style::Clear];

    /// Its place in [`Style::ALL`].
    pub fn index(self) -> usize {
        match self {
            Style::Solid => 0,
            Style::Tinted => 1,
            Style::Glass => 2,
            Style::Clear => 3,
        }
    }

    /// The style at `i` in [`Style::ALL`] (Solid for anything else).
    pub fn at(i: usize) -> Style {
        Style::ALL.get(i).copied().unwrap_or_default()
    }

    /// Its name on the settings page.
    pub fn name(self) -> String {
        word(match self {
            Style::Solid => "plenty_core_widget_solid",
            Style::Tinted => "plenty_core_widget_tinted",
            Style::Glass => "plenty_core_widget_glass",
            Style::Clear => "plenty_core_widget_clear",
        })
        .to_string()
    }

    /// Whether the see-through slider means anything for it.
    pub fn sees_through(self) -> bool {
        matches!(self, Style::Tinted | Style::Glass)
    }

    fn key(self) -> &'static str {
        match self {
            Style::Solid => "solid",
            Style::Tinted => "tinted",
            Style::Glass => "glass",
            Style::Clear => "clear",
        }
    }
}

/// Where the widget's colour comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Colours {
    /// The app's own colour (its top bar).
    #[default]
    App,
    /// The theme's card.
    Theme,
    /// Matched to the wallpaper (the theme's card while the wallpaper's colour isn't known).
    Wallpaper,
    /// One colour, 0xRRGGBB.
    One(u32),
}

impl Colours {
    /// Its words on the settings page ("Talk's colours"); `app` is the app's short name.
    pub fn name(self, app: &str) -> String {
        match self {
            Colours::App => fill("plenty_core_widget_colours_app", &[app]),
            Colours::Theme => word("plenty_core_widget_colours_theme").to_string(),
            Colours::Wallpaper => word("plenty_core_widget_colours_wallpaper").to_string(),
            Colours::One(_) => word("plenty_core_widget_colours_one").to_string(),
        }
    }
}

/// How round the corners are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corners {
    /// Round (28).
    #[default]
    Round,
    /// Soft (16).
    Soft,
    /// Square (6).
    Square,
}

impl Corners {
    /// Every choice, in the order the page offers them.
    pub const ALL: [Corners; 3] = [Corners::Round, Corners::Soft, Corners::Square];

    /// The corner's radius in the screen's points.
    pub fn radius(self) -> f32 {
        match self {
            Corners::Round => 28.0,
            Corners::Soft => 16.0,
            Corners::Square => 6.0,
        }
    }

    /// Its name on the settings page.
    pub fn name(self) -> String {
        word(match self {
            Corners::Round => "plenty_core_widget_corners_round",
            Corners::Soft => "plenty_core_widget_corners_soft",
            Corners::Square => "plenty_core_widget_corners_square",
        })
        .to_string()
    }

    fn key(self) -> &'static str {
        match self {
            Corners::Round => "round",
            Corners::Soft => "soft",
            Corners::Square => "square",
        }
    }
}

/// The most see-through a widget can be, in percent: past it, words on a busy wallpaper can't be made to read.
pub const MOST_SEE_THROUGH: u8 = 80;

/// One placed widget's look, as the person set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// The style.
    pub style: Style,
    /// How much of the wallpaper shows through, 0 to [`MOST_SEE_THROUGH`] percent (Tinted and Glass).
    pub see_through: u8,
    /// Where the colour comes from.
    pub colours: Colours,
    /// The corners.
    pub corners: Corners,
    /// Whether names show under pictures (favourite people) or other labels the app offers.
    pub names: bool,
}

impl Default for Look {
    /// Solid in the app's colours, round, with names: what a widget looks like before anyone changes it.
    fn default() -> Look {
        Look {
            style: Style::Solid,
            see_through: 40,
            colours: Colours::App,
            corners: Corners::Round,
            names: true,
        }
    }
}

impl Look {
    /// As kept in the app's settings for one widget (colours as "#RRGGBB").
    pub fn to_json(&self) -> Value {
        let (colours, one) = match self.colours {
            Colours::App => ("app", Value::Null),
            Colours::Theme => ("theme", Value::Null),
            Colours::Wallpaper => ("wallpaper", Value::Null),
            Colours::One(c) => ("one", json!(format!("#{:06X}", c & 0xFF_FFFF))),
        };
        json!({
            "style": self.style.key(),
            "see_through": self.see_through,
            "colours": colours,
            "colour": one,
            "corners": self.corners.key(),
            "names": self.names,
        })
    }

    /// From [`Look::to_json`]; anything missing or broken is the default's.
    pub fn from_json(v: &Value) -> Look {
        let d = Look::default();
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        let style = Style::ALL
            .into_iter()
            .find(|s| s.key() == text("style"))
            .unwrap_or(d.style);
        let corners = Corners::ALL
            .into_iter()
            .find(|c| c.key() == text("corners"))
            .unwrap_or(d.corners);
        let one = v
            .get("colour")
            .and_then(Value::as_str)
            .and_then(|s| s.strip_prefix('#'))
            .filter(|s| s.len() == 6)
            .and_then(|s| u32::from_str_radix(s, 16).ok());
        let colours = match (text("colours"), one) {
            ("theme", _) => Colours::Theme,
            ("wallpaper", _) => Colours::Wallpaper,
            ("one", Some(c)) => Colours::One(c),
            _ => d.colours,
        };
        let see_through = v
            .get("see_through")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .map_or(d.see_through, |n| n.min(MOST_SEE_THROUGH));
        Look {
            style,
            see_through,
            colours,
            corners,
            names: v.get("names").and_then(Value::as_bool).unwrap_or(d.names),
        }
    }

    /// The see-through as the settings page says it ("40%").
    pub fn see_through_words(&self) -> String {
        format!("{}%", self.see_through.min(MOST_SEE_THROUGH))
    }

    /// What a screen reader hears for the live preview ("Favourites widget preview: Glass, 40% see-through, Talk's
    /// colours, round corners").
    pub fn spoken(&self, widget: &str, app: &str) -> String {
        let mut parts = vec![self.style.name()];
        if self.style.sees_through() {
            parts.push(fill(
                "plenty_core_widget_see_through_spoken",
                &[&self.see_through_words()],
            ));
        }
        if self.style != Style::Clear {
            parts.push(self.colours.name(app));
        }
        parts.push(fill(
            "plenty_core_widget_corners_spoken",
            &[&self.corners.name().to_lowercase()],
        ));
        fill(
            "plenty_core_widget_preview_spoken",
            &[widget, &parts.join(", ")],
        )
    }
}

/// What a widget sits on and the theme it takes its colours from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Behind {
    /// The theme's card.
    pub card: u32,
    /// The app's colour (its top bar).
    pub bar: u32,
    /// The theme's words.
    pub text: u32,
    /// The accent.
    pub accent: u32,
    /// The wallpaper's main colour, when Android says it (WallpaperColors), else None.
    pub wallpaper: Option<u32>,
}

impl Behind {
    /// True black's card and words with the app's colour and accent, the wallpaper not known.
    pub fn dark_theme(bar: u32, accent: u32) -> Behind {
        Behind {
            card: 0x1C1C1E,
            bar,
            text: 0xF2F5F9,
            accent,
            wallpaper: None,
        }
    }

    /// Light's card and words with the app's colour and accent, the wallpaper not known.
    pub fn light_theme(bar: u32, accent: u32) -> Behind {
        Behind {
            card: 0xFFFFFF,
            bar,
            text: 0x13233F,
            accent,
            wallpaper: None,
        }
    }
}

/// How a widget is drawn: its fill and how much of it covers the wallpaper, its words, the line under them, the
/// accent for its marks, its edge, its shadow and its corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    /// The fill, 0xRRGGBB.
    pub fill: u32,
    /// How much the fill covers, 0 (Clear) to 1 (Solid).
    pub cover: f32,
    /// The see-through used, in percent (at most what was asked).
    pub see_through: u8,
    /// The words.
    pub words: u32,
    /// The quieter words (a time, a line under a name), still 4.5:1.
    pub quiet: u32,
    /// Marks in the accent (a badge), 3:1 at least on the fill.
    pub accent: u32,
    /// The faint edge (Glass), or None.
    pub edge: Option<u32>,
    /// A soft shadow under the words (Clear).
    pub shadow: bool,
    /// The corner radius, in the screen's points.
    pub corner: f32,
    /// The colours the words were checked on: the fill over each wallpaper it may sit on.
    pub checked_on: [u32; 2],
}

impl Drawn {
    /// The words' lowest contrast on the colours it was checked on.
    pub fn worst_contrast(&self) -> f64 {
        self.checked_on
            .iter()
            .map(|&c| contrast(self.words, c))
            .fold(f64::MAX, f64::min)
    }
}

const LIGHT: u32 = 0xFFFFFF;
const DARK: u32 = 0x10151C;

/// The colour seen where `fill` covers `cover` of `under`.
fn over(fill: u32, cover: f32, under: u32) -> u32 {
    mix(under, fill, cover.clamp(0.0, 1.0))
}

/// The words that read best on every colour in `on`, and their lowest contrast there.
fn best_words(on: &[u32; 2], prefer: u32) -> (u32, f64) {
    let worst = |w: u32| on.iter().map(|&c| contrast(w, c)).fold(f64::MAX, f64::min);
    let mut best = (prefer, worst(prefer));
    for w in [LIGHT, DARK] {
        let s = worst(w);
        if s > best.1 + 0.01 && best.1 < 4.5 {
            best = (w, s);
        }
    }
    best
}

/// The widget's colours for `look` on `behind`.
pub fn draw(look: &Look, behind: &Behind) -> Drawn {
    let fill = match look.colours {
        Colours::App => behind.bar,
        Colours::Theme => behind.card,
        // matched to the wallpaper: its colour taken a third of the way to the theme's card
        Colours::Wallpaper => behind
            .wallpaper
            .map_or(behind.card, |w| mix(w, behind.card, 0.35)),
        Colours::One(c) => c,
    } & 0xFF_FFFF;
    let wallpapers = match behind.wallpaper {
        Some(w) => [w & 0xFF_FFFF, w & 0xFF_FFFF],
        None => [0x000000, 0xFFFFFF],
    };
    let corner = look.corners.radius();
    if look.style == Style::Clear {
        // words straight on the wallpaper: white with a shadow unless a light wallpaper is known
        let (words, _) = best_words(&wallpapers, LIGHT);
        let words = if behind.wallpaper.is_some() {
            words
        } else {
            LIGHT
        };
        return Drawn {
            fill,
            cover: 0.0,
            see_through: 100,
            words,
            quiet: words,
            accent: behind.accent & 0xFF_FFFF,
            edge: None,
            shadow: true,
            corner,
            checked_on: wallpapers,
        };
    }
    let asked = if look.style.sees_through() {
        look.see_through.min(MOST_SEE_THROUGH)
    } else {
        0
    };
    let prefer = if fill == behind.card {
        behind.text & 0xFF_FFFF
    } else {
        LIGHT
    };
    // let less through, 5 at a time, until the words read on every wallpaper it may sit on
    let mut see = asked;
    loop {
        let cover = 1.0 - f32::from(see) / 100.0;
        let [first, second] = wallpapers;
        let on = [over(fill, cover, first), over(fill, cover, second)];
        let (words, worst) = best_words(&on, prefer);
        if worst >= 4.5 || see == 0 {
            // the quieter words: as soft as still reads on the harder of the two
            let [a, b] = on;
            let harder = if contrast(words, a) <= contrast(words, b) {
                a
            } else {
                b
            };
            let mut quiet = softest_readable(words, harder, 4.5);
            if on.iter().any(|&c| contrast(quiet, c) < 4.5) {
                quiet = words;
            }
            let mut accent = behind.accent & 0xFF_FFFF;
            if on.iter().any(|&c| contrast(accent, c) < 3.0) {
                accent = words;
            }
            return Drawn {
                fill,
                cover,
                see_through: see,
                words,
                quiet,
                accent,
                edge: (look.style == Style::Glass).then(|| mix(fill, 0xFFFFFF, 0.25)),
                shadow: false,
                corner,
                checked_on: on,
            };
        }
        see = see.saturating_sub(5);
    }
}

/// The words on a widget's settings page (`WidgetSettings`'s labels), in the phone's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    /// "Style".
    pub style: String,
    /// "See-through".
    pub see_through: String,
    /// "Colours".
    pub colours: String,
    /// "Size and layout".
    pub size: String,
    /// "Corners".
    pub corners: String,
    /// "Add to home screen".
    pub add: String,
    /// The line under Style when Clear is chosen: "Clear works best on a plain wallpaper."
    pub clear_line: String,
}

/// The settings page's words.
pub fn labels() -> Labels {
    let w = |k: &str| word(k).to_string();
    Labels {
        style: w("plenty_core_widget_style_label"),
        see_through: w("plenty_core_widget_see_through"),
        colours: w("plenty_core_widget_colours"),
        size: w("plenty_core_widget_size"),
        corners: w("plenty_core_widget_corners"),
        add: w("plenty_core_widget_add"),
        clear_line: w("plenty_core_widget_clear_line"),
    }
}

/// The line under Style for `style`: Clear's advice, else nothing.
pub fn style_line(style: Style) -> String {
    if style == Style::Clear {
        labels().clear_line
    } else {
        String::new()
    }
}

/// A widget's size in cells across and down ("4 × 1").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Cells across.
    pub across: u8,
    /// Cells down.
    pub down: u8,
}

impl Size {
    /// "4 × 1".
    pub fn words(&self) -> String {
        format!("{} × {}", self.across, self.down)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn themes() -> Vec<Behind> {
        let mut out = Vec::new();
        for (bar, accent) in [
            (0x0F1F3A, 0x2FBF71),
            (0xF2C94C, 0x0B6E4F),
            (0x6A1B9A, 0xF2994A),
        ] {
            out.push(Behind::dark_theme(bar, accent));
            out.push(Behind::light_theme(bar, accent));
        }
        out
    }

    #[test]
    fn words_read_in_every_style_and_colour() {
        for behind in themes() {
            for style in [Style::Solid, Style::Tinted, Style::Glass] {
                for colours in [
                    Colours::App,
                    Colours::Theme,
                    Colours::Wallpaper,
                    Colours::One(0xFFD54F),
                    Colours::One(0x202020),
                ] {
                    for see_through in [0, 20, 40, 60, 80] {
                        let look = Look {
                            style,
                            see_through,
                            colours,
                            ..Look::default()
                        };
                        let d = draw(&look, &behind);
                        assert!(
                            d.worst_contrast() >= 4.5,
                            "{look:?} on {behind:?}: {}",
                            d.worst_contrast()
                        );
                        for on in d.checked_on {
                            assert!(contrast(d.quiet, on) >= 4.5, "{look:?}");
                            assert!(contrast(d.accent, on) >= 3.0, "{look:?}");
                        }
                        assert!(d.see_through <= see_through.min(MOST_SEE_THROUGH));
                    }
                }
            }
        }
    }

    #[test]
    fn solid_never_shows_through_and_glass_has_an_edge() {
        let behind = Behind::dark_theme(0x0F1F3A, 0x2FBF71);
        let solid = draw(
            &Look {
                see_through: 80,
                ..Look::default()
            },
            &behind,
        );
        assert_eq!((solid.cover, solid.see_through, solid.edge), (1.0, 0, None));
        assert_eq!(solid.fill, 0x0F1F3A, "Solid in the app's colours");
        let glass = draw(
            &Look {
                style: Style::Glass,
                ..Look::default()
            },
            &behind,
        );
        assert!(glass.edge.is_some());
        assert!(glass.cover < 1.0);
    }

    #[test]
    fn too_see_through_lets_less_through() {
        // a pale yellow at 80% over an unknown wallpaper: no words could read over both black and white
        let behind = Behind::light_theme(0xF2C94C, 0x0B6E4F);
        let look = Look {
            style: Style::Tinted,
            see_through: 80,
            colours: Colours::One(0xFFF59D),
            ..Look::default()
        };
        let d = draw(&look, &behind);
        assert!(d.see_through < 80, "{}", d.see_through);
        assert!(d.worst_contrast() >= 4.5);
        // with a known light wallpaper the same look can stay see-through
        let known = Behind {
            wallpaper: Some(0xF5F0E6),
            ..behind
        };
        assert_eq!(draw(&look, &known).see_through, 80);
    }

    #[test]
    fn clear_is_words_on_the_wallpaper() {
        let behind = Behind::dark_theme(0x0F1F3A, 0x2FBF71);
        let look = Look {
            style: Style::Clear,
            ..Look::default()
        };
        let d = draw(&look, &behind);
        assert_eq!((d.cover, d.words, d.shadow), (0.0, 0xFFFFFF, true));
        let pale = Behind {
            wallpaper: Some(0xF4F1EA),
            ..behind
        };
        let d = draw(&look, &pale);
        assert!(contrast(d.words, 0xF4F1EA) >= 4.5);
    }

    #[test]
    fn kept_and_read_back() {
        for look in [
            Look::default(),
            Look {
                style: Style::Clear,
                see_through: 0,
                colours: Colours::One(0x12AB34),
                corners: Corners::Square,
                names: false,
            },
            Look {
                style: Style::Tinted,
                see_through: 75,
                colours: Colours::Wallpaper,
                corners: Corners::Soft,
                names: true,
            },
        ] {
            assert_eq!(Look::from_json(&look.to_json()), look);
        }
        assert_eq!(Look::from_json(&json!({"style": "nope"})), Look::default());
        assert_eq!(
            Look::from_json(&json!({"see_through": 300})).see_through,
            40,
            "out of range is the default"
        );
        assert_eq!(
            Look::from_json(&json!({"see_through": 95})).see_through,
            MOST_SEE_THROUGH
        );
        assert_eq!(
            Look::from_json(&json!({"colours": "one"})).colours,
            Colours::App,
            "one colour with no colour is the app's"
        );
    }

    #[test]
    fn the_page_words() {
        let names: Vec<String> = Style::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(names, ["Solid", "Tinted", "Glass", "Clear"]);
        assert_eq!(Colours::App.name("Talk"), "Talk's colours");
        assert_eq!(Corners::Round.name(), "Round");
        assert_eq!(Size { across: 4, down: 1 }.words(), "4 × 1");
        let l = labels();
        assert_eq!(l.style, "Style");
        assert_eq!(l.size, "Size and layout");
        assert_eq!(l.add, "Add to home screen");
        assert_eq!(style_line(Style::Solid), "");
        assert_eq!(
            style_line(Style::Clear),
            "Clear works best on a plain wallpaper."
        );
        let look = Look {
            style: Style::Glass,
            ..Look::default()
        };
        assert_eq!(
            look.spoken("Favourites", "Talk"),
            "Favourites widget preview: Glass, 40% see-through, Talk's colours, round corners"
        );
        assert_eq!(Style::at(9), Style::Solid);
        assert_eq!(Style::at(2).index(), 2);
    }
}
