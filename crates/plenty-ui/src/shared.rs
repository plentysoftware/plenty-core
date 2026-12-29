//! The shared settings every app has, and the Settings controller (Plenty Core 0.10.0: until then each app carried
//! its own copy, as the sample did).
//!
//! - [`Shared`]: the person's look, accessibility and region choices, read and written by the Kotlin apps' own
//!   keys (`plenty_theme_mode`, `plenty_region_country`...), so the takeover, settings files and Move all agree.
//! - [`Nav`]: which Settings page is open, the search, and the choice dialog; it builds every shared page and asks
//!   the app only for its own.
//!
//! ```
//! use plenty_ui::shared::{Nav, Shared, Ctx};
//! use plenty_ui::settings::{ids, Value};
//! let mut s = Shared::default();
//! assert!(s.set("plenty_bold", &Value::Bool(true)));
//! assert!(!s.set("calc_degrees", &Value::Bool(true))); // the app's own: not Plenty Core's
//! let back = Shared::from_prefs(&s.to_prefs());
//! assert!(back.choices.bold);
//! let mut nav = Nav::default();
//! nav.open(ids::MAKE_IT_YOURS);
//! assert_eq!(nav.depth(), 1);
//! ```

use serde_json::{Map, Value as Json};

use crate::region::{self, Region};
use crate::settings::{self, ids, App, Kind, Page, Row, Section, Value};
use crate::theme::Choices;

/// The shared settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    /// Look and accessibility.
    pub choices: Choices,
    /// Language and region, Format.
    pub region: region::Choices,
    /// `show_checkmarks_on_switches`.
    pub switch_marks: bool,
    /// `plenty_secure_screen`: hide the app's screens from the recent apps view and screenshots. On in every app
    /// until the person has been asked once (Standard 3.1.0 §8.12; Declan, 14 December 2026).
    pub hide_screens: bool,
    /// `plenty_screenshots_asked`: the one-time "Allow screenshots in this app?" has been answered.
    pub screenshots_asked: bool,
    /// `plenty_screenshot_notice_off`: Do not show again was ticked on the screenshot notice (Plenty Core 0.34.7,
    /// [`crate::screenshots`]).
    pub screenshot_notice_off: bool,
    /// `plenty_use_recycle_bin`: deleted things wait 30 days in the bin (on), or go straight away (off).
    pub use_bin: bool,
    /// `plenty_share_privately` (the privacy round; starting values are Declan's answer P4): on.
    pub share_privately: bool,
    /// `plenty_plain_names`: on.
    pub plain_names: bool,
    /// `plenty_rough_location`: on.
    pub rough_location: bool,
    /// `plenty_clipboard_clear_ms`: 1 minute (0 is never).
    pub clipboard_clear_ms: i64,
    /// `plenty_private_notifications`: off.
    pub private_notifications: bool,
    /// `plenty_lock_exports`: off.
    pub lock_exports: bool,
    /// `plenty_offline`: off.
    pub offline: bool,
    /// `plenty_proxy`: "" (off), "orbot", or a proxy's address.
    pub proxy: String,
    /// `plenty_keep_for_days`: 0 (keep everything).
    pub keep_for_days: i64,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            choices: Choices::default(),
            region: region::Choices::default(),
            switch_marks: false,
            hide_screens: true,
            screenshots_asked: false,
            screenshot_notice_off: false,
            use_bin: true,
            share_privately: true,
            plain_names: true,
            rough_location: true,
            clipboard_clear_ms: 60_000,
            private_notifications: false,
            lock_exports: false,
            offline: false,
            proxy: String::new(),
            keep_for_days: 0,
        }
    }
}

impl Shared {
    /// Sets a shared setting by its key. False when the key isn't a shared one (it's the app's own).
    pub fn set(&mut self, key: &str, v: &Value) -> bool {
        let c = &mut self.choices;
        let int = |v: &Value| match v {
            Value::Int(i) => i32::try_from(*i).unwrap_or(0),
            _ => 0,
        };
        let colour = |v: &Value| match v {
            Value::Int(i) => Some((*i as u32) & 0x00FF_FFFF),
            _ => None,
        };
        let text = |v: &Value| match v {
            Value::Text(t) => t.chars().take(40).collect(),
            _ => String::new(),
        };
        let on = matches!(v, Value::Bool(true));
        match key {
            "plenty_theme_mode" => c.theme_mode = int(v).clamp(0, 3),
            "plenty_widget_style" => c.widget_style = int(v).clamp(0, 2),
            "plenty_accent_color" => c.accent = colour(v),
            "plenty_bar_color" => c.bar = colour(v),
            // Make it yours' Back to the app's own colours (Plenty Core 0.33.0: Nav::tap answers its row as this Set,
            // so every app's Set does it and none can miss it; Talk's went unanswered)
            RESET_COLOURS => {
                c.accent = None;
                c.bar = None;
            }
            "plenty_style" => c.style = int(v).clamp(0, 1),
            "plenty_true_black" => c.true_black = on,
            "plenty_band" => c.band = on,
            "plenty_family_colours" => c.family = on,
            "plenty_roundness" => c.roundness = int(v).clamp(0, 3),
            "plenty_density" => c.density = int(v).clamp(0, 2),
            "plenty_tab_labels" => c.tab_labels = int(v).clamp(0, 1),
            "font_size" => c.font_size = int(v).clamp(0, 3),
            "plenty_bold" => c.bold = on,
            "plenty_high_contrast" => c.high_contrast = on,
            "plenty_spacing" => c.spacing = on,
            "plenty_big_touch" => c.big_touch = on,
            "plenty_no_swiping" => c.no_swiping = on,
            "plenty_reduce_motion" => c.reduce_motion = on,
            "plenty_long_messages" => c.long_messages = on,
            // Simple mode and its lock (Plenty Core 0.35.0, C3): an app asks for the PIN first when
            // accessibility::needs_pin says so
            "plenty_simple_mode" => c.simple_mode = on,
            "plenty_simple_mode_locked" => c.simple_locked = on,
            "show_checkmarks_on_switches" => self.switch_marks = on,
            // switched off in Settings: that's the person's answer too, so it lasts (Plenty Core 0.35.1, C-T8: it was
            // back on at the next start, because the question still counted as unanswered)
            "plenty_secure_screen" => {
                self.hide_screens = on;
                if !on {
                    self.screenshots_asked = true;
                }
            }
            "plenty_screenshots_asked" => self.screenshots_asked = on,
            "plenty_screenshot_notice_off" => self.screenshot_notice_off = on,
            "plenty_use_recycle_bin" => self.use_bin = on,
            "plenty_share_privately" => self.share_privately = on,
            "plenty_plain_names" => self.plain_names = on,
            "plenty_rough_location" => self.rough_location = on,
            "plenty_clipboard_clear_ms" => {
                self.clipboard_clear_ms = match v {
                    Value::Int(i) => (*i).clamp(0, 3_600_000),
                    _ => 0,
                }
            }
            "plenty_private_notifications" => self.private_notifications = on,
            "plenty_lock_exports" => self.lock_exports = on,
            "plenty_offline" => self.offline = on,
            "plenty_proxy" => {
                self.proxy = match v {
                    Value::Text(t) => t.trim().chars().take(200).collect(),
                    _ => String::new(),
                }
            }
            "plenty_keep_for_days" => {
                self.keep_for_days = match v {
                    Value::Int(i) => (*i).clamp(0, 3650),
                    _ => 0,
                }
            }
            "plenty_region_country" => self.region.country = text(v),
            "plenty_region_units" => self.region.units = text(v),
            "plenty_format_temperature" => self.region.temperature = text(v),
            "plenty_format_currency" => self.region.currency = text(v),
            "plenty_region_date" => self.region.date = text(v),
            "plenty_region_hours" => self.region.hours = text(v),
            "plenty_region_week" => self.region.week = text(v),
            "plenty_format_thousands" => self.region.thousands = text(v),
            "plenty_format_energy" => self.region.energy = text(v),
            _ => return false,
        }
        true
    }

    /// From the shared settings file's values (the Kotlin `Prefs`, as `plenty_store::takeover` reads it, or as
    /// [`Shared::to_prefs`] wrote it). Keys it doesn't know are left for the app.
    pub fn from_prefs(p: &Map<String, Json>) -> Shared {
        let mut s = Shared::default();
        // a Kotlin app that never had it chosen followed the phone (`PlentyTheme.themeMode`'s default), as a new
        // install does from Plenty Core 0.35.0 (Use device default)
        if !p.contains_key("plenty_theme_mode") {
            s.choices.theme_mode = crate::theme::FOLLOW_PHONE;
        }
        for (k, v) in p {
            let value = match v {
                Json::Bool(b) => Value::Bool(*b),
                Json::Number(n) => Value::Int(n.as_i64().unwrap_or(0)),
                Json::String(t) => Value::Text(t.clone()),
                _ => continue,
            };
            s.set(k, &value);
        }
        // until the person has answered the question once, screenshots are off, an older app's choice included: only
        // the file's own "asked" counts, not an "off" read from it
        if p.get("plenty_screenshots_asked") != Some(&Json::Bool(true)) {
            s.screenshots_asked = false;
            s.hide_screens = true;
        }
        s
    }

    /// Whether to ask "Allow screenshots in this app?" now: the person tried one (Android 14 and newer say so) or
    /// opened Privacy and security (older phones), and hasn't been asked yet.
    pub fn ask_about_screenshots(&self) -> bool {
        !self.screenshots_asked && self.hide_screens
    }

    /// The person's answer to the one-time question: allow screenshots, or keep them off.
    pub fn answer_screenshots(&mut self, allow: bool) {
        self.screenshots_asked = true;
        self.hide_screens = !allow;
    }

    /// As the shared settings file's values, with the Kotlin apps' keys and kinds (colours as Android's ARGB ints).
    pub fn to_prefs(&self) -> Map<String, Json> {
        let c = &self.choices;
        let mut m = Map::new();
        let mut put = |k: &str, v: Json| {
            m.insert(k.to_string(), v);
        };
        put("plenty_theme_mode", c.theme_mode.into());
        put("plenty_widget_style", c.widget_style.into());
        if let Some(a) = c.accent {
            put(
                "plenty_accent_color",
                i64::from((0xFF00_0000 | a) as i32).into(),
            );
        }
        if let Some(b) = c.bar {
            put(
                "plenty_bar_color",
                i64::from((0xFF00_0000 | b) as i32).into(),
            );
        }
        put("plenty_style", c.style.into());
        put("plenty_true_black", c.true_black.into());
        put("plenty_band", c.band.into());
        put("plenty_family_colours", c.family.into());
        put("plenty_roundness", c.roundness.into());
        put("plenty_density", c.density.into());
        put("plenty_tab_labels", c.tab_labels.into());
        put("font_size", c.font_size.into());
        put("plenty_bold", c.bold.into());
        put("plenty_high_contrast", c.high_contrast.into());
        put("plenty_spacing", c.spacing.into());
        put("plenty_big_touch", c.big_touch.into());
        put("plenty_no_swiping", c.no_swiping.into());
        put("plenty_reduce_motion", c.reduce_motion.into());
        put("plenty_long_messages", c.long_messages.into());
        put("plenty_simple_mode", c.simple_mode.into());
        put("plenty_simple_mode_locked", c.simple_locked.into());
        put("show_checkmarks_on_switches", self.switch_marks.into());
        put("plenty_secure_screen", self.hide_screens.into());
        put("plenty_screenshots_asked", self.screenshots_asked.into());
        put(
            "plenty_screenshot_notice_off",
            self.screenshot_notice_off.into(),
        );
        put("plenty_use_recycle_bin", self.use_bin.into());
        put("plenty_share_privately", self.share_privately.into());
        put("plenty_plain_names", self.plain_names.into());
        put("plenty_rough_location", self.rough_location.into());
        put("plenty_clipboard_clear_ms", self.clipboard_clear_ms.into());
        put(
            "plenty_private_notifications",
            self.private_notifications.into(),
        );
        put("plenty_lock_exports", self.lock_exports.into());
        put("plenty_offline", self.offline.into());
        put("plenty_proxy", self.proxy.clone().into());
        put("plenty_keep_for_days", self.keep_for_days.into());
        let r = &self.region;
        for (k, v) in [
            ("plenty_region_country", &r.country),
            ("plenty_region_units", &r.units),
            ("plenty_format_temperature", &r.temperature),
            ("plenty_format_currency", &r.currency),
            ("plenty_region_date", &r.date),
            ("plenty_region_hours", &r.hours),
            ("plenty_region_week", &r.week),
            ("plenty_format_thousands", &r.thousands),
            ("plenty_format_energy", &r.energy),
        ] {
            if !v.is_empty() {
                put(k, Json::String(v.clone()));
            }
        }
        m
    }
}

/// What the shared pages need from the app and the phone.
#[derive(Debug, Clone)]
pub struct Ctx {
    /// The app's Settings description.
    pub app: App,
    /// The app's own colours.
    pub bar: u32,
    /// The app's own accent.
    pub accent: u32,
    /// The phone's region ("AU").
    pub phone_country: String,
    /// The first day of the week as the phone's calendar gives it for the region in use
    /// (`plenty_shell::phone::first_day`), or None for the table's.
    pub phone_first_day: Option<i32>,
    /// Today, for Format's examples.
    pub today: (i32, u32, u32),
    /// The app's licence.
    pub licence: String,
    /// The crates and projects About thanks.
    pub credits: Vec<String>,
    /// Whether the app may use the Wi-Fi (Move's phone nearby).
    pub internet: bool,
    /// Your data's own sections (the app's export and import cards).
    pub your_data: Vec<Section>,
    /// App lock: on, and Lock after (ms), for Privacy and security (plenty_ui::lock).
    pub lock: (bool, i64),
    /// Going online (Plenty Core 0.11.0): every website or service the app reaches, each a switch row (its key the
    /// app's own setting) with what it's for; empty for an app that never goes online.
    pub online: Vec<Row>,
    /// Joined to a Plenty Connect server (Plenty Core 0.34.8): with `app.connect`, what Going online says when the
    /// app reaches nothing else ([`settings::Reach`]). The Plenty Connect app itself sets it true.
    pub joined: bool,
    /// The privacy round (docs/PRIVACY-ROUND.md): which pieces the app turns on, Is this app genuine?, and What this
    /// app sent. `Default::default()` for none.
    pub privacy: crate::privacy::Privacy,
}

/// Which Settings page is open, the search, and the choice being made.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nav {
    /// The pages opened, main first (empty: the main page).
    pub stack: Vec<String>,
    /// What's typed in Search settings.
    pub query: String,
    /// The choice row a dialog is open for: its key and its options' values.
    pub choosing: Option<(String, Vec<Value>)>,
}

/// What [`Nav::header_icon`] gives on the main page: the header card shows the app's own icon.
pub const HEADER_APP_ICON: &str = "app";

/// The shared pages search goes through.
const SEARCHED: [&str; 8] = [
    ids::CONNECT,
    ids::MAKE_IT_YOURS,
    ids::ACCESSIBILITY,
    ids::LANGUAGE,
    ids::FORMAT,
    ids::PRIVACY,
    ids::ABOUT,
    ids::YOUR_DATA,
];

impl Nav {
    /// Opens a page on top; a page already open below goes back to it instead (the Back rule, Plenty Core 0.34.7:
    /// Back only ever goes up, and no page is ever stacked twice).
    pub fn open(&mut self, id: &str) {
        crate::pages::open(&mut self.stack, id.to_string());
    }

    /// Back a page. False on the main page (Back leaves Settings).
    pub fn back(&mut self) -> bool {
        if !self.query.is_empty() {
            self.query.clear();
            return true;
        }
        self.stack.pop().is_some()
    }

    /// How many pages deep (0: the main page).
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// The page on top. `own` builds the app's own pages (and any shared page the app builds itself, such as
    /// Plenty Connect or Permissions), or None for Plenty Core to build it. While searching, every page.
    pub fn page(&self, s: &Shared, cx: &Ctx, own: &dyn Fn(&str) -> Option<Page>) -> Page {
        if !self.query.trim().is_empty() {
            let mut all = vec![self.build(settings::ids::MAIN, s, cx, own)];
            let app_pages: Vec<&str> = cx
                .app
                .own
                .iter()
                .flat_map(|sec| &sec.rows)
                .filter_map(|r| match r {
                    Row::Page { page, .. } => Some(page.as_str()),
                    _ => None,
                })
                .collect();
            for id in SEARCHED.iter().copied().chain(app_pages) {
                if id == ids::CONNECT && !cx.app.connect {
                    continue;
                }
                all.push(self.build(id, s, cx, own));
            }
            return settings::results(&all, &self.query);
        }
        let id = self
            .stack
            .last()
            .map_or(settings::ids::MAIN, String::as_str);
        self.build(id, s, cx, own)
    }

    /// The icon for the page on top's header card (Plenty Core 0.11.0): the name of the row icon that opened it,
    /// [`HEADER_APP_ICON`] on the main page (the app's own icon), or "" while searching.
    pub fn header_icon(&self, s: &Shared, cx: &Ctx, own: &dyn Fn(&str) -> Option<Page>) -> String {
        if !self.query.trim().is_empty() {
            return String::new();
        }
        let Some(id) = self.stack.last() else {
            return HEADER_APP_ICON.to_string();
        };
        let parent = if self.stack.len() >= 2 {
            self.stack
                .get(self.stack.len() - 2)
                .map_or(settings::ids::MAIN, String::as_str)
        } else {
            settings::ids::MAIN
        };
        self.build(parent, s, cx, own)
            .sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find_map(|r| match r {
                Row::Page { icon, page, .. } if page == id => Some((*icon).to_string()),
                _ => None,
            })
            .unwrap_or_else(|| settings::icon_for_page(&cx.app, id))
    }

    fn build(&self, id: &str, s: &Shared, cx: &Ctx, own: &dyn Fn(&str) -> Option<Page>) -> Page {
        if let Some(p) = own(id) {
            return p;
        }
        // the shared rows this app has no use for, hidden (Plenty Core 0.34.3; the Standard 4.7.1)
        settings::hide_unused(self.build_shared(id, s, cx), &settings::app_package())
    }

    fn build_shared(&self, id: &str, s: &Shared, cx: &Ctx) -> Page {
        let name = cx.app.name.as_str();
        match id {
            ids::MAKE_IT_YOURS => settings::make_it_yours(
                &s.choices,
                &cx.app,
                s.choices.bar.unwrap_or(cx.bar),
                s.choices.accent.unwrap_or(cx.accent),
            ),
            ids::ACCESSIBILITY => settings::accessibility(&s.choices, s.switch_marks),
            ids::LANGUAGE => settings::language(&s.region, &cx.phone_country),
            ids::FORMAT => settings::format(
                &Region::new(s.region.clone(), &cx.phone_country, None, None)
                    .with_phone_first_day(cx.phone_first_day),
                &s.region,
                cx.today,
            ),
            ids::PRIVACY => {
                let mut p = with_privacy(
                    settings::privacy_reaching(
                        cx.lock.0,
                        cx.lock.1,
                        s.hide_screens,
                        &cx.online,
                        settings::Reach::of(cx.app.connect, cx.joined),
                    ),
                    crate::privacy::sections(&cx.privacy, s),
                );
                // Plenty Connect's privacy pages (Plenty Core 0.35.0, F1 to F10) for an app that syncs, before Our
                // promise; the app answers their pages in `own`
                if cx.app.connect {
                    let at = p.sections.len().saturating_sub(1);
                    p.sections
                        .insert(at, crate::privacy_pages::connect_section(cx.joined));
                }
                p
            }
            // Sharing asks first: built, dormant until Plenty 1.0 (F9), the same in every app
            crate::privacy_pages::ids::CONSENT => crate::privacy_pages::consent_page(),
            crate::privacy::SENT_PAGE => crate::privacy::sent_page(&cx.privacy),
            ids::ABOUT => {
                let credits: Vec<&str> = cx.credits.iter().map(String::as_str).collect();
                let mut about = settings::about(&cx.app, &cx.licence, &credits);
                if let (Some(row), Some(first)) = (
                    crate::privacy::genuine_row(&cx.privacy),
                    about.sections.first_mut(),
                ) {
                    first.rows.push(row);
                }
                about
            }
            ids::YOUR_DATA => crate::privacy::with_export_lock(
                settings::your_data_offering(cx.your_data.clone(), cx.app.export),
                &cx.privacy,
                s.lock_exports,
            ),
            "move" => {
                settings::move_page_offering(name, cx.internet, cx.app.connect, cx.app.export)
            }
            _ => settings::main(&cx.app),
        }
    }

    /// The row at section `s`, row `r` of the page on top.
    pub fn row(
        &self,
        sh: &Shared,
        cx: &Ctx,
        own: &dyn Fn(&str) -> Option<Page>,
        s: usize,
        r: usize,
    ) -> Option<Row> {
        self.page(sh, cx, own).sections.get(s)?.rows.get(r).cloned()
    }

    /// What tapping a row does. A row with a line under it ([Row::lined]) does what the row itself does.
    pub fn tap(&mut self, row: &Row) -> Tapped {
        let row = row.base();
        match row {
            // Help with an app's own help page is a row with › whose page is a web address: it opens in the
            // browser (it opened a page that isn't there: the main page's rows under Help's icon; the Notes Pixel
            // check, 15 Dec 2026)
            // and the app's own Help page (Plenty Core 0.33.0, crate::help::PAGE): the app shows HelpScreen
            Row::Page { page, .. } if page.contains("://") || page == crate::help::PAGE => {
                Tapped::Action("help".to_string())
            }
            Row::Page { page, .. } => {
                self.query.clear();
                self.open(page);
                Tapped::Opened
            }
            Row::Choice {
                key,
                options,
                title,
                chosen,
                ..
            } => {
                self.choosing = Some((
                    key.to_string(),
                    options.iter().map(|(v, _)| v.clone()).collect(),
                ));
                Tapped::Choose {
                    title: title.clone(),
                    options: options.iter().map(|(_, n)| n.clone()).collect(),
                    chosen: options.iter().position(|(v, _)| v == chosen).unwrap_or(0),
                }
            }
            Row::Toggle { key, on, .. } => Tapped::Set(key.to_string(), Value::Bool(!on)),
            // Your data's Transfer between devices opens its page (shared, so no app opens it itself)
            Row::Action { id: "move", .. } => {
                self.query.clear();
                self.open("move");
                Tapped::Opened
            }
            // Help's Plenty Software row opens plentysoftware.org itself, so no app needs a case for it (each app's
            // own `"plenty_software"` case, where it has one, is simply never reached; the audit of 17 Dec 2026 found
            // most apps had none, so the row did nothing)
            Row::Action { id, .. } if *id == crate::actions::PLENTY_SOFTWARE => {
                Tapped::Open(crate::actions::WEBSITE.to_string())
            }
            // Other ways to sync's two rows open their pages here, as Transfer does, so no app can leave them doing
            // nothing (seven apps did: the alignment findings, 17 Dec 2026); the pages are still the app's own
            // (`own(settings::PHONE)`, `own(settings::FOLDER)`), since only the app knows its pairs and folder
            Row::Action {
                id: "open_phone", ..
            } => {
                self.query.clear();
                self.open(settings::PHONE);
                Tapped::Opened
            }
            Row::Action {
                id: "open_folder", ..
            } => {
                self.query.clear();
                self.open(settings::FOLDER);
                Tapped::Opened
            }
            // Join Plenty Connect (Plenty Core 0.33.0): one tap kind the compiler asks every app to answer, with
            // `join_open` (crate::join_start), so no app keeps a join of its own (paste only, scan only, or none)
            Row::Action { id, .. } if *id == crate::join_start::JOIN_ID => Tapped::Join,
            // Back to the app's own colours: a Set every app already answers (shared.set, save, apply the look)
            Row::Action {
                id: "reset_colours",
                ..
            } => Tapped::Set(RESET_COLOURS.to_string(), Value::Bool(true)),
            // Transfer between devices' buttons and What's stored come as one kind of tap the compiler asks every app
            // to answer (Plenty Core 0.32.0), never as loose words an app can miss
            Row::Action { id, .. } => match crate::transfer::Move::from_id(id) {
                Some(m) => Tapped::Move(m),
                None => Tapped::Action(id.to_string()),
            },
            _ => match row.shown_row().kind {
                Kind::Colour => Tapped::Colour,
                _ => Tapped::Nothing,
            },
        }
    }

    /// The choice dialog's answer: the key and the value picked (None when cancelled).
    pub fn chose(&mut self, index: Option<usize>) -> Option<(String, Value)> {
        let (key, values) = self.choosing.take()?;
        let v = values.get(index?)?.clone();
        Some((key, v))
    }
}

/// What tapping a Settings row means for the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Tapped {
    /// A page opened: show it.
    Opened,
    /// Show the choice dialog.
    Choose {
        /// Its title.
        title: String,
        /// The options' names.
        options: Vec<String>,
        /// The one chosen now.
        chosen: usize,
    },
    /// A switch: set this.
    Set(String, Value),
    /// The app's (or a shared) action: do it.
    Action(String),
    /// Transfer between devices' buttons and Your data's What's stored (Plenty Core 0.32.0): do it (see
    /// [`crate::transfer`]). An app that already answers these as actions can pass them on:
    /// `Tapped::Move(m) => settings_action(…, m.id())`.
    Move(crate::transfer::Move),
    /// Open this address in the browser (the phone's `open_link`): a link row Plenty Core answers itself, such as
    /// Help's Plenty Software row (housekeeping-core, 17 Dec 2026). Apps answer it with `Tapped::Open(url) => phone.open_link(&url)`.
    Open(String),
    /// Settings › Plenty Connect's Join Plenty Connect (Plenty Core 0.33.0): open the one join flow,
    /// `join_open(&window, host)` from [`crate::join_glue!`] ([`crate::join_start`]).
    Join,
    /// A colour row: show the colour picker.
    Colour,
    /// Nothing.
    Nothing,
}

/// Privacy and security with the privacy round's sections: Going online's rows join the page's own Going online
/// (taking the place of "This app doesn't go online"), the rest go before Our promise. Public (Plenty Core 0.33.0)
/// for apps that build their own Privacy and security page (Recipes, Budget):
/// `with_privacy(settings::privacy(…), privacy::sections(&privacy, &shared))`.
pub fn with_privacy(mut page: Page, extra: Vec<Section>) -> Page {
    let online = crate::words::word("plenty_core_going_online").to_string();
    // the line for an app that reaches nothing else, whichever it is (Plenty Core 0.34.8: three)
    let nothing = [
        settings::Reach::Never.line(),
        settings::Reach::NotJoined.line(),
        settings::Reach::Household.line(),
    ];
    for sec in extra {
        if sec.label.as_deref() == Some(online.as_str()) {
            if let Some(own) = page
                .sections
                .iter_mut()
                .find(|s| s.label.as_deref() == Some(online.as_str()))
            {
                let intro = [
                    crate::words::word("plenty_core_going_online_info").to_string(),
                    crate::words::word("plenty_core_going_online_info_fixed").to_string(),
                ];
                let dropped = |t: &String| nothing.contains(t) || intro.contains(t);
                own.rows
                    .retain(|r| !matches!(r, Row::Note { text } if dropped(text)));
                own.rows.extend(sec.rows);
                // the first line again, for all the rows now there (a switch may have come with the privacy round's)
                let first = settings::going_online_intro(&own.rows);
                own.rows.insert(0, first);
                continue;
            }
        }
        let at = page.sections.len().saturating_sub(1);
        page.sections.insert(at, sec);
    }
    page
}

/// The setting Make it yours' Back to the app's own colours comes as ([`Nav::tap`]'s `Tapped::Set`, Plenty Core
/// 0.33.0): [`Shared::set`] takes the chosen accent and bar colours off. Not kept itself.
pub const RESET_COLOURS: &str = "plenty_reset_colours";

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn a_kotlin_app_with_no_theme_chosen_followed_the_phone() {
        let mut p = Map::new();
        p.insert("plenty_bold".into(), Json::Bool(true));
        assert_eq!(
            Shared::from_prefs(&p).choices.theme_mode,
            crate::theme::FOLLOW_PHONE
        );
        p.insert("plenty_theme_mode".into(), Json::from(crate::theme::BLACK));
        assert_eq!(
            Shared::from_prefs(&p).choices.theme_mode,
            crate::theme::BLACK
        );
        let back = Shared::from_prefs(&Shared::default().to_prefs());
        assert_eq!(
            back.choices.theme_mode,
            Shared::default().choices.theme_mode
        );
    }

    fn cx() -> Ctx {
        Ctx {
            app: App {
                name: "Plenty Calculator".into(),
                description: "Settings for Calculator".into(),
                connect: false,
                other_sync: false,
                backups: true,
                bin: true,
                own: vec![],
                notifications: false,
                permissions: false,
                advanced: false,
                help_page: None,
                version: "0.21.0".into(),
                home_assistant: false,
                widgets: vec![],
                bottom_bar: false,
                export: Default::default(),
            },
            bar: 0xB3471D,
            accent: 0xFF8A4C,
            phone_country: "AU".into(),
            phone_first_day: None,
            today: (2026, 12, 14),
            licence: "GPL-3.0".into(),
            credits: vec!["Slint".into()],
            internet: false,
            your_data: vec![],
            lock: (false, 0),
            online: vec![],
            joined: false,
            privacy: Default::default(),
        }
    }

    #[test]
    fn a_row_with_a_line_under_it_still_acts() {
        let mut nav = Nav::default();
        let row = crate::settings::make::chooser_row(
            "A backup (.zip)",
            "Adds what isn't here",
            "import",
            "from_zip",
        );
        assert_eq!(nav.tap(&row), Tapped::Action("from_zip".into()));
    }

    #[test]
    fn screenshots_start_off_and_are_asked_about_once() {
        let s = Shared::default();
        assert!(s.hide_screens && s.ask_about_screenshots());
        // an older app's "off" still starts hidden until the question is answered
        let mut p = Map::new();
        p.insert("plenty_secure_screen".into(), Json::Bool(false));
        let mut s = Shared::from_prefs(&p);
        assert!(s.hide_screens);
        s.answer_screenshots(true);
        assert!(!s.hide_screens && !s.ask_about_screenshots());
        let back = Shared::from_prefs(&s.to_prefs());
        assert!(!back.hide_screens, "the answer is kept");
    }

    #[test]
    fn hide_from_screenshots_switched_off_lasts() {
        let mut s = Shared::default();
        assert!(s.set("plenty_secure_screen", &Value::Bool(false)));
        assert!(!s.hide_screens && s.screenshots_asked && !s.ask_about_screenshots());
        let back = Shared::from_prefs(&s.to_prefs());
        assert!(!back.hide_screens, "still off at the next start");
        // switched back on, it stays on and isn't asked about again
        let mut on = back.clone();
        assert!(on.set("plenty_secure_screen", &Value::Bool(true)));
        let again = Shared::from_prefs(&on.to_prefs());
        assert!(again.hide_screens && !again.ask_about_screenshots());
    }

    #[test]
    fn header_icons_follow_the_row_that_opened_the_page() {
        let s = Shared::default();
        let mut nav = Nav::default();
        let own = |_: &str| -> Option<Page> { None };
        assert_eq!(nav.header_icon(&s, &cx(), &own), HEADER_APP_ICON);
        nav.open(ids::PRIVACY);
        assert_eq!(nav.header_icon(&s, &cx(), &own), "lock");
    }

    #[test]
    fn transfer_opens_its_page() {
        let mut nav = Nav::default();
        let row = Row::Action {
            title: "Transfer between devices".into(),
            info: None,
            id: "move",
            value: None,
            danger: false,
            icon: None,
        };
        assert!(matches!(nav.tap(&row), Tapped::Opened));
        assert_eq!(nav.stack.last().map(String::as_str), Some("move"));
    }

    #[test]
    fn other_ways_to_sync_open_their_pages() {
        let mut nav = Nav::default();
        nav.open(ids::OTHER_SYNC);
        let row = |id: &'static str| Row::Action {
            title: "Sync with another device".into(),
            info: None,
            id,
            value: Some("Off".into()),
            danger: false,
            icon: None,
        };
        assert_eq!(nav.tap(&row("open_phone")), Tapped::Opened);
        assert_eq!(nav.stack.last().map(String::as_str), Some(settings::PHONE));
        nav.back();
        assert_eq!(nav.tap(&row("open_folder")), Tapped::Opened);
        assert_eq!(nav.stack.last().map(String::as_str), Some(settings::FOLDER));
        // and the rows exactly as other_sync makes them (a row with a value and an ⓘ)
        let mut nav = Nav::default();
        let page = settings::other_sync(&settings::OtherSync {
            app: "Plenty Notes".into(),
            phone: true,
            folder: true,
            paired: vec![],
            running: false,
            folder_name: None,
            lock: "backup".into(),
            folder_last: 0,
            folder_problem: None,
            every: 60,
            now: 0,
        });
        for r in &page.sections[0].rows {
            assert_eq!(nav.tap(r), Tapped::Opened);
        }
    }

    #[test]
    fn transfers_buttons_and_whats_stored_come_as_moves() {
        use crate::transfer::Move;
        let mut nav = Nav::default();
        let page = settings::move_page("Plenty Notes", true, true);
        let mut got = Vec::new();
        for r in page.sections.iter().flat_map(|s| &s.rows) {
            if let Tapped::Move(m) = nav.tap(r) {
                got.push(m);
            }
        }
        assert_eq!(
            got,
            vec![
                Move::Save,
                Move::Share,
                Move::Nearby,
                Move::FromFile,
                Move::Scan
            ]
        );
        let stored = Row::Action {
            title: "What's stored".into(),
            info: None,
            id: "whats_stored",
            value: None,
            danger: false,
            icon: None,
        };
        assert_eq!(nav.tap(&stored), Tapped::Move(Move::WhatsStored));
        assert_eq!(Move::WhatsStored.id(), "whats_stored");
        // From Plenty Connect (Plenty Core 0.34.1), once the app answers it: an action, not a new move
        crate::transfer::offer_from_connect(true);
        let page = settings::move_page("Plenty Notes", true, true);
        let from_connect: Vec<Tapped> = page
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .map(|r| nav.tap(r))
            .filter(|t| matches!(t, Tapped::Action(_)))
            .collect();
        assert_eq!(
            from_connect,
            vec![Tapped::Action(crate::transfer::FROM_CONNECT_ID.to_string())]
        );
        crate::transfer::offer_from_connect(false);
    }

    #[test]
    fn back_to_the_apps_own_colours_is_answered_for_every_app() {
        let mut nav = Nav::default();
        let row = Row::Action {
            title: "Back to the app's own colours".into(),
            info: None,
            id: "reset_colours",
            value: None,
            danger: false,
            icon: None,
        };
        let Tapped::Set(key, v) = nav.tap(&row) else {
            panic!("a Set")
        };
        let mut s = Shared::default();
        s.set("plenty_accent_color", &Value::Int(0x123456));
        s.set("plenty_bar_color", &Value::Int(0x654321));
        assert!(s.set(&key, &v));
        assert_eq!((s.choices.accent, s.choices.bar), (None, None));
        assert!(!s.to_prefs().contains_key(RESET_COLOURS), "not kept itself");
    }

    #[test]
    fn an_apps_help_page_opens_in_the_browser() {
        let mut nav = Nav::default();
        let row = Row::Page {
            title: "Help".into(),
            icon: "help",
            page: "https://github.com/plentysoftware/plenty-notes#help".into(),
            summary: None,
        };
        assert_eq!(nav.tap(&row), Tapped::Action("help".into()));
        assert!(nav.stack.is_empty(), "no page opened");
    }

    #[test]
    fn the_plenty_software_row_opens_the_website_itself() {
        let mut nav = Nav::default();
        let main = settings::main(&crate::actions::test_app());
        let row = main
            .sections
            .iter()
            .flat_map(|s| s.rows.iter())
            .find(|r| matches!(r.base(), Row::Action { id, .. } if *id == crate::actions::PLENTY_SOFTWARE))
            .cloned()
            .unwrap();
        assert_eq!(
            nav.tap(&row),
            Tapped::Open("https://plentysoftware.org".into())
        );
        assert!(nav.stack.is_empty(), "no page opened");
        // an app that still asks the shared rules by its id gets the same answer
        assert_eq!(
            crate::actions::action(
                crate::actions::PLENTY_SOFTWARE,
                &crate::actions::test_app(),
                "16"
            ),
            Some(crate::actions::Do::Open(
                "https://plentysoftware.org".into()
            ))
        );
    }

    #[test]
    fn prefs_round_trip_with_the_kotlin_keys() {
        let mut s = Shared::default();
        s.set(
            "plenty_accent_color",
            &Value::Int(0xFFFF8A4Cu32 as i32 as i64),
        );
        s.set("plenty_theme_mode", &Value::Int(9));
        s.set("plenty_region_country", &Value::Text("DE".into()));
        assert_eq!(s.choices.accent, Some(0xFF8A4C));
        assert_eq!(s.choices.theme_mode, 3);
        let p = s.to_prefs();
        assert_eq!(p["plenty_accent_color"], (0xFFFF8A4Cu32 as i32) as i64);
        let back = Shared::from_prefs(&p);
        assert_eq!(back, s);
        // the Kotlin's Prefs.xml, as the takeover reads it
        let kotlin: Map<String, Json> = serde_json::from_str(r#"{"plenty_theme_mode":0,"plenty_bold":true,"plenty_region_units":"imperial","calc_thing":1}"#).unwrap();
        let k = Shared::from_prefs(&kotlin);
        assert_eq!(
            (
                k.choices.theme_mode,
                k.choices.bold,
                k.region.units.as_str()
            ),
            (0, true, "imperial")
        );
    }

    #[test]
    fn pages_search_and_choices() {
        let s = Shared::default();
        let cx = cx();
        let none = |_: &str| None;
        let mut nav = Nav::default();
        assert_eq!(nav.page(&s, &cx, &none).id, settings::ids::MAIN);
        // an app without Plenty Connect has no Connect row, and Move says nothing of it
        let main = nav.page(&s, &cx, &none);
        assert!(!main
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .any(|r| matches!(r, Row::Page { page, .. } if *page == ids::CONNECT)));
        nav.open(ids::MAKE_IT_YOURS);
        let p = nav.page(&s, &cx, &none);
        let (si, ri) = p
            .sections
            .iter()
            .enumerate()
            .find_map(|(i, x)| {
                x.rows
                    .iter()
                    .position(
                        |r| matches!(r, Row::Choice { key, .. } if *key == "plenty_theme_mode"),
                    )
                    .map(|r| (i, r))
            })
            .unwrap();
        let row = nav.row(&s, &cx, &none, si, ri).unwrap();
        let Tapped::Choose { options, .. } = nav.tap(&row) else {
            panic!("a choice")
        };
        assert!(options.len() >= 3);
        let (key, v) = nav.chose(Some(0)).unwrap();
        assert_eq!(key, "plenty_theme_mode");
        assert!(matches!(v, Value::Int(_)));
        assert!(nav.back());
        assert!(!nav.back());
        nav.query = "bold".into();
        assert!(!nav.page(&s, &cx, &none).sections.is_empty());
        // the app's own page wins
        let own = |id: &str| {
            (id == "calc_numbers").then(|| Page {
                id: "calc_numbers".into(),
                title: "Numbers and keys".into(),
                description: String::new(),
                sections: vec![],
            })
        };
        nav.query.clear();
        nav.open("calc_numbers");
        assert_eq!(nav.page(&s, &cx, &own).title, "Numbers and keys");
    }
}
