//! The shared Settings, identical in every app (the Standard's §8; the Kotlin `SharedPages`, `PlentyMainOrder` and
//! `SettingsModel`). Pages are plain data, built afresh from the person's choices each time they're shown, with the
//! Kotlin words and the same settings keys, so a rewritten app's settings carry straight over.

use crate::region::{self, Region};
use crate::theme::{Choices, ACCENT_COLOURS, BAR_COLOURS, HA_BLUE};
use crate::words::{fill, word};

/// A setting's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// On or off.
    Bool(bool),
    /// A whole number (a choice, a colour, a time in ms).
    Int(i64),
    /// Text (a region choice).
    Text(String),
}

/// One row on a settings page. Fields: `title` (the row's words), `info` (shown when its ⓘ is tapped), `key` (the
/// settings key it reads and writes, the Kotlin apps' own), `summary` (a line under a switch), `options` and `chosen`
/// (a choice's values and words, and the one in use), `id` (what a tapped action does), `value` (shown on the
/// right), `danger` (red words), `icon`, `palette`.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum Row {
    /// Opens another page; `summary` is a line under the title ("Admin · 2 devices"), None for none.
    Page {
        title: String,
        icon: &'static str,
        page: String,
        summary: Option<String>,
    },
    /// On or off.
    Toggle {
        title: String,
        info: Option<String>,
        key: &'static str,
        on: bool,
        summary: Option<String>,
    },
    /// One of a few choices.
    Choice {
        title: String,
        info: Option<String>,
        key: &'static str,
        options: Vec<(Value, String)>,
        chosen: Value,
    },
    /// Does something when tapped; `value` shown on the right.
    Action {
        title: String,
        info: Option<String>,
        id: &'static str,
        value: Option<String>,
        danger: bool,
        icon: Option<&'static str>,
    },
    /// A colour from a palette or the colour wheel.
    Colour {
        title: String,
        info: Option<String>,
        key: &'static str,
        palette: Vec<u32>,
        chosen: u32,
    },
    /// Just words.
    Note { text: String },
    /// The small picture of the app in the chosen colours.
    Preview,
    /// The Plenty Connect status card: a headline (in the accent when all's well, red when there's a problem),
    /// lines under it, and the problem or what it's waiting for.
    Status {
        headline: String,
        lines: Vec<String>,
        problem: Option<String>,
        ok: bool,
    },
    /// An address: its label above, the whole address below it.
    Address { label: String, value: String },
    /// A value that can't be changed here, shown on the right where a switch would be ("Always on": Clock's Alarms
    /// and timers ringing, which alarms ring through; Clock handover §8.11). `info` says why, under its ⓘ. Made by
    /// [always_on] for the usual words.
    Fixed {
        title: String,
        info: Option<String>,
        value: String,
    },
    /// Another row with a short line under it (Permissions' "So alarms ring on the minute" under Alarms and
    /// reminders; Clock handover §8.12). Made by [Row::lined]; [Row::base] gives the row inside.
    Lined { line: String, row: Box<Row> },
}

impl Row {
    /// The words a search looks at.
    pub fn title(&self) -> &str {
        match self {
            Row::Page { title, .. }
            | Row::Toggle { title, .. }
            | Row::Choice { title, .. }
            | Row::Action { title, .. }
            | Row::Colour { title, .. } => title,
            Row::Note { text } => text,
            Row::Status { headline, .. } => headline,
            Row::Address { label, .. } => label,
            Row::Fixed { title, .. } => title,
            Row::Lined { row, .. } => row.title(),
            Row::Preview => "",
        }
    }

    /// The row with a short line under it, in the quiet colour (a reason, a summary). A switch's own summary is
    /// replaced by the line.
    ///
    /// ```
    /// use plenty_ui::settings::{Kind, Row};
    /// let r = Row::Action { title: "Battery".into(), info: None, id: "battery", value: Some("Allowed".into()),
    ///     danger: false, icon: None }.lined("So battery saving never holds an alarm back");
    /// assert!(matches!(r.base(), Row::Action { id: "battery", .. }));
    /// let shown = r.shown_row();
    /// assert_eq!((shown.kind, shown.line.as_str()), (Kind::Action, "So battery saving never holds an alarm back"));
    /// ```
    pub fn lined(self, line: &str) -> Row {
        Row::Lined {
            line: line.to_string(),
            row: Box::new(self.base().clone()),
        }
    }

    /// The row itself, without a line [Row::lined] put under it: what a tap or a switch acts on.
    pub fn base(&self) -> &Row {
        match self {
            Row::Lined { row, .. } => row.base(),
            other => other,
        }
    }

    /// Its ⓘ words, if it has any.
    pub fn info(&self) -> Option<&str> {
        info_of(self)
    }

    /// For a switch under the Plenty Connect page's "What this app sends": the kind of record it's for (as given in
    /// [Connect::kinds]), so the app turns that kind on or off when it's toggled. None for any other row.
    ///
    /// ```
    /// use plenty_ui::settings::Row;
    /// let r = Row::Toggle { title: "Alarms".into(), info: Some("kind:alarm".into()), key: "plenty_connect_sends",
    ///     on: true, summary: None };
    /// assert_eq!(r.sends_kind(), Some("alarm"));
    /// ```
    pub fn sends_kind(&self) -> Option<&str> {
        match self.base() {
            Row::Toggle {
                key: "plenty_connect_sends",
                info: Some(i),
                ..
            } => i.strip_prefix("kind:"),
            _ => None,
        }
    }

    /// The value shown on the right of a choice (its chosen option's words).
    pub fn shown(&self) -> Option<&str> {
        match self {
            Row::Choice {
                options, chosen, ..
            } => options
                .iter()
                .find(|(v, _)| v == chosen)
                .map(|(_, w)| w.as_str()),
            Row::Action { value, .. } => value.as_deref(),
            Row::Fixed { value, .. } => Some(value),
            Row::Lined { row, .. } => row.shown(),
            _ => None,
        }
    }
}

/// A setting that's always on and can't be turned off here, with why ("Alarms ring through this, so it can't be
/// turned off here."): shown with "Always on" where its switch would be (Clock handover §8.11, a "can't be turned
/// off here" kind on Settings › Notifications).
///
/// ```
/// use plenty_ui::settings::{always_on, Kind};
/// let r = always_on("Alarms and timers ringing", "Alarms ring through this, so it can't be turned off here.");
/// let s = r.shown_row();
/// assert_eq!((s.kind, s.value.as_str()), (Kind::Fixed, "Always on"));
/// assert_eq!(s.info, "Alarms ring through this, so it can't be turned off here.");
/// ```
pub fn always_on(title: &str, info: &str) -> Row {
    Row::Fixed {
        title: title.to_string(),
        info: Some(info.to_string()).filter(|i| !i.is_empty()),
        value: w("plenty_core_always_on"),
    }
}

/// A group of rows in one card, with a small label above it.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// The label, if any.
    pub label: Option<String>,
    /// The rows.
    pub rows: Vec<Row>,
}

/// A settings page: a header card (its name and what it's for), then cards of rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// What it's for, under the title in the header card.
    pub description: String,
    /// The sections.
    pub sections: Vec<Section>,
}

/// Page ids (the Kotlin ones).
pub mod ids {
    /// The main page.
    pub const MAIN: &str = "main";
    /// Plenty Connect.
    pub const CONNECT: &str = "plenty_connect";
    /// Other ways to sync.
    pub const OTHER_SYNC: &str = "plenty_other_sync";
    /// Your data.
    pub const YOUR_DATA: &str = "your_data";
    /// Backups.
    pub const BACKUPS: &str = "plenty_backups";
    /// Notifications.
    pub const NOTIFICATIONS: &str = "plenty_notifications";
    /// Permissions.
    pub const PERMISSIONS: &str = "plenty_permissions";
    /// Make it yours.
    pub const MAKE_IT_YOURS: &str = "make_it_yours";
    /// Accessibility.
    pub const ACCESSIBILITY: &str = "accessibility";
    /// Language and region.
    pub const LANGUAGE: &str = "language";
    /// Format.
    pub const FORMAT: &str = "plenty_format";
    /// Privacy and security.
    pub const PRIVACY: &str = "privacy";
    /// Advanced.
    pub const ADVANCED: &str = "advanced";
    /// About.
    pub const ABOUT: &str = "plenty_about";
}

/// What the app has, for its main page (the Kotlin `SharedPages.main`'s choices).
#[derive(Debug, Clone, Default)]
pub struct App {
    /// The app's name ("Plenty Notes").
    pub name: String,
    /// The app's words under Settings' title.
    pub description: String,
    /// Plenty Connect.
    pub connect: bool,
    /// Another way to sync is registered (phone to phone, a folder).
    pub other_sync: bool,
    /// Backups (its own page, or the shared one).
    pub backups: bool,
    /// The recycle bin.
    pub bin: bool,
    /// The app's own sections (rows that open its own pages).
    pub own: Vec<Section>,
    /// Notifications.
    pub notifications: bool,
    /// Permissions (false only for an app that asks for nothing).
    pub permissions: bool,
    /// Real advanced settings.
    pub advanced: bool,
    /// An in-app Help page (otherwise Help opens the help link).
    pub help_page: Option<String>,
    /// The app's version.
    pub version: String,
    /// Home Assistant is used (its colour shows in Make it yours).
    pub home_assistant: bool,
    /// The app's own widget rows (Add the widget, Add the Quick Settings tile, a shortcuts note), at the top of Make
    /// it yours under Widgets with Widget style. None: no Widgets section.
    pub widgets: Vec<Row>,
    /// The app has a bottom bar (Names under the tabs shows only then).
    pub bottom_bar: bool,
    /// What the app's export file offers, so Your data and Transfer between devices mention a password or Plenty
    /// Connect details only when it has them. By default both (every app before Plenty Refuel).
    pub export: Export,
}

/// What an app's export (Choose what to export, Transfer between devices) offers, for the words about it.
/// Plenty Refuel's file has neither a password nor Plenty Connect details (its Pixel check, 17 Dec 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Export {
    /// A password can be put on the file.
    pub password: bool,
    /// The file carries the Plenty Connect details (only said when the app has Plenty Connect too).
    pub connect: bool,
}

impl Default for Export {
    fn default() -> Self {
        Export {
            password: true,
            connect: true,
        }
    }
}

fn w(k: &str) -> String {
    word(k).to_string()
}

/// The header card's icon for a page opened from the main page (its row's icon), or "" when it isn't one of them.
/// [`crate::shared::Nav::header_icon`] uses it for pages reached by search. Plenty Core 0.11.0.
///
/// ```
/// use plenty_ui::settings::{icon_for_page, ids, App};
/// let app = App { name: "Plenty sample".into(), ..App::default() };
/// assert_eq!(icon_for_page(&app, ids::PRIVACY), "lock");
/// ```
pub fn icon_for_page(app: &App, id: &str) -> String {
    main(app)
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .find_map(|r| match r {
            Row::Page { icon, page, .. } if page == id => Some((*icon).to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Actions that open a screen of their own (shown with ›, as a page is): the Recycle bin, Help (its page or the help
/// link) and Send feedback (Plenty Core 0.34.1: the Standard's › on every row that opens something).
const OPENS_A_SCREEN: &[&str] = &["bin", "help", "feedback"];

fn page(title: &str, icon: &'static str, id: &str) -> Row {
    Row::Page {
        title: w(title),
        icon,
        page: id.into(),
        summary: None,
    }
}

fn action(title: &str, id: &'static str, icon: Option<&'static str>) -> Row {
    Row::Action {
        title: w(title),
        info: None,
        id,
        value: None,
        danger: false,
        icon,
    }
}

fn section(label: Option<&str>, rows: Vec<Row>) -> Section {
    Section {
        label: label.map(w),
        rows,
    }
}

/// The main page's parts, in the fixed order (the Kotlin `PlentyMainOrder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Plenty Connect, and Other ways to sync.
    Connect,
    /// Your data, Backups, Recycle bin.
    YourData,
    /// The app's own sections.
    App,
    /// Notifications.
    Notifications,
    /// Permissions.
    Permissions,
    /// Make it yours, Accessibility, Language and region, Format.
    Look,
    /// Privacy and security.
    Privacy,
    /// Advanced.
    Advanced,
    /// Help, Send feedback, About.
    Help,
}

/// The parts a main page shows, in order.
pub fn parts(app: &App) -> Vec<Part> {
    use Part::*;
    [
        Connect,
        YourData,
        App,
        Notifications,
        Permissions,
        Look,
        Privacy,
        Advanced,
        Help,
    ]
    .into_iter()
    .filter(|p| match p {
        Connect => app.connect || app.other_sync,
        App => !app.own.is_empty(),
        Notifications => app.notifications,
        Permissions => app.permissions,
        Advanced => app.advanced,
        _ => true,
    })
    .collect()
}

/// The main settings page, the same shape in every app.
pub fn main(app: &App) -> Page {
    let sections = parts(app)
        .into_iter()
        .flat_map(|p| match p {
            Part::Connect => {
                let mut rows = Vec::new();
                if app.connect {
                    rows.push(page("plenty_connect", "plenty-connect", ids::CONNECT));
                }
                if app.other_sync {
                    rows.push(page("plenty_other_sync", "sync", ids::OTHER_SYNC));
                }
                vec![section(None, rows)]
            }
            // an app that keeps nothing of its own (no backups, no recycle bin: Plenty Connect, the Kotlin
            // `moveData = false`) has no Your data
            Part::YourData if !app.backups && !app.bin => Vec::new(),
            Part::YourData => {
                let mut rows = vec![page("plenty_your_data", "data", ids::YOUR_DATA)];
                if app.backups {
                    rows.push(page("plenty_backups", "backup", ids::BACKUPS));
                }
                if app.bin {
                    rows.push(action("plenty_bin", "bin", Some("bin")));
                }
                vec![section(None, rows)]
            }
            Part::App => app.own.clone(),
            Part::Notifications => vec![section(
                None,
                vec![page(
                    "plenty_section_notifications",
                    "bell",
                    ids::NOTIFICATIONS,
                )],
            )],
            Part::Permissions => vec![section(
                None,
                vec![page(
                    "plenty_section_permissions",
                    "shield",
                    ids::PERMISSIONS,
                )],
            )],
            Part::Look => vec![section(
                Some("plenty_section_look"),
                vec![
                    page("plenty_make_it_yours", "palette", ids::MAKE_IT_YOURS),
                    page("plenty_accessibility", "accessibility", ids::ACCESSIBILITY),
                    page("plenty_language", "language", ids::LANGUAGE),
                    page("plenty_format", "format", ids::FORMAT),
                ],
            )],
            Part::Privacy => vec![section(
                None,
                vec![page("plenty_privacy", "lock", ids::PRIVACY)],
            )],
            Part::Advanced => vec![section(
                None,
                vec![page("plenty_advanced", "key", ids::ADVANCED)],
            )],
            Part::Help => {
                let help = match &app.help_page {
                    Some(p) => Row::Page {
                        title: w("plenty_help"),
                        icon: "help",
                        page: p.clone(),
                        summary: None,
                    },
                    None => action("plenty_help", "help", Some("help")),
                };
                vec![section(
                    Some("plenty_section_help"),
                    vec![
                        help,
                        action("plenty_send_feedback", "feedback", Some("feedback")),
                        page("plenty_about", "about", ids::ABOUT),
                        // 0.11.1 (Declan, 14 Dec): the website, so people can find the other Plenty apps
                        action(
                            "plenty_core_plenty_software",
                            crate::actions::PLENTY_SOFTWARE,
                            Some("plenty-software"),
                        ),
                    ],
                )]
            }
        })
        .filter(|s| !s.rows.is_empty())
        .collect();
    Page {
        id: ids::MAIN.into(),
        title: w("settings"),
        description: app.description.clone(),
        sections,
    }
}

fn toggle(title: &str, info: &str, key: &'static str, on: bool, summary: Option<&str>) -> Row {
    Row::Toggle {
        title: w(title),
        info: Some(w(info)),
        key,
        on,
        summary: summary.map(w),
    }
}

fn choice(
    title: &str,
    info: &str,
    key: &'static str,
    options: Vec<(Value, String)>,
    chosen: Value,
) -> Row {
    Row::Choice {
        title: w(title),
        info: Some(w(info)),
        key,
        options,
        chosen,
    }
}

/// Whether an app's Widgets rows offer a home-screen widget: any action row that isn't about the Quick Settings tile
/// (an id with `tile` in it). A tile's row and the shortcuts note alone have no widget, so no Widget style.
///
/// ```
/// use plenty_ui::settings::{has_home_widget, make};
/// let tile = make::action("Add the Quick Settings tile", None, "add_tile", None, false);
/// let note = make::note("Hold the Camera icon for Record video and Scan");
/// assert!(!has_home_widget(&[tile.clone(), note]));
/// assert!(has_home_widget(&[make::action("Add the widget", None, "add_widget", None, false), tile]));
/// ```
pub fn has_home_widget(rows: &[Row]) -> bool {
    rows.iter()
        .any(|r| matches!(r.base(), Row::Action { id, .. } if !id.contains("tile")))
}

/// Make it yours (the Standard 2.4.0 and the layout sheet): the preview; Widgets (the app's own rows and Widget style)
/// when it has any; Theme (Use device default, Light, Dark, True black); App colour,
/// Accent and Same colours in every Plenty app; then Style, Corners and Spacing (kept: a rewrite loses nothing), and
/// Names under the tabs in apps with a bottom bar.
pub fn make_it_yours(c: &Choices, app: &App, bar: u32, accent: u32) -> Page {
    make_it_yours_with(c, app, bar, accent, Vec::new())
}

/// [`make_it_yours`] with the app's own colour rows (Plenty Core branch `joey-core`: Little Joey's Colour ideas, a
/// choice of presets that each set the App colour and Accent), placed first in the colours group, where the Standard
/// puts "the app's own colours".
pub fn make_it_yours_with(
    c: &Choices,
    app: &App,
    bar: u32,
    accent: u32,
    own_colours: Vec<Row>,
) -> Page {
    let simple = c.style == 1;
    let mut sections = vec![section(None, vec![Row::Preview])];
    if !app.widgets.is_empty() {
        let mut rows = app.widgets.clone();
        // Widget style only for a home-screen widget: a Quick Settings tile and shortcuts alone (Plenty Camera)
        // show the Widgets section without it (Camera handover §12 #4)
        if has_home_widget(&app.widgets) {
            rows.push(Row::Choice {
                title: w("plenty_core_widget_style"),
                info: Some(w("plenty_core_widget_style_info")),
                key: "plenty_widget_style",
                options: vec![
                    (Value::Int(0), w("plenty_core_widget_match")),
                    (Value::Int(1), w("plenty_theme_light")),
                    (Value::Int(2), w("plenty_theme_dark")),
                ],
                chosen: Value::Int(i64::from(c.widget_style)),
            });
        }
        sections.push(Section {
            label: Some(w("plenty_core_widgets")),
            rows,
        });
    }
    // Use device default first, and where every new install starts (Plenty Core 0.35.0; the Standard 5.0.1 §0c point
    // 19): it follows the phone's light or dark, with True black on a dark phone
    let themes = vec![
        (Value::Int(0), w("plenty_core_use_device_default")),
        (Value::Int(1), w("plenty_theme_light")),
        (Value::Int(2), w("plenty_theme_dark")),
        (Value::Int(3), w("plenty_theme_black")),
    ];
    // dark with a black page was Dark plus the old True black switch: that's True black now
    let chosen = match c.theme_mode {
        2 if c.true_black => 3,
        m => i64::from(m),
    };
    let look = vec![
        Row::Choice {
            title: w("plenty_core_theme"),
            info: Some(w("plenty_core_theme_info")),
            key: "plenty_theme_mode",
            options: themes,
            chosen: Value::Int(chosen),
        },
        Row::Colour {
            title: w("plenty_core_app_colour"),
            info: Some(w("plenty_core_app_colour_info")),
            key: "plenty_bar_color",
            palette: BAR_COLOURS.iter().map(|(c, _)| *c).collect(),
            chosen: bar,
        },
        Row::Colour {
            title: w("plenty_core_accent"),
            info: Some(w("plenty_core_accent_info")),
            key: "plenty_accent_color",
            palette: ACCENT_COLOURS.iter().map(|(c, _)| *c).collect(),
            chosen: accent,
        },
        Row::Toggle {
            title: w("plenty_core_same_colours"),
            info: Some(w("plenty_family_colours_info")),
            key: "plenty_family_colours",
            on: c.family,
            summary: None,
        },
    ];
    let mut colours = own_colours;
    colours.extend(look);
    if app.home_assistant {
        colours.push(Row::Colour {
            title: w("plenty_ha_colour"),
            info: Some(w("plenty_ha_colour_info")),
            key: "plenty_ha_colour",
            palette: vec![HA_BLUE, 0x03A9F4, 0x1E88E5, 0x00897B, 0x7E57C2, 0xF4511E],
            chosen: HA_BLUE,
        });
    }
    if c.bar.is_some() || c.accent.is_some() {
        colours.push(action("plenty_reset_colours", "reset_colours", None));
    }
    sections.push(section(None, colours));
    let mut layout = vec![choice(
        "plenty_style",
        "plenty_style_info",
        "plenty_style",
        vec![
            (Value::Int(0), w("plenty_style_plenty")),
            (Value::Int(1), w("plenty_style_simple")),
        ],
        Value::Int(i64::from(c.style)),
    )];
    if simple {
        layout.push(toggle(
            "plenty_band",
            "plenty_band_info",
            "plenty_band",
            c.band,
            Some("plenty_band_summary"),
        ));
    } else {
        layout.push(choice(
            "plenty_roundness",
            "plenty_roundness_info",
            "plenty_roundness",
            vec![
                (Value::Int(0), w("plenty_round_square")),
                (Value::Int(1), w("plenty_round_soft")),
                (Value::Int(2), w("plenty_round_normal")),
                (Value::Int(3), w("plenty_round_extra")),
            ],
            Value::Int(i64::from(c.roundness)),
        ));
    }
    layout.push(choice(
        "plenty_density",
        "plenty_density_info",
        "plenty_density",
        vec![
            (Value::Int(0), w("plenty_density_compact")),
            (Value::Int(1), w("plenty_density_normal")),
            (Value::Int(2), w("plenty_density_roomy")),
        ],
        Value::Int(i64::from(c.density)),
    ));
    if app.bottom_bar {
        layout.push(choice(
            "plenty_tab_labels",
            "plenty_tab_labels_info",
            "plenty_tab_labels",
            vec![
                (Value::Int(0), w("plenty_tab_labels_always")),
                (Value::Int(1), w("plenty_tab_labels_selected")),
            ],
            Value::Int(i64::from(c.tab_labels)),
        ));
    }
    sections.push(section(Some("plenty_layout_label"), layout));
    Page {
        id: ids::MAKE_IT_YOURS.into(),
        title: w("plenty_make_it_yours"),
        description: w("plenty_make_it_yours_desc"),
        sections,
    }
}

/// Accessibility: seeing, moving, and the phone's own screen reader.
pub fn accessibility(c: &Choices, switch_marks: bool) -> Page {
    let seeing = vec![
        choice(
            "plenty_text_size",
            "plenty_text_size_info",
            "font_size",
            vec![
                (Value::Int(0), w("plenty_text_small")),
                (Value::Int(1), w("plenty_text_normal")),
                (Value::Int(2), w("plenty_text_large")),
                (Value::Int(3), w("plenty_text_extra_large")),
            ],
            Value::Int(i64::from(c.font_size)),
        ),
        toggle(
            "plenty_bold",
            "plenty_bold_info",
            "plenty_bold",
            c.bold,
            Some("plenty_bold_summary"),
        ),
        toggle(
            "plenty_high_contrast",
            "plenty_high_contrast_info",
            "plenty_high_contrast",
            c.high_contrast,
            None,
        ),
        toggle(
            "plenty_spacing",
            "plenty_spacing_info",
            "plenty_spacing",
            c.spacing,
            Some("plenty_spacing_summary"),
        ),
        toggle(
            "plenty_switch_marks",
            "plenty_switch_marks_info",
            "show_checkmarks_on_switches",
            switch_marks,
            None,
        ),
    ];
    let moving = vec![
        toggle(
            "plenty_big_touch",
            "plenty_big_touch_info",
            "plenty_big_touch",
            c.big_touch,
            Some("plenty_big_touch_summary"),
        ),
        toggle(
            "plenty_no_swiping",
            "plenty_no_swiping_info",
            "plenty_no_swiping",
            c.no_swiping,
            Some("plenty_no_swiping_summary"),
        ),
        toggle(
            "plenty_reduce_motion",
            "plenty_reduce_motion_info",
            "plenty_reduce_motion",
            c.reduce_motion,
            None,
        ),
        toggle(
            "plenty_long_messages",
            "plenty_long_messages_info",
            "plenty_long_messages",
            c.long_messages,
            Some("plenty_long_messages_summary"),
        ),
    ];
    Page {
        id: ids::ACCESSIBILITY.into(),
        title: w("plenty_accessibility"),
        description: w("plenty_accessibility_desc"),
        sections: vec![
            section(Some("plenty_seeing"), seeing),
            section(Some("plenty_moving"), moving),
            // Simple mode, inside Accessibility (Plenty Core 0.35.0, C3; Declan's feedback 6)
            crate::accessibility::simple_section(c),
            section(
                None,
                vec![
                    Row::Note {
                        text: w("plenty_screen_reader_note"),
                    },
                    action("plenty_phone_accessibility", "phone_accessibility", None),
                ],
            ),
        ],
    }
}

/// Language and region.
pub fn language(choices: &region::Choices, phone_country: &str) -> Page {
    let mut regions = vec![(
        Value::Text(String::new()),
        fill(
            "plenty_device_default_value",
            &[&region::country_name(phone_country)],
        ),
    )];
    regions.extend(
        region::countries()
            .into_iter()
            .map(|(code, name)| (Value::Text(code), name)),
    );
    Page {
        id: ids::LANGUAGE.into(),
        title: w("plenty_language"),
        description: w("plenty_language_desc"),
        sections: vec![section(
            None,
            vec![
                choice(
                    "plenty_app_language",
                    "plenty_app_language_info",
                    "plenty_app_language",
                    vec![(Value::Text("en".into()), "English".into())],
                    Value::Text("en".into()),
                ),
                choice(
                    "plenty_region",
                    "plenty_region_info",
                    "plenty_region_country",
                    regions,
                    Value::Text(choices.country.clone()),
                ),
            ],
        )],
    }
}

/// A date written in one of the app's formats (for showing the choices), from `day` (y, m, d).
pub fn show_date(format: &str, (y, m, d): (i32, u32, u32)) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month = MONTHS
        .get(m.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("");
    match format {
        "dd.MM.yyyy" => format!("{d:02}.{m:02}.{y}"),
        "dd/MM/yyyy" => format!("{d:02}/{m:02}/{y}"),
        "MM/dd/yyyy" => format!("{m:02}/{d:02}/{y}"),
        "yyyy-MM-dd" => format!("{y}-{m:02}-{d:02}"),
        "d MMMM yyyy" => format!("{d} {month} {y}"),
        "MMMM d yyyy" => format!("{month} {d} {y}"),
        "MM-dd-yyyy" => format!("{m:02}-{d:02}-{y}"),
        "dd-MM-yyyy" => format!("{d:02}-{m:02}-{y}"),
        "yyyyMMdd" => format!("{y}{m:02}{d:02}"),
        other => other.to_string(),
    }
}

const DAYS: [&str; 8] = [
    "",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Format: measuring, money, dates and times, each starting from the region. `today`: (y, m, d) for the examples.
pub fn format(r: &Region, choices: &region::Choices, today: (i32, u32, u32)) -> Page {
    let d = r.defaults();
    // every Format row starts at Use device default (Plenty Core 0.35.0; the Standard 5.0.1 §0c point 19): the phone's
    // region, or the household's default set at server set-up for people who joined after it (crate::household)
    let region_default = |shown: &str| fill("plenty_core_use_device_default_value", &[shown]);
    let units = vec![
        (
            Value::Text(String::new()),
            region_default(word(if d.metric {
                "plenty_metric"
            } else {
                "plenty_imperial"
            })),
        ),
        (Value::Text("metric".into()), w("plenty_metric")),
        (Value::Text("imperial".into()), w("plenty_imperial")),
    ];
    let temp = vec![
        (
            Value::Text(String::new()),
            region_default(word(if d.fahrenheit {
                "plenty_fahrenheit"
            } else {
                "plenty_celsius"
            })),
        ),
        (Value::Text("c".into()), w("plenty_celsius")),
        (Value::Text("f".into()), w("plenty_fahrenheit")),
    ];
    let region_currency = if d.currency.is_empty() {
        "AUD".to_string()
    } else {
        d.currency.clone()
    };
    let mut codes: Vec<String> = vec![region_currency.clone()];
    for c in [
        "AUD", "NZD", "USD", "CAD", "GBP", "EUR", "JPY", "CNY", "INR", "SGD", "HKD", "ZAR", "CHF",
        "SEK", "NOK", "DKK",
    ] {
        if !codes.iter().any(|x| x == c) {
            codes.push(c.into());
        }
    }
    let mut money = vec![(Value::Text(String::new()), region_default(&region_currency))];
    money.extend(codes.into_iter().map(|c| (Value::Text(c.clone()), c)));
    let mut dates = vec![(
        Value::Text(String::new()),
        region_default(&show_date(&r.date_format(), today)),
    )];
    dates.extend(
        [
            "dd/MM/yyyy",
            "dd.MM.yyyy",
            "MM/dd/yyyy",
            "yyyy-MM-dd",
            "d MMMM yyyy",
            "dd-MM-yyyy",
            "MMMM d yyyy",
        ]
        .into_iter()
        .map(|f| (Value::Text(f.into()), show_date(f, today))),
    );
    let hours = vec![
        (
            Value::Text(String::new()),
            region_default(word(if r.use_24_hour() {
                "plenty_24_hour_short"
            } else {
                "plenty_12_hour_short"
            })),
        ),
        (Value::Text("12".into()), w("plenty_12_hour_short")),
        (Value::Text("24".into()), w("plenty_24_hour_short")),
    ];
    let first = d.first_day.clamp(1, 7) as usize;
    let mut week = vec![(
        Value::Text(String::new()),
        region_default(DAYS.get(first).copied().unwrap_or("Monday")),
    )];
    week.extend([2usize, 1, 7].into_iter().map(|n| {
        (
            Value::Text(n.to_string()),
            DAYS.get(n).copied().unwrap_or("").to_string(),
        )
    }));
    Page {
        id: ids::FORMAT.into(),
        title: w("plenty_format"),
        description: w("plenty_format_desc"),
        sections: vec![
            section(
                Some("plenty_format_measuring"),
                vec![
                    choice(
                        "plenty_units",
                        "plenty_units_info",
                        "plenty_region_units",
                        units,
                        Value::Text(choices.units.clone()),
                    ),
                    choice(
                        "plenty_temperature",
                        "plenty_temperature_info",
                        "plenty_format_temperature",
                        temp,
                        Value::Text(choices.temperature.clone()),
                    ),
                    choice(
                        "plenty_currency",
                        "plenty_currency_info",
                        "plenty_format_currency",
                        money,
                        Value::Text(choices.currency.clone()),
                    ),
                    choice(
                        "plenty_core_thousands",
                        "plenty_core_thousands_info",
                        "plenty_format_thousands",
                        vec![
                            (Value::Text(String::new()), w("plenty_core_thousands_on")),
                            (Value::Text("off".into()), w("plenty_core_thousands_off")),
                        ],
                        Value::Text(if choices.thousands == "off" {
                            "off".into()
                        } else {
                            String::new()
                        }),
                    ),
                    choice(
                        "plenty_core_energy",
                        "plenty_core_energy_info",
                        "plenty_format_energy",
                        vec![
                            (
                                Value::Text(String::new()),
                                region_default(&w(if region::energy_kj_in(r.country()) {
                                    "plenty_core_energy_kj"
                                } else {
                                    "plenty_core_energy_cal"
                                })),
                            ),
                            (Value::Text("kj".into()), w("plenty_core_energy_kj")),
                            (Value::Text("cal".into()), w("plenty_core_energy_cal")),
                        ],
                        Value::Text(choices.energy.clone()),
                    ),
                ],
            ),
            section(
                Some("plenty_format_dates"),
                vec![
                    choice(
                        "plenty_date_format",
                        "plenty_date_format_info",
                        "plenty_region_date",
                        dates,
                        Value::Text(choices.date.clone()),
                    ),
                    choice(
                        "plenty_time_format",
                        "plenty_24_hour_info",
                        "plenty_region_hours",
                        hours,
                        Value::Text(choices.hours.clone()),
                    ),
                    choice(
                        "plenty_first_day",
                        "plenty_first_day_info",
                        "plenty_region_week",
                        week,
                        Value::Text(choices.week.clone()),
                    ),
                ],
            ),
        ],
    }
}

/// The Format page's rows by the names `family.toml`'s `format_rows` uses, with each row's key (Plenty Core 0.34.3).
pub const FORMAT_ROWS: [(&str, &str); 8] = [
    ("units", "plenty_region_units"),
    ("temperature", "plenty_format_temperature"),
    ("currency", "plenty_format_currency"),
    ("thousands", "plenty_format_thousands"),
    ("energy", "plenty_format_energy"),
    ("date", "plenty_region_date"),
    ("time", "plenty_region_hours"),
    ("first_day", "plenty_region_week"),
];

static APP_PACKAGE: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// This app's package, for [hide_unused] on every shared page (Plenty Core 0.34.3). The shell sets it as the app
/// opens (`plenty_shell::phone::Phone::from_app`), so an app needn't; a test or a desktop build may.
pub fn set_package(package: &str) {
    if let Ok(mut p) = APP_PACKAGE.write() {
        package.clone_into(&mut p);
    }
}

/// The package [set_package] was given ("" before it was).
pub fn app_package() -> String {
    APP_PACKAGE.read().map(|p| p.clone()).unwrap_or_default()
}

/// A row's key, for hiding it: a switch's, choice's or colour's key, an action's id, a page row's page.
pub fn row_key(row: &Row) -> Option<&str> {
    match row.base() {
        Row::Toggle { key, .. } | Row::Choice { key, .. } | Row::Colour { key, .. } => Some(*key),
        Row::Action { id, .. } => Some(*id),
        Row::Page { page, .. } => Some(page.as_str()),
        _ => None,
    }
}

/// `page` without the shared rows the app `package` has no use for (Plenty Core 0.34.3; the Standard 4.7.1): on
/// Format, only the rows its `format_rows` names; on every page, none of its `hide_rows`. A section left empty goes
/// too. An empty package, or one not in the family list, keeps every row.
///
/// ```
/// use plenty_ui::region::{Choices, Region};
/// use plenty_ui::settings::{format, hide_unused, row_key, Page};
/// let page = format(&Region::new(Choices::default(), "AU", None, None), &Choices::default(), (2026, 12, 23));
/// let keys = |p: &Page| -> Vec<String> {
///     p.sections.iter().flat_map(|s| &s.rows).filter_map(|r| row_key(r).map(String::from)).collect()
/// };
/// let talk = hide_unused(page.clone(), "org.plentysoftware.talk");
/// assert_eq!(keys(&talk), ["plenty_region_date", "plenty_region_hours"]);
/// assert_eq!(keys(&hide_unused(page.clone(), "org.plentysoftware.notes")), keys(&page));
/// ```
pub fn hide_unused(mut page: Page, package: &str) -> Page {
    let Some(rows) = plenty_model::family::rows(package) else {
        return page;
    };
    let format_keys: Option<Vec<&str>> = if page.id == ids::FORMAT {
        rows.format.map(|names| {
            FORMAT_ROWS
                .iter()
                .filter(|(n, _)| names.contains(n))
                .map(|(_, k)| *k)
                .collect()
        })
    } else {
        None
    };
    let shown = |r: &Row| match row_key(r) {
        Some(k) if rows.hidden.contains(&k) => false,
        Some(k) => format_keys
            .as_ref()
            .is_none_or(|f| f.contains(&k) || !FORMAT_ROWS.iter().any(|(_, fk)| *fk == k)),
        None => true,
    };
    for sec in &mut page.sections {
        sec.rows.retain(&shown);
    }
    page.sections.retain(|sec| !sec.rows.is_empty());
    if format_keys.is_some() {
        // the description names only the groups left (Plenty Core 0.34.5; Talk: "How dates and times are written")
        let left: Vec<&str> = page
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .filter_map(row_key)
            .collect();
        page.description = format_description(&left);
    }
    page
}

/// Format's description for the rows shown (by their keys): the groups they're in (measurements, money, dates and
/// times), as one of the shared words, so it never names a group the page doesn't show (Plenty Core 0.34.5).
///
/// ```
/// use plenty_ui::settings::format_description;
/// assert_eq!(
///     format_description(&["plenty_region_date", "plenty_region_hours"]),
///     "How dates and times are written. Each starts from your region."
/// );
/// ```
pub fn format_description(keys: &[&str]) -> String {
    let has = |names: &[&str]| {
        FORMAT_ROWS
            .iter()
            .any(|(n, k)| names.contains(n) && keys.contains(k))
    };
    let measuring = has(&["units", "temperature", "thousands", "energy"]);
    let money = has(&["currency"]);
    let dates = has(&["date", "time", "first_day"]);
    w(match (measuring, money, dates) {
        (true, false, false) => "plenty_core_format_desc_measuring",
        (false, true, false) => "plenty_core_format_desc_money",
        (false, false, true) => "plenty_core_format_desc_dates",
        (true, true, false) => "plenty_core_format_desc_measuring_money",
        (true, false, true) => "plenty_core_format_desc_measuring_dates",
        (false, true, true) => "plenty_core_format_desc_money_dates",
        _ => "plenty_format_desc",
    })
}

/// Privacy and security: App lock, when it locks, hiding the app's screens; then the privacy promise.
/// Privacy and security (Standard 3.1.0 §8.12): App lock, Hide from screenshots, Going online (`online`: the app's
/// switches for each website or service it reaches), and Our promise.
pub fn privacy(lock_on: bool, lock_after_ms: i64, hide_screens: bool, online: &[Row]) -> Page {
    privacy_reaching(lock_on, lock_after_ms, hide_screens, online, Reach::Never)
}

/// Lock again after's choices, in ms with their words: straight away, 30 seconds (App lock's default), 1, 5 and 30
/// minutes.
pub fn lock_after_choices() -> Vec<(i64, String)> {
    vec![
        (0, w("plenty_lock_straight_away")),
        (30_000, w("plenty_core_priv_30_sec")),
        (60_000, w("plenty_lock_1_min")),
        (300_000, w("plenty_lock_5_min")),
        (1_800_000, w("plenty_lock_30_min")),
    ]
}

/// Where an app with no websites or services of its own still goes (Plenty Core 0.34.8; Connect's phone check): a
/// synced app talks to its household's Plenty Connect server once joined, so "This app doesn't go online" is only for
/// an app that never syncs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Never syncs: "This app doesn't go online."
    Never,
    /// Syncs, not joined yet: "Doesn't go online until you join Plenty Connect."
    NotJoined,
    /// Syncs and joined (and Plenty Connect itself): "Goes online only to your household's Plenty Connect server."
    Household,
}

impl Reach {
    /// From whether the app syncs through Plenty Connect and whether it's joined.
    pub fn of(syncs: bool, joined: bool) -> Reach {
        match (syncs, joined) {
            (false, _) => Reach::Never,
            (true, false) => Reach::NotJoined,
            (true, true) => Reach::Household,
        }
    }

    /// The Going online line when the app reaches nothing else.
    ///
    /// ```
    /// use plenty_ui::settings::Reach;
    /// assert_eq!(Reach::Never.line(), "This app doesn't go online.");
    /// assert_eq!(Reach::of(true, false).line(), "Doesn't go online until you join Plenty Connect.");
    /// assert_eq!(Reach::of(true, true).line(), "Goes online only to your household's Plenty Connect server.");
    /// ```
    pub fn line(self) -> String {
        w(match self {
            Reach::Never => "plenty_core_going_online_none",
            Reach::NotJoined => "plenty_core_going_online_until_join",
            Reach::Household => "plenty_core_going_online_household",
        })
    }
}

/// Privacy and security as [`privacy`], with Going online's line for where the app's syncing reaches ([`Reach`]).
pub fn privacy_reaching(
    lock_on: bool,
    lock_after_ms: i64,
    hide_screens: bool,
    online: &[Row],
    reach: Reach,
) -> Page {
    let mut rows = vec![Row::Action {
        title: w("plenty_app_lock"),
        info: Some(w("plenty_app_lock_info")),
        id: "app_lock",
        value: Some(w(if lock_on { "plenty_on" } else { "plenty_off" })),
        danger: false,
        icon: None,
    }];
    if lock_on {
        // the stored value exactly, never a nearest match (Plenty Core 0.34.8: the 30-second default showed as
        // Straight away); a value from elsewhere (a Kotlin app's) is shown as itself, as one more choice
        let mut options = lock_after_choices();
        if !options.iter().any(|(v, _)| *v == lock_after_ms) {
            let secs = u64::try_from(lock_after_ms.max(0) / 1_000).unwrap_or(0);
            options.push((lock_after_ms, crate::format::duration(secs)));
            options.sort_by_key(|(v, _)| *v);
        }
        rows.push(choice(
            "plenty_lock_after",
            "plenty_lock_after_info",
            "unlock_timeout_duration_ms",
            options
                .into_iter()
                .map(|(v, t)| (Value::Int(v), t))
                .collect(),
            Value::Int(lock_after_ms),
        ));
    }
    rows.push(toggle(
        "plenty_hide_screens",
        "plenty_hide_screens_info",
        "plenty_secure_screen",
        hide_screens,
        None,
    ));
    Page {
        id: ids::PRIVACY.into(),
        title: w("plenty_privacy"),
        description: w("plenty_privacy_desc"),
        sections: vec![
            section(None, rows),
            Section {
                label: Some(w("plenty_core_going_online")),
                rows: if online.is_empty() {
                    vec![Row::Note { text: reach.line() }]
                } else {
                    let mut r = vec![going_online_intro(online)];
                    r.extend(online.iter().cloned());
                    r
                },
            },
            section(
                Some("plenty_privacy_promise_label"),
                vec![Row::Note {
                    text: w("plenty_privacy_promise"),
                }],
            ),
        ],
    }
}

/// About: the app's version and Plenty Core's (tap either to copy), who made it, privacy, licence, source, what's new, credits.
pub fn about(app: &App, licence: &str, credits: &[&str]) -> Page {
    // a Rust app has none of Fossify's code, so Fossify isn't credited (Calculator handover §4 #14)
    let mut credit_rows = Vec::new();
    credit_rows.extend(credits.iter().map(|c| Row::Note {
        text: (*c).to_string(),
    }));
    // then what the Core crates the app uses bring with them (Plenty Core 0.35.4: plenty-numbers' libphonenumber
    // data), each once
    for c in plenty_model::credits::all() {
        if !credits.contains(&c) {
            credit_rows.push(Row::Note {
                text: c.to_string(),
            });
        }
    }
    Page {
        id: ids::ABOUT.into(),
        title: w("plenty_about"),
        description: fill("plenty_about_desc", &[&app.name]),
        sections: vec![
            section(
                None,
                vec![
                    Row::Action {
                        title: w("plenty_core_app_version"),
                        info: Some(w("plenty_about_version_info")),
                        id: "version",
                        value: Some(app.version.clone()),
                        danger: false,
                        icon: None,
                    },
                    Row::Action {
                        title: w("plenty_core_core_version"),
                        info: Some(w("plenty_core_core_version_info")),
                        id: "core_version",
                        value: Some(crate::CORE_VERSION.into()),
                        danger: false,
                        icon: None,
                    },
                    Row::Action {
                        title: w("plenty_about_made_by"),
                        info: None,
                        id: "made_by",
                        value: Some("Plenty Software".into()),
                        danger: false,
                        icon: None,
                    },
                    Row::Action {
                        title: w("plenty_about_licence"),
                        info: Some(w("plenty_about_licence_info")),
                        id: "licence",
                        value: Some(licence.into()),
                        danger: false,
                        icon: None,
                    },
                    action("plenty_about_source", "source", None),
                    action("plenty_about_whats_new", "whats_new", None),
                ],
            ),
            section(Some("plenty_about_credits"), credit_rows),
            // Privacy, last (Standard §8.13; it was the fourth row until Plenty Core 0.32.0)
            section(
                None,
                vec![Row::Action {
                    title: w("plenty_about_privacy"),
                    info: Some(w("plenty_privacy_promise")),
                    id: "privacy_link",
                    value: None,
                    danger: false,
                    icon: None,
                }],
            ),
        ],
    }
}

/// Going online's first line: what the rows are, and "Switch off any you don't want" only when one of them has a
/// switch (Wallet's, Warranty's and Budget's are notes only: the alignment findings, 17 Dec 2026).
pub fn going_online_intro(rows: &[Row]) -> Row {
    let switchable = rows.iter().any(|r| matches!(r.base(), Row::Toggle { .. }));
    Row::Note {
        text: w(if switchable {
            "plenty_core_going_online_info"
        } else {
            "plenty_core_going_online_info_fixed"
        }),
    }
}

/// The top of every Your data page, and its end (On this phone).
pub fn your_data(own: Vec<Section>) -> Page {
    your_data_offering(own, Export::default())
}

/// Your data, saying of Choose what to export only what the app's file offers.
pub fn your_data_offering(own: Vec<Section>, export: Export) -> Page {
    let choose_info = match (export.password, export.connect) {
        (true, true) => "plenty_data_choose_export_info",
        (false, true) => "plenty_core_choose_export_info_no_password",
        (true, false) => "plenty_core_choose_export_info_no_connect",
        (false, false) => "plenty_core_choose_export_info_plain",
    };
    let mut sections = vec![
        section(
            None,
            vec![Row::Note {
                text: w("plenty_your_data_intro"),
            }],
        ),
        section(
            Some("plenty_data_export_label"),
            vec![
                Row::Action {
                    title: w("plenty_data_choose_export"),
                    info: Some(w(choose_info)),
                    id: "choose_export",
                    value: None,
                    danger: false,
                    icon: Some("checklist"),
                },
                Row::Action {
                    title: w("plenty_data_choose_import"),
                    info: Some(w("plenty_data_choose_import_info")),
                    id: "choose_import",
                    value: None,
                    danger: false,
                    icon: Some("import"),
                },
            ],
        ),
        section(
            Some("plenty_core_move_devices"),
            vec![Row::Action {
                title: w("plenty_core_move_devices"),
                info: Some(w("plenty_data_move_note")),
                id: "move",
                value: None,
                danger: false,
                icon: Some("send"),
            }],
        ),
    ];
    sections.extend(own);
    sections.push(section(
        Some("plenty_storage_label"),
        vec![
            Row::Action {
                title: w("plenty_whats_stored"),
                info: Some(w("plenty_whats_stored_info")),
                id: "whats_stored",
                value: None,
                danger: false,
                icon: None,
            },
            Row::Action {
                title: w("plenty_reset_settings"),
                info: Some(w("plenty_reset_settings_info")),
                id: "reset_settings",
                value: None,
                danger: true,
                icon: None,
            },
        ],
    ));
    Page {
        id: ids::YOUR_DATA.into(),
        title: w("plenty_your_data"),
        description: w("plenty_your_data_desc"),
        sections,
    }
}

fn info_of(r: &Row) -> Option<&str> {
    match r {
        Row::Toggle { info, .. }
        | Row::Choice { info, .. }
        | Row::Action { info, .. }
        | Row::Colour { info, .. }
        | Row::Fixed { info, .. } => info.as_deref(),
        Row::Lined { row, .. } => info_of(row),
        _ => None,
    }
}

fn searchable(r: &Row) -> bool {
    !matches!(
        r.base(),
        Row::Preview | Row::Note { .. } | Row::Status { .. } | Row::Address { .. }
    )
}

/// The line [Row::lined] put under a row, if any.
fn line_of(r: &Row) -> Option<&str> {
    match r {
        Row::Lined { line, .. } => Some(line),
        _ => None,
    }
}

/// Settings search, as the Kotlin does it: every page, not just this one; a row matches when every word typed is in
/// its words, its ⓘ, the line under it, its section's label or its page's title. Returns (page id, row).
pub fn search<'a>(pages: &'a [Page], query: &str) -> Vec<(&'a str, &'a Row)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for p in pages {
        for s in &p.sections {
            for r in s.rows.iter().filter(|r| searchable(r)) {
                let texts = [
                    Some(r.title()),
                    info_of(r),
                    line_of(r),
                    s.label.as_deref(),
                    Some(p.title.as_str()),
                ];
                if words
                    .iter()
                    .all(|w| texts.iter().flatten().any(|t| t.to_lowercase().contains(w)))
                {
                    out.push((p.id.as_str(), r));
                }
            }
        }
    }
    out
}

/// The search's results as a page: the matching rows themselves (they still work), under their page's name; or
/// "No settings match" when there are none.
pub fn results(pages: &[Page], query: &str) -> Page {
    let found = search(pages, query);
    let mut sections: Vec<Section> = Vec::new();
    for p in pages {
        let rows: Vec<Row> = found
            .iter()
            .filter(|(id, _)| *id == p.id)
            .map(|(_, r)| (*r).clone())
            .collect();
        if !rows.is_empty() {
            sections.push(Section {
                label: Some(p.title.clone()),
                rows,
            });
        }
    }
    if sections.is_empty() {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note {
                text: fill("plenty_no_settings_found", &[query]),
            }],
        });
    }
    Page {
        id: "search".into(),
        title: w("settings"),
        description: String::new(),
        sections,
    }
}

/// The Notifications page: the app's own rows, then Android's notification settings for this app (last).
pub fn notifications(own: Vec<Section>, android: bool) -> Page {
    notifications_with(own, android, false)
}

/// Notifications, with the household note on top when the household's admins set the defaults in use
/// (Standard 3.1.0 §8.8, Plenty Core 0.11.0).
pub fn notifications_with(own: Vec<Section>, android: bool, household: bool) -> Page {
    let mut sections: Vec<Section> = Vec::new();
    if household {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note {
                text: w("plenty_core_household_defaults_note"),
            }],
        });
    }
    sections.extend(own.into_iter().filter(|s| !s.rows.is_empty()));
    if sections.is_empty() && !android {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note {
                text: w("plenty_notifications_none"),
            }],
        });
    }
    if android {
        sections.push(Section {
            label: Some(w("plenty_notifications_android_label")),
            rows: vec![Row::Action {
                title: w("plenty_notifications_system"),
                info: Some(w("plenty_notifications_system_info")),
                id: "android_notifications",
                value: None,
                danger: false,
                icon: Some("bell"),
            }],
        });
    }
    Page {
        id: ids::NOTIFICATIONS.into(),
        title: w("plenty_section_notifications"),
        description: w("plenty_notifications_desc"),
        sections,
    }
}

/// A phone this app syncs with, for the "Sync with your other phone" page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// Its name.
    pub name: String,
    /// When it last synced (ms), or 0.
    pub last: i64,
    /// Its last problem, in plain words.
    pub problem: Option<String>,
}

/// What the ways to sync know about themselves.
#[derive(Debug, Clone)]
pub struct OtherSync {
    /// The app's name.
    pub app: String,
    /// The app offers phone-to-phone sync.
    pub phone: bool,
    /// The app offers folder sync.
    pub folder: bool,
    /// The phones paired.
    pub paired: Vec<Paired>,
    /// A sync is running now.
    pub running: bool,
    /// The folder's name, if one is chosen.
    pub folder_name: Option<String>,
    /// How folder files are locked: "backup", "own" or "none".
    pub lock: String,
    /// The folder's last sync (ms), or 0, and its problem.
    pub folder_last: i64,
    /// The folder's last problem.
    pub folder_problem: Option<String>,
    /// How often to sync, in minutes.
    pub every: i64,
    /// Now (ms).
    pub now: i64,
}

fn sync_status(o: &OtherSync, last: i64, problem: &Option<String>) -> String {
    if o.running {
        w("plenty_sync_syncing")
    } else if let Some(p) = problem {
        p.clone()
    } else if last > 0 {
        fill("plenty_sync_last", &[&ago(last, o.now)])
    } else {
        w("plenty_sync_never")
    }
}

/// Page ids for the ways to sync (the Kotlin ones).
pub const PHONE: &str = "plenty_other_sync_phone";
/// The folder page.
pub const FOLDER: &str = "plenty_other_sync_folder";

/// Other ways to sync: each way the app offers, with whether it's on.
pub fn other_sync(o: &OtherSync) -> Page {
    let mut rows = Vec::new();
    if o.phone {
        let value = if o.paired.is_empty() {
            w("plenty_sync_off")
        } else {
            fill("plenty_sync_phones_count", &[&o.paired.len().to_string()])
        };
        rows.push(
            Row::Page {
                title: w("plenty_core_sync_device"),
                icon: "sync",
                page: PHONE.into(),
                summary: None,
            }
            .with_value(value, w("plenty_sync_phone_info")),
        );
    }
    if o.folder {
        let value = w(if o.folder_name.is_some() {
            "plenty_sync_on"
        } else {
            "plenty_sync_off"
        });
        rows.push(
            Row::Page {
                title: w("plenty_sync_folder"),
                icon: "sync",
                page: FOLDER.into(),
                summary: None,
            }
            .with_value(value, w("plenty_sync_folder_info")),
        );
    }
    Page {
        id: ids::OTHER_SYNC.into(),
        title: w("plenty_other_sync"),
        description: w("plenty_core_other_sync_desc"),
        sections: vec![Section { label: None, rows }],
    }
}

/// Sync with your other phone.
pub fn phone_sync(o: &OtherSync) -> Page {
    let interval = interval_name(o.every);
    let interval = {
        let mut c = interval.chars();
        c.next()
            .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
            .unwrap_or_default()
    };
    let phones: Vec<Row> = if o.paired.is_empty() {
        vec![Row::Note {
            text: w("plenty_sync_none_paired"),
        }]
    } else {
        o.paired
            .iter()
            .map(|p| Row::Action {
                title: if p.name.is_empty() {
                    "?".into()
                } else {
                    p.name.clone()
                },
                info: None,
                id: "unpair",
                value: Some(sync_status(o, p.last, &p.problem)),
                danger: false,
                icon: None,
            })
            .collect()
    };
    let mut actions = vec![Row::Action {
        title: w("plenty_sync_pair"),
        info: Some(w("plenty_sync_pair_info")),
        id: "pair",
        value: None,
        danger: false,
        icon: None,
    }];
    if !o.paired.is_empty() {
        actions.push(Row::Action {
            title: w("plenty_sync_now"),
            info: Some(w("plenty_sync_now_info")),
            id: "phone_sync_now",
            value: o.running.then(|| w("plenty_sync_syncing")),
            danger: false,
            icon: None,
        });
    }
    Page {
        id: PHONE.into(),
        title: w("plenty_core_sync_device"),
        description: fill("plenty_core_sync_device_desc", &[&o.app]),
        sections: vec![
            Section {
                label: None,
                rows: vec![Row::Note {
                    text: fill("plenty_sync_phone_intro", &[&interval]),
                }],
            },
            Section {
                label: Some(w("plenty_sync_paired")),
                rows: phones,
            },
            Section {
                label: None,
                rows: actions,
            },
            Section {
                label: None,
                rows: vec![Row::Note {
                    text: w("plenty_sync_keys_note"),
                }],
            },
        ],
    }
}

/// Sync through a folder.
pub fn folder_sync(o: &OtherSync) -> Page {
    let set = o.folder_name.is_some();
    let lock = w(match o.lock.as_str() {
        "own" => "plenty_sync_lock_own",
        "none" => "plenty_sync_lock_none",
        _ => "plenty_sync_lock_backup",
    });
    let mut rows = vec![
        Row::Action {
            title: w("plenty_sync_choose_folder"),
            info: Some(w("plenty_sync_choose_folder_info")),
            id: "choose_folder",
            value: Some(
                o.folder_name
                    .clone()
                    .unwrap_or_else(|| w("plenty_sync_no_folder")),
            ),
            danger: false,
            icon: None,
        },
        Row::Action {
            title: w("plenty_sync_lock"),
            info: Some(w("plenty_sync_lock_info")),
            id: "folder_lock",
            value: Some(lock),
            danger: false,
            icon: None,
        },
    ];
    if set {
        rows.push(Row::Action {
            title: w("plenty_sync_status"),
            info: None,
            id: "folder_sync_now",
            value: Some(sync_status(o, o.folder_last, &o.folder_problem)),
            danger: false,
            icon: None,
        });
        rows.push(Row::Action {
            title: w("plenty_sync_now"),
            info: None,
            id: "folder_sync_now",
            value: None,
            danger: false,
            icon: None,
        });
        rows.push(Row::Action {
            title: w("plenty_sync_folder_stop"),
            info: Some(w("plenty_sync_folder_stop_info")),
            id: "folder_stop",
            value: None,
            danger: true,
            icon: None,
        });
    }
    Page {
        id: FOLDER.into(),
        title: w("plenty_sync_folder"),
        description: fill("plenty_sync_folder_desc", &[&o.app]),
        sections: vec![
            Section {
                label: None,
                rows: vec![Row::Note {
                    text: w("plenty_sync_folder_intro"),
                }],
            },
            Section { label: None, rows },
        ],
    }
}

impl Row {
    /// A page row that shows a value and an ⓘ (the ways to sync), as an action that opens its page.
    fn with_value(self, value: String, info: String) -> Row {
        match self {
            Row::Page { title, page, .. } => Row::Action {
                title,
                info: Some(info),
                id: if page == PHONE {
                    "open_phone"
                } else {
                    "open_folder"
                },
                value: Some(value),
                danger: false,
                icon: None,
            },
            other => other,
        }
    }
}

/// Transfer between devices (the Kotlin `PlentyTransferActivity`'s page): everything, out (a file, sharing, a phone
/// nearby) or in (a file, a phone nearby, and from Plenty Connect). `internet`: the app may use the Wi-Fi (Calculator
/// can't). `connect`: the app has Plenty Connect; without it the warning doesn't mention Plenty Connect details, a
/// bring-in takes none (`plenty_backup::everything::offered` and `connect_after`), and there's no From Plenty Connect
/// (Plenty Core 0.34.1, plan 1.8: a backup copy the server keeps; shown once the app answers it,
/// `transfer::offer_from_connect`).
pub fn move_page(app: &str, internet: bool, connect: bool) -> Page {
    move_page_offering(app, internet, connect, Export::default())
}

/// Transfer between devices, its warning mentioning a password or Plenty Connect details only when the app's file
/// offers them ([`Export`]).
pub fn move_page_offering(app: &str, internet: bool, connect: bool, export: Export) -> Page {
    let warning = match (export.password, connect && export.connect) {
        (true, true) => "plenty_move_warning",
        (true, false) => "plenty_core_move_warning_no_connect",
        (false, true) => "plenty_core_move_warning_no_password",
        (false, false) => "plenty_core_move_warning_plain",
    };
    let mut out = vec![
        Row::Action {
            title: w("plenty_move_save"),
            info: Some(w("plenty_move_save_info")),
            id: "move_save",
            value: None,
            danger: false,
            icon: None,
        },
        Row::Action {
            title: w("plenty_move_share"),
            info: Some(w("plenty_move_share_info")),
            id: "move_share",
            value: None,
            danger: false,
            icon: None,
        },
    ];
    if internet {
        out.push(Row::Action {
            title: w("plenty_move_nearby"),
            info: Some(w("plenty_move_nearby_info")),
            id: "move_nearby",
            value: None,
            danger: false,
            icon: None,
        });
    }
    let mut inn = vec![Row::Action {
        title: w("plenty_move_from_file"),
        info: Some(w("plenty_move_from_file_info")),
        id: "move_from_file",
        value: None,
        danger: false,
        icon: None,
    }];
    if internet {
        inn.push(Row::Action {
            title: w("plenty_move_scan"),
            info: Some(w("plenty_move_scan_info")),
            id: "move_scan",
            value: None,
            danger: false,
            icon: None,
        });
    }
    if internet && connect && crate::transfer::from_connect_offered() {
        inn.push(Row::Action {
            title: w("plenty_core_backups_from_connect"),
            info: Some(w("plenty_core_backups_from_connect_info")),
            id: crate::transfer::FROM_CONNECT_ID,
            value: None,
            danger: false,
            icon: None,
        });
    }
    inn.push(Row::Note {
        text: w("plenty_move_note"),
    });
    Page {
        id: "move".into(),
        title: w("plenty_move_data"),
        description: fill("plenty_core_move_desc", &[app]),
        sections: vec![
            Section {
                label: None,
                rows: vec![
                    Row::Note {
                        text: fill(warning, &[app]),
                    },
                    Row::Note {
                        text: w("plenty_move_same_version"),
                    },
                ],
            },
            Section {
                label: Some(w("plenty_move_out")),
                rows: out,
            },
            Section {
                label: Some(w("plenty_core_move_in")),
                rows: inn,
            },
        ],
    }
}

/// Pair with your other phone (the Kotlin `PlentyPairActivity`'s page): show this phone's code, or scan the other's.
pub fn pair_page(app: &str) -> Page {
    Page {
        id: "pair".into(),
        title: w("plenty_sync_pair_title"),
        description: w("plenty_sync_pair_desc"),
        sections: vec![
            Section {
                label: None,
                rows: vec![Row::Note {
                    text: fill("plenty_sync_pair_intro", &[app]),
                }],
            },
            Section {
                label: None,
                rows: vec![
                    Row::Action {
                        title: w("plenty_sync_show_code"),
                        info: Some(w("plenty_sync_show_code_info")),
                        id: "pair_show",
                        value: None,
                        danger: false,
                        icon: None,
                    },
                    Row::Action {
                        title: w("plenty_sync_scan_code"),
                        info: Some(w("plenty_sync_scan_code_info")),
                        id: "pair_scan",
                        value: None,
                        danger: false,
                        icon: None,
                    },
                ],
            },
        ],
    }
}

/// The check both people make while pairing: (title, words with the six digits as "123 456", match, differs).
///
/// ```
/// let (_, body, _, _) = plenty_ui::settings::pair_check("Bob's phone", "123456");
/// assert!(body.contains("123 456") && body.contains("Bob's phone"));
/// ```
pub fn pair_check(name: &str, code: &str) -> (String, String, String, String) {
    let name = if name.is_empty() {
        w("plenty_sync_phone")
    } else {
        name.to_string()
    };
    let shown = if code.len() == 6 {
        format!(
            "{} {}",
            code.get(..3).unwrap_or(""),
            code.get(3..).unwrap_or("")
        )
    } else {
        code.to_string()
    };
    (
        w("plenty_sync_check_title"),
        fill("plenty_sync_check_body", &[&name, &shown]),
        w("plenty_sync_matches"),
        w("plenty_sync_differs"),
    )
}

/// One thing the app may ask the phone to allow (the Kotlin `PlentyPermissions.Need`): its words, why it's needed,
/// and whether it's allowed now (the shell knows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    /// What the shell asks for when tapped (`notifications`, `camera`...).
    pub id: &'static str,
    /// Its words.
    pub title: String,
    /// Why the app needs it, in plain words.
    pub why: String,
    /// Allowed now.
    pub allowed: bool,
}

/// One thing the app may ask for as a row: its words, Allowed or Not allowed on the right; tap to ask.
fn need_row(n: &Need) -> Row {
    Row::Action {
        title: n.title.clone(),
        info: Some(n.why.clone()),
        id: n.id,
        value: Some(w(if n.allowed {
            "plenty_perm_allowed"
        } else {
            "plenty_perm_not_allowed"
        })),
        danger: false,
        icon: None,
    }
}

/// Android's own permissions page for this app, last on the Permissions page.
fn android_permissions() -> Section {
    Section {
        label: Some(w("plenty_notifications_android_label")),
        rows: vec![Row::Action {
            title: w("plenty_permissions_system"),
            info: Some(w("plenty_permissions_system_info")),
            id: "android_permissions",
            value: None,
            danger: false,
            icon: Some("shield"),
        }],
    }
}

/// A labelled group of things the app may ask for (Clock's "So alarms always ring" and "For the extras").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedGroup {
    /// The small label above its card.
    pub label: String,
    /// What's in it, in order.
    pub needs: Vec<Need>,
}

/// The Permissions page in labelled sections (Clock handover §8.12): each thing with why it's needed in a short line
/// under it and Allowed or Not allowed on the right (tap to ask, or open Android's page), then an optional note card
/// ("Clock never asks for your location, contacts, microphone or files."), then Android's own page. Empty groups are
/// left out.
///
/// ```
/// use plenty_ui::settings::{permissions_grouped, Need, NeedGroup};
/// let p = permissions_grouped(&[NeedGroup { label: "So alarms always ring".into(), needs: vec![Need {
///     id: "exact_alarms", title: "Alarms and reminders".into(), why: "So alarms ring on the minute".into(),
///     allowed: false }] }], Some("Clock never asks for your location.".into()));
/// let row = p.sections[0].rows[0].shown_row();
/// assert_eq!((row.line.as_str(), row.value.as_str()), ("So alarms ring on the minute", "Not allowed"));
/// ```
pub fn permissions_grouped(groups: &[NeedGroup], note: Option<String>) -> Page {
    let mut sections: Vec<Section> = groups
        .iter()
        .filter(|g| !g.needs.is_empty())
        .map(|g| Section {
            label: Some(g.label.clone()).filter(|l| !l.is_empty()),
            rows: g.needs.iter().map(|n| need_row(n).lined(&n.why)).collect(),
        })
        .collect();
    if sections.is_empty() && note.is_none() {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note {
                text: w("plenty_perm_none"),
            }],
        });
    }
    if let Some(text) = note.filter(|n| !n.trim().is_empty()) {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note { text }],
        });
    }
    sections.push(android_permissions());
    Page {
        id: ids::PERMISSIONS.into(),
        title: w("plenty_section_permissions"),
        description: w("plenty_perm_desc"),
        sections,
    }
}

/// The Permissions page: each thing the app may ask for, allowed or not (tap to ask), then Android's own page.
pub fn permissions(needs: &[Need], more: Vec<Row>) -> Page {
    let rows: Vec<Row> = needs.iter().map(need_row).collect();
    let mut sections = Vec::new();
    if rows.is_empty() && more.is_empty() {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note {
                text: w("plenty_perm_none"),
            }],
        });
    }
    if !rows.is_empty() {
        sections.push(Section { label: None, rows });
    }
    if !more.is_empty() {
        sections.push(Section {
            label: None,
            rows: more,
        });
    }
    sections.push(android_permissions());
    Page {
        id: ids::PERMISSIONS.into(),
        title: w("plenty_section_permissions"),
        description: w("plenty_perm_desc"),
        sections,
    }
}

/// Scheduled backups' settings, as the Backups page shows them (the Kotlin `PlentyBackups.rows`).
#[derive(Debug, Clone)]
pub struct Backups {
    /// The folder's name, if one is chosen.
    pub folder: Option<String>,
    /// How often: "OFF", "DAILY", "WEEKLY".
    pub every: String,
    /// The backup password is set.
    pub password: bool,
    /// Joined to Plenty Connect (the copy there is offered).
    pub joined: bool,
    /// A copy goes to Plenty Connect.
    pub to_connect: bool,
    /// When the last backup was (ms), or 0.
    pub last: i64,
    /// Now (ms).
    pub now: i64,
    /// The last backup's problem, in plain words.
    pub problem: Option<String>,
    /// How many are kept in the folder (`plenty_backup::schedule::default_keep`: 7 a day, 4 a week, or the person's).
    pub keep: usize,
}

/// How many backups the Keep row offers (the same as `plenty_backup::schedule::KEEP_CHOICES`).
pub const BACKUP_KEEP_CHOICES: [usize; 7] = [2, 3, 4, 5, 7, 10, 14];

/// The Backups page.
pub fn backups(b: &Backups) -> Page {
    let mut rows = vec![
        Row::Action {
            title: w("plenty_backups_folder"),
            info: Some(w("plenty_backups_folder_info")),
            id: "backup_folder",
            value: Some(
                b.folder
                    .clone()
                    .unwrap_or_else(|| w("plenty_backups_folder_none")),
            ),
            danger: false,
            icon: None,
        },
        Row::Choice {
            title: w("plenty_core_backups_how_often"),
            info: Some(fill("plenty_backups_every_info", &[&b.keep.to_string()])),
            key: "every",
            options: vec![
                (Value::Text("OFF".into()), w("plenty_backups_off")),
                (Value::Text("DAILY".into()), w("plenty_backups_daily")),
                (Value::Text("WEEKLY".into()), w("plenty_backups_weekly")),
            ],
            chosen: Value::Text(if ["DAILY", "WEEKLY"].contains(&b.every.as_str()) {
                b.every.clone()
            } else {
                "OFF".into()
            }),
        },
        Row::Choice {
            title: w("plenty_core_backups_keep"),
            info: Some(w("plenty_core_backups_keep_info")),
            key: "keep",
            options: BACKUP_KEEP_CHOICES
                .iter()
                .map(|n| {
                    (
                        Value::Int(*n as i64),
                        fill("plenty_core_backups_keep_value", &[&n.to_string()]),
                    )
                })
                .collect(),
            chosen: Value::Int(b.keep as i64),
        },
        Row::Toggle {
            title: w("plenty_backup_password"),
            info: Some(w("plenty_backup_password_info")),
            key: "plenty_backup_password",
            on: b.password,
            summary: None,
        },
    ];
    if b.joined {
        rows.push(Row::Toggle {
            title: w("plenty_backups_to_connect"),
            info: Some(w("plenty_core_backups_connect_info")),
            key: "to_connect",
            on: b.to_connect,
            summary: None,
        });
    }
    let when = b.problem.clone().unwrap_or_else(|| {
        if b.last == 0 {
            w("plenty_backups_never")
        } else {
            ago(b.last, b.now)
        }
    });
    rows.push(Row::Action {
        title: w("plenty_backups_now"),
        info: Some(w("plenty_backups_now_info")),
        id: "backup_now",
        value: Some(when),
        danger: false,
        icon: None,
    });
    Page {
        id: ids::BACKUPS.into(),
        title: w("plenty_backups"),
        description: w("plenty_backups_desc"),
        sections: vec![Section { label: None, rows }],
    }
}

/// Where Sync now is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncNow {
    /// Nothing happening (or it finished a while ago).
    Idle,
    /// Syncing.
    Syncing,
    /// Just finished.
    Synced,
    /// Just failed, with why.
    Failed(String),
}

/// How the link to the server is encrypted (`plenty_connect_encrypted_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encrypted {
    /// Encrypted, the server's key checked.
    Yes,
    /// Encrypted, the key not checked.
    Unchecked,
    /// Not encrypted.
    No,
    /// Joined before encryption: join again.
    Rejoin,
}

/// What the Plenty Connect page shows (from the client and the app).
#[derive(Debug, Clone)]
pub struct Connect {
    /// The app's own words under the title, if any.
    pub description: Option<String>,
    /// A first note (apps that sync only their settings say so).
    pub note: Option<String>,
    /// Joined.
    pub joined: bool,
    /// Joined before encryption, key unchecked: must join again.
    pub needs_rejoin: bool,
    /// The household's name.
    pub server: Option<String>,
    /// Your name there.
    pub person: Option<String>,
    /// This phone's name there.
    pub device: Option<String>,
    /// The home address.
    pub home: Option<String>,
    /// The away address.
    pub away: Option<String>,
    /// The address that answered last (the client's `last_worked`), for the quiet line saying which one is in use
    /// (Plenty Core 0.34.9, the Standard 5.0.0 §7); `None` before the first answer.
    pub in_use: Option<String>,
    /// How the link is encrypted.
    pub encrypted: Encrypted,
    /// When the last sync was (ms), or 0.
    pub last_sync: i64,
    /// Now (ms).
    pub now: i64,
    /// The last sync's problem, as it came.
    pub last_problem: Option<String>,
    /// Sync now's state.
    pub sync_now: SyncNow,
    /// Why nothing can go yet, if something's in the way.
    pub waiting_for: Option<String>,
    /// How often to sync, in minutes.
    pub every: i64,
    /// What this app sends: (kind, its words, on).
    pub kinds: Vec<(String, String, bool)>,
    /// What never leaves this phone, in the app's words ("Alarm sounds", "This phone's Home Assistant address"),
    /// shown as the "Stays on this phone" note under What this app sends (Plenty Core 0.11.0); empty for none.
    pub stays_here: Vec<String>,
    /// Another Plenty app here is joined: (your name, the household's name).
    pub welcome_back: Option<(String, String)>,
}

/// The quiet line under the addresses saying which one is in use (Plenty Core 0.34.9), when one has answered.
fn in_use_line(c: &Connect) -> Option<String> {
    let used = c.in_use.as_deref()?.trim();
    let same = |a: &Option<String>| a.as_deref().is_some_and(|a| a.trim() == used);
    if same(&c.home) {
        Some(w("plenty_core_server_in_use_home"))
    } else if same(&c.away) {
        Some(w("plenty_core_server_in_use_away"))
    } else {
        None
    }
}

/// The "Stays on this phone" note, when there's anything to list.
fn stays_note(stays: &[String]) -> Option<Row> {
    if stays.is_empty() {
        None
    } else {
        Some(Row::Note {
            text: format!(
                "{}: {}.",
                w("plenty_core_stays_here"),
                crate::days::and_list(stays)
            ),
        })
    }
}

/// "5 minutes ago" (Android's own words for these are the phone's; these are close).
pub fn ago(then: i64, now: i64) -> String {
    let mins = (now - then).max(0) / 60_000;
    if mins < 1 {
        return w("plenty_just_now");
    }
    let (n, unit) = if mins < 60 {
        (mins, "minute")
    } else if mins < 24 * 60 {
        (mins / 60, "hour")
    } else {
        (mins / (24 * 60), "day")
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// A sync's problem in plain words: the usual network troubles said simply, anything else as it came.
pub fn plain_problem(problem: &str) -> String {
    let p = problem.to_lowercase();
    let any = |list: &[&str]| list.iter().any(|x| p.contains(x));
    if any(&[
        "unknownhost",
        "unable to resolve host",
        "connectexception",
        "econnrefused",
        "failed to connect",
        "network is unreachable",
        "no route to host",
        "connection refused",
        "enetunreach",
    ]) {
        w("plenty_connect_problem_offline")
    } else if any(&["sockettimeout", "timed out", "timeout"]) {
        w("plenty_connect_problem_slow")
    } else if any(&["sslhandshake", "sslexception", "certpath", "certificate"]) {
        w("plenty_connect_problem_secure")
    } else {
        problem.chars().take(300).collect()
    }
}

/// How often to sync, in words.
pub fn interval_name(minutes: i64) -> String {
    w(match minutes {
        30 => "plenty_connect_every_30",
        60 => "plenty_connect_every_60",
        360 => "plenty_connect_every_360",
        720 => "plenty_connect_every_720",
        1440 => "plenty_connect_every_1440",
        _ => "plenty_connect_every_15",
    })
}

/// The choices for how often to sync: Core's schedule's (Plenty Core 0.34.0, one list for the family).
pub const INTERVALS: &[i64] = plenty_sync::schedule::INTERVALS;

/// Join Plenty Connect, opening the one join flow ([`crate::join_start`]; tapped, it's
/// [`crate::shared::Tapped::Join`]).
fn join_row() -> Row {
    Row::Action {
        title: w("plenty_core_join_connect"),
        info: Some(w("plenty_core_join_where")),
        id: crate::join_start::JOIN_ID,
        value: None,
        danger: false,
        icon: Some("sync"),
    }
}

/// The Plenty Connect page, the same in every app (the Kotlin `ConnectPage`).
pub fn connect(c: &Connect) -> Page {
    let mut sections = Vec::new();
    if let Some(n) = c.note.as_ref().filter(|n| !n.trim().is_empty()) {
        sections.push(Section {
            label: None,
            rows: vec![Row::Note { text: n.clone() }],
        });
    }
    if !c.joined {
        if let Some((person, house)) = &c.welcome_back {
            let mut rows = vec![Row::Status {
                headline: fill("plenty_connect_welcome_back", &[person]),
                lines: vec![fill("plenty_connect_welcome_back_text", &[house])],
                problem: None,
                ok: true,
            }];
            rows.extend(c.kinds.iter().map(|(k, title, on)| {
                Row::Toggle {
                    title: title.clone(),
                    info: None,
                    key: "plenty_connect_sends",
                    on: *on,
                    summary: None,
                }
                .with_kind(k)
            }));
            rows.push(action(
                "plenty_connect_connect_this",
                "connect_this",
                Some("sync"),
            ));
            sections.push(Section { label: None, rows });
        }
        // one row, the one join flow (Plenty Core 0.33.0): it offers what's on the phone first, then Scan the QR
        // code and Paste a join link together, so the words never promise a button that isn't there
        sections.push(Section {
            label: c
                .welcome_back
                .as_ref()
                .map(|_| w("plenty_core_join_another")),
            rows: vec![
                Row::Note {
                    text: w("plenty_core_join_settings_how"),
                },
                join_row(),
            ],
        });
    } else {
        let syncing = c.sync_now == SyncNow::Syncing;
        let problem = match &c.sync_now {
            SyncNow::Syncing | SyncNow::Synced => None,
            SyncNow::Failed(p) => Some(plain_problem(p)),
            SyncNow::Idle => c.last_problem.as_deref().map(plain_problem),
        };
        let ok = problem.is_none() && c.last_sync > 0 && c.waiting_for.is_none();
        let headline = w(if syncing {
            "plenty_connect_syncing"
        } else if problem.is_some() {
            "plenty_connect_card_problem"
        } else if c.waiting_for.is_some() {
            // something waits on the person (a role, a permission): their step, not a fault, so its own heading
            // and the card's normal tone (Plenty Core 0.34.6; it read "Problem" on Talk's restore)
            "plenty_core_connect_waiting_you"
        } else if c.sync_now == SyncNow::Synced && c.last_sync > 0 {
            "plenty_connect_sync_done"
        } else if ok {
            "plenty_connect_card_ok"
        } else {
            "plenty_connect_card_waiting"
        });
        let server = c.server.clone().unwrap_or_else(|| "Plenty Connect".into());
        let mut lines = vec![fill(
            "plenty_connect_card_server",
            &[&server, c.person.as_deref().unwrap_or("")],
        )];
        if let Some(d) = &c.device {
            lines.push(fill("plenty_connect_card_device", &[d]));
        }
        let when = if c.last_sync == 0 {
            w("plenty_connect_never")
        } else {
            ago(c.last_sync, c.now)
        };
        lines.push(fill("plenty_connect_card_last", &[&when]));
        // what's waiting is one more line, never the problem line (that one is drawn in the problem tone)
        if problem.is_none() {
            lines.extend(c.waiting_for.clone());
        }
        let extra = problem.clone();
        sections.push(Section {
            label: None,
            rows: vec![Row::Status {
                headline,
                lines,
                problem: extra,
                ok,
            }],
        });
        if c.needs_rejoin {
            sections.push(Section {
                label: None,
                rows: vec![
                    Row::Note {
                        text: fill(
                            "plenty_connect_rejoin_note",
                            &[c.server.as_deref().unwrap_or(word("plenty_connect"))],
                        ),
                    },
                    join_row(),
                ],
            });
        }
        let now_value = match &c.sync_now {
            SyncNow::Syncing => Some(w("plenty_connect_syncing")),
            SyncNow::Synced => Some(w("plenty_connect_sync_done")),
            SyncNow::Failed(_) => Some(w("plenty_connect_card_problem")),
            SyncNow::Idle => None,
        };
        sections.push(Section {
            label: None,
            rows: vec![
                Row::Action {
                    title: w("plenty_connect_sync_now"),
                    info: None,
                    id: "sync_now",
                    value: now_value,
                    danger: false,
                    icon: None,
                },
                choice(
                    "plenty_connect_every",
                    "plenty_connect_every_info",
                    "sync_minutes",
                    INTERVALS
                        .iter()
                        .map(|m| (Value::Int(*m), interval_name(*m)))
                        .collect(),
                    Value::Int(if INTERVALS.contains(&c.every) {
                        c.every
                    } else {
                        15
                    }),
                ),
            ]
            .into_iter()
            // instant sync, Only on Wi-Fi and Only while charging (Plenty Core 0.35.0, C1 and C13), when the
            // shell has said what they are
            .chain(
                crate::sync_needs::get()
                    .iter()
                    .flat_map(crate::sync_needs::rows),
            )
            .collect(),
        });
        let enc = w(match c.encrypted {
            Encrypted::Rejoin => "plenty_connect_encrypted_rejoin",
            Encrypted::Yes => "plenty_connect_encrypted_yes",
            Encrypted::Unchecked => "plenty_connect_encrypted_unchecked",
            Encrypted::No => "plenty_connect_encrypted_no",
        });
        let (none_home, none_away) = (w("plenty_connect_none"), w("plenty_connect_public_none"));
        let mut rows = vec![
            // shown, not tapped: an action row with no action was a dead tap in every app joined to a server
            // (Talk's Household check, Screens 51075453403)
            Row::Fixed {
                title: w("plenty_connect_encrypted"),
                info: Some(w("plenty_connect_encrypted_info")),
                value: enc,
            },
            Row::Address {
                label: w("plenty_core_server_home"),
                value: c
                    .home
                    .clone()
                    .filter(|h| !h.trim().is_empty())
                    .unwrap_or(none_home),
            },
            Row::Address {
                label: w("plenty_core_server_away"),
                value: c
                    .away
                    .clone()
                    .filter(|h| !h.trim().is_empty())
                    .unwrap_or(none_away),
            },
        ];
        if let Some(line) = in_use_line(c) {
            rows.push(Row::Note { text: line });
        }
        sections.push(Section { label: None, rows });
        sections.push(Section {
            label: Some(w("plenty_connect_what_label")),
            rows: c
                .kinds
                .iter()
                .map(|(k, title, on)| {
                    Row::Toggle {
                        title: title.clone(),
                        info: None,
                        key: "plenty_connect_sends",
                        on: *on,
                        summary: None,
                    }
                    .with_kind(k)
                })
                .collect(),
        });
        // a note card of its own under the switches (Clock handover §6.2)
        sections.push(Section {
            label: None,
            rows: stays_note(&c.stays_here).into_iter().collect(),
        });
        sections.push(Section {
            label: None,
            rows: vec![
                Row::Action {
                    title: w("plenty_connect_leave"),
                    info: None,
                    id: "leave",
                    value: None,
                    danger: true,
                    icon: None,
                },
                Row::Action {
                    title: w("plenty_connect_leave_all"),
                    info: Some(w("plenty_connect_leave_all_info")),
                    id: "leave_all",
                    value: None,
                    danger: true,
                    icon: None,
                },
            ],
        });
    }
    Page {
        id: ids::CONNECT.into(),
        title: w("plenty_connect"),
        description: c
            .description
            .clone()
            .unwrap_or_else(|| w("plenty_connect_desc")),
        sections: sections
            .into_iter()
            .filter(|s| !s.rows.is_empty())
            .collect(),
    }
}

impl Row {
    /// A "what this app sends" switch carries its kind in its summary slot's place: kept in `info` as `kind:<k>`.
    fn with_kind(self, kind: &str) -> Row {
        match self {
            Row::Toggle {
                title,
                key,
                on,
                summary,
                ..
            } => Row::Toggle {
                title,
                info: Some(format!("kind:{kind}")),
                key,
                on,
                summary,
            },
            other => other,
        }
    }
}

/// What kind of row a [Shown] row is, for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Opens a page.
    Page = 0,
    /// A switch.
    Toggle = 1,
    /// A choice (opens a dialog of options).
    Choice = 2,
    /// An action.
    Action = 3,
    /// A colour.
    Colour = 4,
    /// Words only.
    Note = 5,
    /// The preview picture.
    Preview = 6,
    /// The Plenty Connect status card.
    Status = 7,
    /// An address, label above value.
    Address = 8,
    /// A value that can't be changed here ("Always on"), with its ⓘ.
    Fixed = 9,
}

/// A row as the screen draws it: plain values only.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// The kind.
    pub kind: Kind,
    /// Its words.
    pub title: String,
    /// The line under it (a switch's summary), or "".
    pub line: String,
    /// The value on the right, or "".
    pub value: String,
    /// A switch's state.
    pub on: bool,
    /// Red words.
    pub danger: bool,
    /// A colour row's colour.
    pub colour: u32,
    /// Its icon's name ([`crate::icons::svg`]), or "" for none.
    pub icon: String,
    /// It opens a page or a screen of its own, so it shows › (Plenty Core 0.11.0: the Recycle bin too).
    pub opens: bool,
    /// Its ⓘ words, for a [Kind::Fixed] row (the screen shows ⓘ and speaks them); "" otherwise.
    pub info: String,
}

impl Row {
    /// The row as the screen draws it.
    pub fn shown_row(&self) -> Shown {
        let base = Shown {
            kind: Kind::Note,
            title: self.title().to_string(),
            line: String::new(),
            value: String::new(),
            on: false,
            danger: false,
            colour: 0,
            icon: String::new(),
            opens: false,
            info: String::new(),
        };
        match self {
            Row::Page { icon, summary, .. } => Shown {
                kind: Kind::Page,
                icon: icon.to_string(),
                opens: true,
                line: summary.clone().unwrap_or_default(),
                ..base
            },
            Row::Toggle { on, summary, .. } => Shown {
                kind: Kind::Toggle,
                on: *on,
                line: summary.clone().unwrap_or_default(),
                ..base
            },
            Row::Choice { .. } => Shown {
                kind: Kind::Choice,
                value: self.shown().unwrap_or("").to_string(),
                ..base
            },
            Row::Action {
                value,
                danger,
                icon,
                id,
                ..
            } => Shown {
                kind: Kind::Action,
                value: value.clone().unwrap_or_default(),
                danger: *danger,
                icon: icon.map(str::to_string).unwrap_or_default(),
                opens: OPENS_A_SCREEN.contains(id),
                ..base
            },
            Row::Colour { chosen, .. } => Shown {
                kind: Kind::Colour,
                colour: *chosen,
                ..base
            },
            Row::Note { .. } => base,
            Row::Preview => Shown {
                kind: Kind::Preview,
                title: w("plenty_preview_title"),
                line: w("plenty_preview_card"),
                value: w("plenty_preview_button"),
                ..base
            },
            Row::Status {
                lines, problem, ok, ..
            } => {
                let mut all = lines.clone();

                all.extend(problem.clone());

                Shown {
                    kind: Kind::Status,
                    line: all.join("\n"),
                    on: *ok,
                    danger: problem.is_some(),
                    ..base
                }
            }

            Row::Address { value, .. } => Shown {
                kind: Kind::Address,
                value: value.clone(),
                ..base
            },
            Row::Fixed { value, info, .. } => Shown {
                kind: Kind::Fixed,
                value: value.clone(),
                info: info.clone().unwrap_or_default(),
                ..base
            },
            Row::Lined { line, row } => Shown {
                line: line.clone(),
                ..row.shown_row()
            },
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod hide_tests {
    use super::*;

    fn keys(p: &Page) -> Vec<String> {
        p.sections
            .iter()
            .flat_map(|s| &s.rows)
            .filter_map(|r| row_key(r).map(String::from))
            .collect()
    }

    fn format_page() -> Page {
        let rc = region::Choices::default();
        format(
            &Region::new(rc.clone(), "AU", None, None),
            &rc,
            (2026, 12, 23),
        )
    }

    #[test]
    fn every_format_row_name_is_on_the_format_page() {
        let on_page = keys(&format_page());
        for (name, key) in FORMAT_ROWS {
            assert!(
                on_page.iter().any(|k| k == key),
                "{name}: {key} isn't on Format"
            );
        }
        assert_eq!(on_page.len(), FORMAT_ROWS.len(), "a Format row has no name");
        for app in plenty_model::family::ROWS {
            for n in app.format.unwrap_or(&[]) {
                assert!(
                    FORMAT_ROWS.iter().any(|(m, _)| m == n),
                    "{}: {n}",
                    app.package
                );
            }
        }
    }

    #[test]
    fn format_description_names_only_the_groups_shown() {
        let all: Vec<&str> = FORMAT_ROWS.iter().map(|(_, k)| *k).collect();
        assert_eq!(format_description(&all), w("plenty_format_desc"));
        assert_eq!(format_description(&[]), w("plenty_format_desc"));
        let cases = [
            (vec!["plenty_region_units"], "How measurements are written."),
            (vec!["plenty_format_currency"], "How money is written."),
            (
                vec!["plenty_region_week"],
                "How dates and times are written.",
            ),
            (
                vec!["plenty_format_energy", "plenty_format_currency"],
                "How measurements and money are written.",
            ),
            (
                vec!["plenty_format_temperature", "plenty_region_date"],
                "How measurements, dates and times are written.",
            ),
            (
                vec!["plenty_format_currency", "plenty_region_hours"],
                "How money, dates and times are written.",
            ),
        ];
        for (keys, starts) in cases {
            let d = format_description(&keys);
            assert!(d.starts_with(starts), "{keys:?}: {d}");
            assert!(!d.starts_with("plenty_"), "{keys:?}: a word is missing");
        }
    }

    #[test]
    fn talk_shows_no_money_and_an_empty_section_goes() {
        let page = format_page();
        for pkg in [
            "org.plentysoftware.talk",
            "org.plentysoftware.phone.debug",
            "org.plentysoftware.messages",
            "org.plentysoftware.contacts",
            "org.plentysoftware.connect",
        ] {
            let shown = hide_unused(page.clone(), pkg);
            assert_eq!(
                keys(&shown),
                ["plenty_region_date", "plenty_region_hours"],
                "{pkg}"
            );
            assert_eq!(
                shown.sections.len(),
                1,
                "{pkg}: Measuring, left empty, goes"
            );
            assert_eq!(
                shown.description, "How dates and times are written. Each starts from your region.",
                "{pkg}: the description names only dates and times"
            );
        }
        assert_eq!(page.description, w("plenty_format_desc"));
        assert_eq!(hide_unused(page.clone(), ""), page);
        assert_eq!(hide_unused(page.clone(), "org.plentysoftware.notes"), page);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use crate::words::has;

    fn app() -> App {
        App {
            name: "Plenty Notes".into(),
            description: "Notes".into(),
            connect: true,
            other_sync: false,
            backups: true,
            bin: true,
            own: vec![],
            notifications: true,
            permissions: true,
            advanced: false,
            help_page: None,
            version: "1.0.0 (1)".into(),
            home_assistant: false,
            widgets: Vec::new(),
            bottom_bar: true,
            export: Default::default(),
        }
    }

    fn every_page() -> Vec<Page> {
        let c = Choices::default();
        let rc = region::Choices::default();
        let r = Region::new(rc.clone(), "AU", None, None);
        vec![
            main(&app()),
            make_it_yours(&c, &app(), 0x0F1F3A, 0x2FBF71),
            accessibility(&c, false),
            language(&rc, "AU"),
            format(&r, &rc, (2026, 12, 13)),
            privacy(true, 50_000, false, &[]),
            about(&app(), "GPL-3.0", &["Slint"]),
            your_data(vec![]),
        ]
    }

    #[test]
    fn every_default_is_one_of_its_choices() {
        // App lock's default Lock again after is on its page, and the page shows it as it is
        let after = crate::lock::Lock::default().after_ms;
        assert!(
            lock_after_choices().iter().any(|(v, _)| *v == after),
            "{after} ms"
        );
        // the clipboard's default (Privacy and security's Clear the clipboard) is one of its choices too
        let clear = crate::shared::Shared::default().clipboard_clear_ms;
        assert!(
            [0, 30_000, 60_000, 120_000, 300_000].contains(&clear),
            "{clear} ms"
        );
        let shown = |page: &Page| {
            page.sections[0]
                .rows
                .iter()
                .find(|r| matches!(r, Row::Choice { .. }))
                .and_then(|r| r.shown().map(str::to_string))
        };
        assert_eq!(
            shown(&privacy(true, after, false, &[])).as_deref(),
            Some("After 30 seconds")
        );
        // a stored value that isn't a choice is shown as itself, never the nearest
        assert_eq!(
            shown(&privacy(true, 50_000, false, &[])).as_deref(),
            Some("50 s")
        );
    }

    #[test]
    fn about_shows_the_app_version_then_plenty_cores() {
        let page = about(&app(), "GPL-3.0", &["Slint"]);
        let rows: Vec<(String, Option<String>)> = page.sections[0]
            .rows
            .iter()
            .take(2)
            .map(|r| match r {
                Row::Action { title, value, .. } => (title.clone(), value.clone()),
                _ => (String::new(), None),
            })
            .collect();
        assert_eq!(rows[0], ("App version".into(), Some(app().version)));
        assert_eq!(
            rows[1],
            ("Core version".into(), Some(crate::CORE_VERSION.into()))
        );
    }

    #[test]
    fn every_row_that_opens_something_shows_the_chevron() {
        // the look book's things found along the way: Recycle bin, Help and Send feedback had no ›
        let opens: Vec<(String, bool)> = main(&app())
            .sections
            .iter()
            .flat_map(|s| s.rows.iter())
            .map(|r| (r.title().to_string(), r.shown_row().opens))
            .collect();
        for key in [
            "plenty_bin",
            "plenty_help",
            "plenty_send_feedback",
            "plenty_about",
        ] {
            assert!(
                opens.contains(&(word(key).to_string(), true)),
                "{key} shows ›: {opens:?}"
            );
        }
    }

    #[test]
    fn the_main_page_is_in_the_fixed_order() {
        let titles: Vec<String> = main(&app())
            .sections
            .iter()
            .flat_map(|s| s.rows.iter().map(|r| r.title().to_string()))
            .collect();
        let want = [
            "plenty_connect",
            "plenty_your_data",
            "plenty_backups",
            "plenty_bin",
            "plenty_section_notifications",
            "plenty_section_permissions",
            "plenty_make_it_yours",
            "plenty_accessibility",
            "plenty_language",
            "plenty_format",
            "plenty_privacy",
            "plenty_help",
            "plenty_send_feedback",
            "plenty_about",
            "plenty_core_plenty_software",
        ];
        assert_eq!(
            titles,
            want.iter().map(|k| word(k).to_string()).collect::<Vec<_>>()
        );
        // an app without Plenty Connect skips it; Advanced only when there are real advanced settings
        let calc = App {
            connect: false,
            permissions: false,
            notifications: false,
            advanced: true,
            ..app()
        };
        assert_eq!(
            parts(&calc),
            vec![
                Part::YourData,
                Part::Look,
                Part::Privacy,
                Part::Advanced,
                Part::Help
            ]
        );
    }

    #[test]
    fn every_icon_a_page_names_is_there() {
        for p in every_page() {
            for r in p.sections.iter().flat_map(|s| &s.rows) {
                let icon = r.shown_row().icon;
                assert!(
                    icon.is_empty() || crate::icons::svg(&icon).is_some(),
                    "{} has no icon {icon}",
                    p.id
                );
            }
        }
        assert_eq!(
            main(&app())
                .sections
                .iter()
                .flat_map(|s| &s.rows)
                .filter(|r| r.shown_row().icon.is_empty())
                .count(),
            0,
            "every main-page row has an icon, as the Kotlin apps"
        );
    }

    #[test]
    fn every_word_on_every_page_is_a_kotlin_word() {
        for p in every_page() {
            assert!(!p.title.starts_with("plenty_"), "page title {}", p.title);
            for s in &p.sections {
                if let Some(l) = &s.label {
                    assert!(!l.starts_with("plenty_"), "label {l}");
                }
                for r in &s.rows {
                    assert!(
                        !r.title().starts_with("plenty_"),
                        "row {} on {}",
                        r.title(),
                        p.id
                    );
                    let shown = r.shown_row();
                    assert!(
                        !shown.line.starts_with("plenty_") && !shown.value.starts_with("plenty_"),
                        "{:?} on {}",
                        shown,
                        p.id
                    );
                    if let Row::Toggle { info, .. }
                    | Row::Choice { info, .. }
                    | Row::Action { info, .. } = r
                    {
                        assert!(
                            !info.as_deref().unwrap_or("").starts_with("plenty_"),
                            "info of {}",
                            r.title()
                        );
                    }
                    if let Row::Choice {
                        options, chosen, ..
                    } = r
                    {
                        assert!(
                            options.iter().any(|(v, _)| v == chosen),
                            "{} has its value among its choices",
                            r.title()
                        );
                    }
                }
            }
        }
        assert!(has("plenty_privacy_promise"));
    }

    fn connect_state(joined: bool) -> Connect {
        Connect {
            description: None,
            note: None,
            joined,
            needs_rejoin: false,
            server: Some("Home".into()),
            person: Some("Alice".into()),
            device: Some("Alice's phone".into()),
            home: Some("http://192.168.1.20:8787".into()),
            away: None,
            in_use: None,
            encrypted: Encrypted::Yes,
            last_sync: 1_000,
            now: 1_000 + 5 * 60_000,
            last_problem: None,
            sync_now: SyncNow::Idle,
            waiting_for: None,
            every: 15,
            kinds: vec![("notes".into(), "Notes".into(), true)],
            stays_here: vec!["The notes folder".into()],
            welcome_back: None,
        }
    }

    #[test]
    fn the_connect_page_says_which_address_is_in_use() {
        // the Standard 5.0.0 §7: a quiet line says which address is in use (Plenty Core 0.34.9)
        let at = |in_use: Option<&str>| {
            let p = connect(&Connect {
                away: Some("https://connect.example.com".into()),
                in_use: in_use.map(Into::into),
                ..connect_state(true)
            });
            p.sections
                .iter()
                .flat_map(|s| &s.rows)
                .find_map(|r| match r {
                    Row::Note { text } if text.starts_with("Using the") => Some(text.clone()),
                    _ => None,
                })
        };
        assert_eq!(
            at(Some("http://192.168.1.20:8787")).as_deref(),
            Some("Using the home address now")
        );
        assert_eq!(
            at(Some("https://connect.example.com")).as_deref(),
            Some("Using the away-from-home address now")
        );
        assert_eq!(at(None), None);
        assert_eq!(at(Some("https://elsewhere.example.com")), None);
    }

    #[test]
    fn what_clock_sends_four_kinds_and_its_stays_note() {
        let kinds = [
            ("alarm", "Alarms and groups"),
            ("timer", "Timers, saved timers and saved times"),
            ("city", "World clocks"),
            ("settings", "Clock's settings"),
        ];
        let p = connect(&Connect {
            kinds: kinds
                .iter()
                .map(|(k, t)| (k.to_string(), t.to_string(), *k != "city"))
                .collect(),
            stays_here: vec![
                "alarm and timer sounds".into(),
                "the holidays calendar".into(),
                "anything ringing right now".into(),
            ],
            ..connect_state(true)
        });
        let label = word("plenty_connect_what_label");
        let (si, sends) = p
            .sections
            .iter()
            .enumerate()
            .find(|(_, s)| s.label.as_deref() == Some(label))
            .unwrap();
        assert_eq!(sends.rows.len(), 4, "one switch per kind, and nothing else");
        for (r, (k, t)) in sends.rows.iter().zip(kinds) {
            assert_eq!(r.sends_kind(), Some(k));
            assert_eq!(r.title(), t);
            let shown = r.shown_row();
            assert_eq!(shown.kind, Kind::Toggle);
            assert_eq!(shown.on, k != "city");
        }
        // the note is a card of its own under the switches
        let note = &p.sections[si + 1];
        assert_eq!(note.label, None);
        assert!(
            matches!(&note.rows[..], [Row::Note { text }] if text == "Stays on this phone, never sent: alarm and timer sounds, the holidays calendar and anything ringing right now.")
        );
        // with nothing kept back there's no note card
        let none = connect(&Connect {
            stays_here: vec![],
            ..connect_state(true)
        });
        assert_eq!(none.sections.len(), p.sections.len() - 1);
        // other rows have no kind
        assert_eq!(p.sections[0].rows[0].sends_kind(), None);
    }

    #[test]
    fn always_on_and_lined_rows() {
        let r = always_on("Alarms and timers ringing", "Alarms ring through this.");
        assert_eq!(r.title(), "Alarms and timers ringing");
        assert_eq!(r.info(), Some("Alarms ring through this."));
        assert_eq!(r.shown(), Some("Always on"));
        let s = r.shown_row();
        assert_eq!(s.kind as i32, 9);
        assert!(!s.on && !s.opens);
        assert_eq!(always_on("x", "").info(), None);
        // a notifications page carries it like any row of the app's own
        let n = notifications_with(
            vec![make::section(
                Some("What Clock tells you about"),
                vec![
                    r.clone(),
                    make::toggle("Timers counting down", None, "timers", true, None),
                ],
            )],
            true,
            false,
        );
        assert_eq!(n.sections[0].rows[0], r);
        assert_eq!(n.sections.last().unwrap().rows[0].shown_row().icon, "bell");
        // a line under a choice or a switch
        let c = make::choice(
            "Upcoming alarm",
            None,
            "upcoming",
            vec![(Value::Int(120), "2 h before".into())],
            Value::Int(120),
        )
        .lined("With Turn off this time");
        let s = c.shown_row();
        assert_eq!(
            (s.kind, s.value.as_str(), s.line.as_str()),
            (Kind::Choice, "2 h before", "With Turn off this time")
        );
        assert!(matches!(
            c.base(),
            Row::Choice {
                key: "upcoming",
                ..
            }
        ));
        // lining twice keeps one line, the newest
        let twice = c.clone().lined("Again");
        assert!(
            matches!(&twice, Row::Lined { line, row } if line == "Again" && matches!(**row, Row::Choice { .. }))
        );
        let t = make::toggle("Vibrate", None, "vibrate", true, None).lined("Shakes too");
        assert_eq!(t.shown_row().line, "Shakes too");
        assert!(t.shown_row().on);
        // search finds a row by the line under it
        let page = make::page("n", "Notifications", "", vec![make::section(None, vec![c])]);
        assert_eq!(search(std::slice::from_ref(&page), "turn off").len(), 1);
        assert_eq!(search(&[page], "2 h before").len(), 0);
    }

    #[test]
    fn permissions_in_sections_with_their_reasons() {
        let need = |id, t: &str, why: &str, allowed| Need {
            id,
            title: t.into(),
            why: why.into(),
            allowed,
        };
        let p = permissions_grouped(
            &[
                NeedGroup {
                    label: "So alarms always ring".into(),
                    needs: vec![
                        need(
                            "notifications",
                            "Notifications",
                            "Alarms and timers ring through a notification",
                            true,
                        ),
                        need(
                            "battery",
                            "Battery",
                            "So battery saving never holds an alarm back",
                            false,
                        ),
                    ],
                },
                NeedGroup {
                    label: "Empty".into(),
                    needs: vec![],
                },
                NeedGroup {
                    label: "For the extras".into(),
                    needs: vec![need("calendar", "Calendar", "The next event", false)],
                },
            ],
            Some("Clock never asks for your location, contacts, microphone or files.".into()),
        );
        let labels: Vec<Option<&str>> = p.sections.iter().map(|s| s.label.as_deref()).collect();
        assert_eq!(
            labels,
            vec![
                Some("So alarms always ring"),
                Some("For the extras"),
                None,
                Some(word("plenty_notifications_android_label")),
            ]
        );
        let first = p.sections[0].rows[0].shown_row();
        assert_eq!(first.title, "Notifications");
        assert_eq!(first.line, "Alarms and timers ring through a notification");
        assert_eq!(first.value, word("plenty_perm_allowed"));
        assert_eq!(
            p.sections[0].rows[1].shown_row().value,
            word("plenty_perm_not_allowed")
        );
        assert!(matches!(
            p.sections[0].rows[1].base(),
            Row::Action { id: "battery", .. }
        ));
        assert!(
            matches!(&p.sections[2].rows[0], Row::Note { text } if text.starts_with("Clock never asks"))
        );
        // nothing at all says so
        let none = permissions_grouped(&[], None);
        assert!(matches!(&none.sections[0].rows[0], Row::Note { .. }));
        assert_eq!(none.sections.len(), 2);
    }

    #[test]
    fn stays_here_and_household_notes() {
        let p = connect(&connect_state(true));
        assert!(p.sections.iter().flat_map(|s| &s.rows).any(
            |r| matches!(r, Row::Note { text } if text == "Stays on this phone, never sent: The notes folder.")
        ));
        let n = notifications_with(vec![], true, true);
        assert!(
            matches!(&n.sections[0].rows[0], Row::Note { text } if text.starts_with("These are the household's settings"))
        );
    }

    #[test]
    fn the_connect_page_joined_and_not() {
        let p = connect(&connect_state(true));
        let Row::Status {
            headline,
            lines,
            ok,
            ..
        } = &p.sections[0].rows[0]
        else {
            panic!()
        };
        assert!(*ok);
        assert_eq!(headline, word("plenty_connect_card_ok"));
        assert!(
            lines
                .iter()
                .any(|l| l.contains("Home") && l.contains("Alice")),
            "{lines:?}"
        );
        assert!(
            lines.iter().any(|l| l.contains("5 minutes ago")),
            "{lines:?}"
        );
        let waiting = connect(&Connect {
            waiting_for: Some("120 texts are waiting.".into()),
            ..connect_state(true)
        });
        let Row::Status {
            headline,
            lines,
            problem,
            ok,
        } = &waiting.sections[0].rows[0]
        else {
            panic!()
        };
        // waiting is not a problem: its own heading, its words as a line, no problem tone
        assert_eq!(headline, word("plenty_core_connect_waiting_you"));
        assert!(problem.is_none() && !*ok);
        assert!(
            lines.iter().any(|l| l == "120 texts are waiting."),
            "{lines:?}"
        );
        let failed = connect(&Connect {
            sync_now: SyncNow::Failed("java.net.UnknownHostException: x".into()),
            ..connect_state(true)
        });
        let Row::Status { problem, ok, .. } = &failed.sections[0].rows[0] else {
            panic!()
        };
        assert!(!*ok);
        assert_eq!(
            problem.as_deref(),
            Some(word("plenty_connect_problem_offline"))
        );
        let out = connect(&Connect {
            welcome_back: Some(("Alice".into(), "Home".into())),
            ..connect_state(false)
        });
        // not joined: one Join Plenty Connect, opening the one join flow, and no words about a button that isn't
        // there (Plenty Core 0.33.0; the phone click-through found "with the button below" and no button)
        for page in [&out, &connect(&connect_state(false))] {
            let rows: Vec<&Row> = page.sections.iter().flat_map(|s| &s.rows).collect();
            assert!(rows.iter().any(|r| matches!(
                r,
                Row::Action { id, title, .. }
                    if *id == crate::join_start::JOIN_ID && title == word("plenty_core_join_connect")
            )));
            assert!(!rows.iter().any(|r| matches!(
                r,
                Row::Action {
                    id: "scan" | "paste",
                    ..
                }
            )));
            for r in &rows {
                if let Row::Note { text } = r {
                    assert!(!text.contains("button below"), "{text}");
                }
            }
            assert_eq!(
                crate::shared::Nav::default().tap(
                    rows.iter()
                        .find(|r| matches!(r, Row::Action { id, .. } if *id == crate::join_start::JOIN_ID))
                        .unwrap()
                ),
                crate::shared::Tapped::Join
            );
        }
        // joined, but it must join again: the same row
        let again = connect(&Connect {
            needs_rejoin: true,
            ..connect_state(true)
        });
        assert!(again
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .any(|r| matches!(r, Row::Action { id, .. } if *id == crate::join_start::JOIN_ID)));
        for page in [p, failed, out] {
            for r in page.sections.iter().flat_map(|s| &s.rows) {
                let s = r.shown_row();
                assert!(
                    !s.title.contains("plenty_")
                        && !s.line.contains("plenty_")
                        && !s.value.contains("plenty_"),
                    "{s:?}"
                );
            }
        }
        assert_eq!(ago(0, 59_000), word("plenty_just_now"));
        assert_eq!(ago(0, 3 * 3_600_000), "3 hours ago");
    }

    #[test]
    fn the_ways_to_sync() {
        let o = OtherSync {
            app: "Plenty Notes".into(),
            phone: true,
            folder: true,
            paired: vec![Paired {
                name: "Bob's phone".into(),
                last: 0,
                problem: None,
            }],
            running: false,
            folder_name: None,
            lock: "backup".into(),
            folder_last: 0,
            folder_problem: None,
            every: 60,
            now: 0,
        };
        for p in [other_sync(&o), phone_sync(&o), folder_sync(&o)] {
            assert!(
                !p.title.contains("plenty_")
                    && !p.description.contains("plenty_")
                    && !p.description.contains('%'),
                "{}",
                p.description
            );
            for r in p.sections.iter().flat_map(|s| &s.rows) {
                let s = r.shown_row();
                assert!(
                    !s.title.contains("plenty_")
                        && !s.value.contains("plenty_")
                        && !s.title.contains('%')
                        && !s.value.contains('%'),
                    "{s:?}"
                );
            }
        }
        assert_eq!(other_sync(&o).sections[0].rows.len(), 2);
    }

    #[test]
    fn the_move_page() {
        for p in [
            move_page("Plenty Notes", true, true),
            move_page("Plenty Calculator", false, false),
        ] {
            for r in p.sections.iter().flat_map(|s| &s.rows) {
                let s = r.shown_row();
                assert!(
                    !s.title.contains("plenty_") && !s.title.contains('%'),
                    "{s:?}"
                );
            }
            assert!(!p.description.contains('%'));
        }
        // From Plenty Connect only in an app with Plenty Connect that answers it (Plenty Core 0.34.1, plan 1.8)
        let from_connect = |p: Page| {
            p.sections
                .iter()
                .flat_map(|s| &s.rows)
                .any(|r| matches!(r, Row::Action { id, .. } if *id == "move_from_connect"))
        };
        assert!(!from_connect(move_page("x", true, true)));
        crate::transfer::offer_from_connect(true);
        assert!(from_connect(move_page("x", true, true)));
        assert!(!from_connect(move_page("x", true, false)));
        assert!(!from_connect(move_page("x", false, false)));
        crate::transfer::offer_from_connect(false);
        let said = |p: Page| {
            p.sections
                .iter()
                .flat_map(|s| &s.rows)
                .any(|r| matches!(r, Row::Note { text } if text.contains("Plenty Connect")))
        };
        assert!(said(move_page("x", true, true)));
        assert!(!said(move_page("x", false, false)));
        let password = |p: Page| {
            p.sections
                .iter()
                .flat_map(|s| &s.rows)
                .any(|r| matches!(r, Row::Note { text } if text.contains("password")))
        };
        assert!(password(move_page("x", true, true)));
        let none = Export {
            password: false,
            connect: false,
        };
        assert!(!said(move_page_offering("x", true, true, none)));
        assert!(!password(move_page_offering("x", true, true, none)));
        let connect_only = Export {
            password: false,
            connect: true,
        };
        assert!(said(move_page_offering("x", true, true, connect_only)));
        assert!(!password(move_page_offering("x", true, true, connect_only)));
        let choose = |p: Page| {
            p.sections
                .iter()
                .flat_map(|s| &s.rows)
                .find_map(|r| match r {
                    Row::Action {
                        id: "choose_export",
                        info,
                        ..
                    } => info.clone(),
                    _ => None,
                })
                .unwrap_or_default()
        };
        assert_eq!(
            choose(your_data(vec![])),
            word("plenty_data_choose_export_info")
        );
        let plain = choose(your_data_offering(vec![], none));
        assert!(!plain.contains("password") && !plain.contains("Plenty Connect"));
        assert!(!plain.contains("plenty_"));
        assert!(choose(your_data_offering(vec![], connect_only)).contains("Plenty Connect"));
        assert!(!move_page("x", false, false)
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .any(|r| r.title() == word("plenty_move_nearby")));
    }

    #[test]
    fn the_pair_page_and_check() {
        for r in pair_page("Plenty Notes")
            .sections
            .iter()
            .flat_map(|s| &s.rows)
        {
            assert!(!r.title().contains("plenty_") && !r.title().contains('%'));
        }
        let (t, b, y, n) = pair_check("", "654321");
        for s in [t, b.clone(), y, n] {
            assert!(!s.contains("plenty_") && !s.contains('%'), "{s}");
        }
        assert!(b.contains("654 321"));
    }

    #[test]
    fn permissions_page() {
        let p = permissions(
            &[Need {
                id: "camera",
                title: "Camera".into(),
                why: "To scan QR codes.".into(),
                allowed: false,
            }],
            vec![],
        );
        assert_eq!(
            p.sections[0].rows[0].shown(),
            Some(word("plenty_perm_not_allowed"))
        );
        let none = permissions(&[], vec![]);
        assert_eq!(none.sections[0].rows[0].title(), word("plenty_perm_none"));
        for r in none
            .sections
            .iter()
            .chain(&p.sections)
            .flat_map(|s| &s.rows)
        {
            assert!(!r.shown_row().title.contains("plenty_"));
        }
    }

    #[test]
    fn notifications_and_backups() {
        let n = notifications(vec![], true);
        assert_eq!(n.sections.len(), 1);
        assert_eq!(
            n.sections[0].rows[0].title(),
            word("plenty_notifications_system")
        );
        assert!(
            notifications(vec![], false).sections[0].rows[0].title()
                == word("plenty_notifications_none")
        );
        let b = backups(&Backups {
            folder: None,
            every: "DAILY".into(),
            password: true,
            joined: true,
            to_connect: false,
            last: 0,
            now: 0,
            problem: None,
            keep: 7,
        });
        assert!(b.sections[0]
            .rows
            .iter()
            .any(|r| r.shown() == Some("The newest 7")));
        for r in b.sections.iter().flat_map(|s| &s.rows) {
            let s = r.shown_row();
            assert!(
                !s.title.contains("plenty_") && !s.value.contains("plenty_"),
                "{s:?}"
            );
        }
        assert_eq!(
            b.sections[0].rows[1].shown(),
            Some(word("plenty_backups_daily"))
        );
    }

    #[test]
    fn format_opens_from_settings_only() {
        // the Standard 4.7.0 §8 puts Format in Look and feel; a second way in from Language and
        // region walked the same page twice (Plenty Core 0.34.1, Talk's Screens)
        let opens_format = |p: &Page| {
            p.sections
                .iter()
                .flat_map(|s| s.rows.iter())
                .filter(|r| r.title() == word("plenty_format"))
                .count()
        };
        let pages = every_page();
        assert_eq!(pages.iter().map(opens_format).sum::<usize>(), 1);
        assert_eq!(opens_format(&main(&app())), 1);
    }

    #[test]
    fn every_page_opens_from_one_row() {
        // the Standard places each page in one place; the screens walk takes a page met again by another way as
        // walked there (Plenty Core 0.34.1), so a second way in (as Format had) is caught here
        let mut seen: Vec<(String, String)> = Vec::new();
        let mut twice = Vec::new();
        for p in every_page() {
            for r in p.sections.iter().flat_map(|s| s.rows.iter()) {
                if let Row::Page { page, .. } = r.base() {
                    match seen.iter().find(|(_, id)| id == page) {
                        Some((from, _)) => twice.push(format!("{page}: from {from} and {}", p.id)),
                        None => seen.push((p.id.clone(), page.clone())),
                    }
                }
            }
        }
        assert!(twice.is_empty(), "{twice:?}");
    }

    #[test]
    fn search_finds_settings_on_any_page() {
        let pages = every_page();
        let found = search(&pages, "bold");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, ids::ACCESSIBILITY);
        assert!(search(&pages, "").is_empty());
        // a page's title finds its rows too, and the results keep them working
        let r = results(&pages, "privacy hide");
        assert_eq!(r.sections.len(), 1);
        assert!(matches!(r.sections[0].rows[0], Row::Toggle { .. }));
        let none = results(&pages, "zzzz");
        assert!(none.sections[0].rows[0].title().contains("zzzz"));
        assert!(!none.sections[0].rows[0].title().contains("plenty_"));
        assert!(!search(&pages, "contrast high").is_empty());
    }

    #[test]
    fn format_shows_the_regions_own() {
        let rc = region::Choices::default();
        let r = Region::new(rc.clone(), "US", None, None);
        let p = format(&r, &rc, (2026, 12, 13));
        let units = &p.sections[0].rows[0];
        assert!(
            units.shown().unwrap().contains(word("plenty_imperial")),
            "{:?}",
            units.shown()
        );
        // Energy: Calories as the United States' own, kilojoules once chosen
        let energy = &p.sections[0].rows[4];
        assert!(energy
            .shown()
            .unwrap()
            .contains(word("plenty_core_energy_cal")));
        let kj = region::Choices {
            energy: "kj".into(),
            ..region::Choices::default()
        };
        let p = format(&r, &kj, (2026, 12, 13));
        assert_eq!(
            p.sections[0].rows[4].shown().unwrap(),
            word("plenty_core_energy_kj")
        );
        assert_eq!(show_date("d MMMM yyyy", (2026, 12, 13)), "13 December 2026");
    }
}

/// Rows and sections from ready words, for an app's own Settings pages (Plenty Core 0.10.0).
///
/// ```
/// use plenty_ui::settings::{make, Value};
/// let page = make::page("calc_numbers", "Numbers and keys", "How answers show", vec![
///     make::section(Some("Numbers"), vec![make::toggle("Thousands marks", None, "grouping", true, Some("1,284,000 or 1284000"))]),
/// ]);
/// assert_eq!(page.sections[0].rows.len(), 1);
/// let _ = make::choice("Angles", Some("What sin takes"), "degrees", vec![(Value::Bool(true), "Degrees".into())], Value::Bool(true));
/// ```
pub mod make {
    use super::{Page, Row, Section, Value};

    /// A page.
    pub fn page(id: &str, title: &str, description: &str, sections: Vec<Section>) -> Page {
        Page {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            sections,
        }
    }

    /// A section, with a label or none.
    pub fn section(label: Option<&str>, rows: Vec<Row>) -> Section {
        Section {
            label: label.map(str::to_string),
            rows,
        }
    }

    /// A row that opens a page (on the main page, with its icon's name).
    pub fn opens(title: &str, icon: &'static str, page: &str) -> Row {
        Row::Page {
            title: title.into(),
            icon,
            page: page.into(),
            summary: None,
        }
    }

    /// A switch.
    pub fn toggle(
        title: &str,
        info: Option<&str>,
        key: &'static str,
        on: bool,
        summary: Option<&str>,
    ) -> Row {
        Row::Toggle {
            title: title.into(),
            info: info.map(str::to_string),
            key,
            on,
            summary: summary.map(str::to_string),
        }
    }

    /// One of a few choices.
    pub fn choice(
        title: &str,
        info: Option<&str>,
        key: &'static str,
        options: Vec<(Value, String)>,
        chosen: Value,
    ) -> Row {
        Row::Choice {
            title: title.into(),
            info: info.map(str::to_string),
            key,
            options,
            chosen,
        }
    }

    /// A row on a chooser screen (`ChooserScreen`; Wallet's "Scan the barcode" · "Point the camera at the card or
    /// ticket"): an accent icon (by name: Plenty Core's, or the app's own through `slint_glue!`), its name, and a
    /// line under it. Tapping it gives `id` back, as an action's.
    ///
    /// ```
    /// use plenty_ui::settings::{make, Kind};
    /// let r = make::chooser_row("Scan the barcode", "Point the camera at the card or ticket", "scan", "add_scan");
    /// let s = r.shown_row();
    /// assert_eq!((s.kind, s.icon.as_str(), s.line.as_str()), (Kind::Action, "scan", "Point the camera at the card or ticket"));
    /// assert!(matches!(r.base(), plenty_ui::settings::Row::Action { id: "add_scan", .. }));
    /// ```
    pub fn chooser_row(title: &str, line: &str, icon: &'static str, id: &'static str) -> Row {
        let row = Row::Action {
            title: title.into(),
            info: None,
            id,
            value: None,
            danger: false,
            icon: Some(icon),
        };
        if line.is_empty() {
            row
        } else {
            row.lined(line)
        }
    }

    /// Does something when tapped; `value` on the right; `danger` in red.
    pub fn action(
        title: &str,
        info: Option<&str>,
        id: &'static str,
        value: Option<&str>,
        danger: bool,
    ) -> Row {
        Row::Action {
            title: title.into(),
            info: info.map(str::to_string),
            id,
            value: value.map(str::to_string),
            danger,
            icon: None,
        }
    }

    /// A time of day (Budget's Remind me at): the time on the right in Format's 12 or 24-hour clock; tapping it
    /// gives `id` back, and the app opens the shared `TimePicker`. `minutes` is after midnight.
    ///
    /// ```
    /// use plenty_ui::settings::{make, Row};
    /// let r = make::time("Remind me at", None, "remind_at", 18 * 60, false);
    /// assert!(matches!(r, Row::Action { id: "remind_at", value: Some(ref v), .. } if v == "6:00 pm"));
    /// ```
    pub fn time(title: &str, info: Option<&str>, id: &'static str, minutes: u32, h24: bool) -> Row {
        let words = crate::pick::time_words(minutes / 60, minutes % 60, h24);
        action(title, info, id, Some(&words), false)
    }

    /// Words only.
    pub fn note(text: &str) -> Row {
        Row::Note { text: text.into() }
    }

    #[test]
    fn an_app_that_keeps_nothing_has_no_your_data() {
        let mut app = crate::actions::test_app();
        app.backups = false;
        app.bin = false;
        let p = crate::settings::main(&app);
        assert!(!p.sections.iter().flat_map(|s| &s.rows).any(
            |r| matches!(r, crate::settings::Row::Page { page, .. } if page == crate::settings::ids::YOUR_DATA)
        ));
    }
}
