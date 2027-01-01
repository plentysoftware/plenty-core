//! The sample's Settings: the shared pages from plenty-ui, a page at a time, with a way back.

use plenty_ui::region::{self, Region};
use plenty_ui::settings::{self, App, Kind, Page, Row, Value};
use plenty_ui::theme::Choices;

/// Everything the sample's Settings reads and changes.
pub struct State {
    pub choices: Choices,
    pub region: region::Choices,
    pub switch_marks: bool,
    pub hide_screens: bool,
    /// Notifications' Things done (a switch that switched nothing before Plenty Core 0.34.1's screens check).
    pub things_done: bool,
    pub stack: Vec<String>,
    pub query: String,
    /// Phones paired in this run.
    pub paired: Vec<String>,
    /// What the real Plenty Connect client says, for the Plenty Connect page.
    pub connect: Option<settings::Connect>,
    /// The choice row a dialog is open for: (key, its options' values).
    pub choosing: Option<(&'static str, Vec<Value>)>,
}

pub fn app() -> App {
    App {
        name: "Plenty sample".into(),
        description: "How it looks and works".into(),
        connect: true,
        other_sync: true,
        backups: true,
        bin: true,
        own: vec![],
        notifications: true,
        permissions: true,
        advanced: false,
        help_page: None,
        version: "0.1 (sample)".into(),
        home_assistant: false,
        // Widgets, tiles and shortcuts (Plenty Core 0.35.2, C6): the sample's made-up widget and tile
        widgets: vec![plenty_ui::reach::row("Plenty sample")],
        bottom_bar: true,
        export: Default::default(),
    }
}

impl State {
    pub fn new() -> State {
        State {
            choices: Choices::default(),
            region: region::Choices::default(),
            switch_marks: false,
            hide_screens: false,
            things_done: true,
            stack: Vec::new(),
            query: String::new(),
            paired: Vec::new(),
            connect: None,
            choosing: None,
        }
    }

    /// The page on top.
    pub fn page(&self) -> Page {
        if !self.query.trim().is_empty() {
            let mut all = vec![settings::main(&app())];
            let keep = self.stack.clone();
            for id in [
                settings::ids::CONNECT,
                settings::ids::MAKE_IT_YOURS,
                settings::ids::ACCESSIBILITY,
                settings::ids::LANGUAGE,
                settings::ids::FORMAT,
                settings::ids::PRIVACY,
                settings::ids::ABOUT,
                settings::ids::YOUR_DATA,
            ] {
                let s = State {
                    stack: vec![id.to_string()],
                    query: String::new(),
                    paired: self.paired.clone(),
                    connect: self.connect.clone(),
                    choosing: None,
                    region: self.region.clone(),
                    choices: self.choices.clone(),
                    switch_marks: self.switch_marks,
                    hide_screens: self.hide_screens,
                    things_done: self.things_done,
                };
                all.push(s.page());
            }
            let _ = keep;
            return settings::results(&all, &self.query);
        }
        let id = self
            .stack
            .last()
            .map(String::as_str)
            .unwrap_or(settings::ids::MAIN);
        let app = app();
        let r = Region::new(self.region.clone(), "AU", None, None);
        match id {
            settings::ids::MAKE_IT_YOURS => settings::make_it_yours(
                &self.choices,
                &app,
                self.choices.bar.unwrap_or(0x0B4F6C),
                self.choices.accent.unwrap_or(0xF2994A),
            ),
            settings::ids::ACCESSIBILITY => {
                settings::accessibility(&self.choices, self.switch_marks)
            }
            settings::ids::LANGUAGE => settings::language(&self.region, "AU"),
            settings::ids::FORMAT => settings::format(&r, &self.region, (2026, 12, 13)),
            settings::ids::PRIVACY => settings::privacy(false, 0, self.hide_screens, &[]),
            settings::ids::ABOUT => settings::about(&app, "GPL-3.0", &["Slint"]),
            settings::ids::YOUR_DATA => settings::your_data(vec![]),
            "move" => settings::move_page("Plenty sample", true, true),
            "pair" => settings::pair_page("Plenty sample"),
            settings::ids::OTHER_SYNC | settings::PHONE | settings::FOLDER => {
                let o = settings::OtherSync {
                    app: "Plenty sample".into(),
                    phone: true,
                    folder: true,
                    paired: self
                        .paired
                        .iter()
                        .map(|n| settings::Paired {
                            name: n.clone(),
                            last: 0,
                            problem: None,
                        })
                        .collect(),
                    running: false,
                    folder_name: None,
                    lock: crate::sample_lock(),
                    folder_last: 0,
                    folder_problem: None,
                    every: 15,
                    now: 0,
                };
                match id {
                    settings::PHONE => settings::phone_sync(&o),
                    settings::FOLDER => settings::folder_sync(&o),
                    _ => settings::other_sync(&o),
                }
            }
            settings::ids::CONNECT => {
                settings::connect(&self.connect.clone().unwrap_or(settings::Connect {
                    description: None,
                    note: None,
                    joined: false,
                    needs_rejoin: false,
                    server: None,
                    person: None,
                    device: None,
                    home: None,
                    away: None,
                    in_use: None,
                    encrypted: settings::Encrypted::No,
                    last_sync: 0,
                    now: 0,
                    last_problem: None,
                    sync_now: settings::SyncNow::Idle,
                    waiting_for: None,
                    every: 15,
                    kinds: vec![("things".into(), "Things".into(), true)],
                    stays_here: vec![],
                    welcome_back: None,
                }))
            }
            settings::ids::PERMISSIONS => {
                let need = |id: &'static str, key: &str, perm: &str| settings::Need {
                    id,
                    title: plenty_ui::words::word(key).to_string(),
                    why: plenty_ui::words::word(&format!("{key}_why")).to_string(),
                    allowed: crate::system::has(perm),
                };
                // in sections, each with its reason under it (Plenty Clock's Permissions page)
                settings::permissions_grouped(
                    &[
                        settings::NeedGroup {
                            label: "So messages reach you".into(),
                            needs: vec![need(
                                "notifications",
                                "plenty_perm_notifications",
                                "android.permission.POST_NOTIFICATIONS",
                            )],
                        },
                        settings::NeedGroup {
                            label: "For the extras".into(),
                            needs: vec![need(
                                "camera",
                                "plenty_perm_camera",
                                "android.permission.CAMERA",
                            )],
                        },
                    ],
                    Some("The sample never asks for your location, contacts or microphone.".into()),
                )
            }
            // Your data › Backups (Plenty Core 0.34.3): the shared page, so its Back up now and backup password, which
            // Core answers, can be reached; it reopened Settings' main page before, which the walk took for a tap that
            // did nothing (sideways Backups "did nothing twice", Screens 51360360429)
            settings::ids::BACKUPS => settings::backups(&settings::Backups {
                folder: None,
                every: "OFF".into(),
                password: crate::SAMPLE_BACKUP_PASSWORD.load(std::sync::atomic::Ordering::Relaxed),
                joined: false,
                to_connect: false,
                last: 0,
                now: 0,
                problem: None,
                keep: 7,
            }),
            settings::ids::NOTIFICATIONS => settings::notifications_with(
                vec![
                    settings::make::section(
                        Some("Before a thing is due"),
                        vec![settings::make::choice(
                            "Reminder",
                            None,
                            "sample_reminder",
                            vec![
                                (Value::Int(0), "Off".into()),
                                (Value::Int(30), "30 min before".into()),
                            ],
                            Value::Int(30),
                        )
                        .lined("For things with a time set")],
                    ),
                    settings::make::section(
                        Some("What the sample tells you about"),
                        vec![
                            settings::always_on(
                                "Things due now",
                                "The sample tells you through this, so it can't be turned off here.",
                            ),
                            settings::make::toggle(
                                "Things done",
                                None,
                                "sample_done",
                                self.things_done,
                                None,
                            ),
                        ],
                    ),
                ],
                true,
                false,
            ),
            // Core 0.35.2's Widgets, tiles and shortcuts (Make it yours)
            id if crate::core0352::owns(id) => crate::core0352::page(id),
            // Core 0.35.0's privacy pages, with made-up people
            id if crate::core0350_pages::owns(id) => crate::core0350_pages::page(id),
            #[cfg(feature = "selftest")]
            SELFTEST_PAGE => selftest_page(),
            #[cfg(feature = "selftest")]
            CUT_OFF_PAGE => cut_off_page(),
            _ => {
                // the sample's own checks (a test bench only: no app has this)
                let mut p = settings::main(&app);
                p.sections.push(settings::Section {
                    label: Some("Sample checks".into()),
                    rows: vec![
                        settings::Row::Action {
                            title: "Share a test file".into(),
                            info: None,
                            id: "sample_share",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Send once: a note".into(),
                            info: None,
                            id: "sample_send_small",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Crash on purpose".into(),
                            info: Some(
                                "Closes the sample; open it again to see the crash note".into(),
                            ),
                            id: "sample_crash",
                            value: None,
                            danger: true,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Pick a date".into(),
                            info: None,
                            id: "sample_date",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Delete 3,000 made-up rows".into(),
                            info: None,
                            id: "sample_bulk",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Share a contact".into(),
                            info: None,
                            id: "sample_share_card",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "The screenshot notice".into(),
                            info: None,
                            id: "sample_screenshot_notice",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // a second screenshot while the notice is open (Plenty Core 0.34.8): the first notice must
                        // be answered Keep screenshots blocked, never Turn screenshots on
                        settings::Row::Action {
                            title: "The screenshot notice, twice".into(),
                            info: None,
                            id: "sample_screenshot_twice",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Mode picker".into(),
                            info: None,
                            id: "sample_picker",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Tool screen: Pay".into(),
                            info: None,
                            id: "sample_tool",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Clock pieces".into(),
                            info: None,
                            id: "sample_clock",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "To Do pieces".into(),
                            info: None,
                            id: "sample_todo",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Weather pieces".into(),
                            info: None,
                            id: "sample_weather",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Wallet pieces".into(),
                            info: None,
                            id: "sample_wallet",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Warranty pieces".into(),
                            info: None,
                            id: "sample_warranty",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Budget pieces".into(),
                            info: None,
                            id: "sample_budget",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Recipes pieces".into(),
                            info: None,
                            id: "sample_recipes",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Camera pieces".into(),
                            info: None,
                            id: "sample_camera",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Voice Recorder pieces".into(),
                            info: None,
                            id: "sample_recorder",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Notes pieces".into(),
                            info: None,
                            id: "sample_notes",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Plants pieces".into(),
                            info: None,
                            id: "sample_plants",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        Row::Action {
                            title: "Core 0.33.0 pieces".into(),
                            info: None,
                            id: "sample_033",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // before Core 0.34.0 pieces: the screens walk comes back from that page's Server form with the
                        // keyboard maybe still up over the next row (the phones' first run tapped the keyboard)
                        Row::Action {
                            title: "People and calls".into(),
                            info: None,
                            id: "sample_people",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.0 (SEC-04): App lock's growing waits, worked out by Core on a made-up lock
                        Row::Action {
                            title: "App lock's waits".into(),
                            info: None,
                            id: "sample_lock_waits",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.0 (C4): a made-up store locked with this phone's data key, its files read
                        Row::Action {
                            title: "Lock the data on this phone".into(),
                            info: None,
                            id: "sample_data_lock",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        Row::Action {
                            title: "Core 0.34.0 pieces".into(),
                            info: None,
                            id: "sample_034",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.34.8's new look: its own row, so the walk's shards share it apart from the
                        // 0.34.0 pieces (already the longest)
                        Row::Action {
                            title: "Core 0.34.8 pieces".into(),
                            info: None,
                            id: "sample_0348",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.0's privacy pages and foundations: a page of their own
                        Row::Page {
                            title: "Core 0.35.0 pages".into(),
                            icon: "shield",
                            page: crate::core0350_pages::PAGE.into(),
                            summary: None,
                        },
                        // Plenty Core 0.35.1's Messages pieces: their own row
                        Row::Action {
                            title: "Core 0.35.1 pieces".into(),
                            info: None,
                            id: crate::core0351::ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.2's pieces: widgets' settings, statistics, the scanner frame, the
                        // form's round ×, the pages made to print and the safety page
                        Row::Action {
                            title: "Core 0.35.2 pieces".into(),
                            info: None,
                            id: crate::core0352::ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.2's Send my settings, its other side and the full-screen I'm OK
                        Row::Action {
                            title: "Core 0.35.2 settings and I'm OK".into(),
                            info: None,
                            id: crate::core0352_send::ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.3: a swipe row around a people row that holds (the walk's swipe check)
                        Row::Action {
                            title: "Swipe a row that holds".into(),
                            info: None,
                            id: crate::core0353::ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.3: the switching guide (X14) and one of its steps
                        Row::Action {
                            title: "Switching guide".into(),
                            info: None,
                            id: crate::core0353::GUIDE_ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.4: Settings › Set-up, rerun (K24) and Getting your things (the join-progress
                        // hook's card)
                        Row::Action {
                            title: "Set-up, rerun".into(),
                            info: None,
                            id: crate::core0354::RERUN_ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        Row::Action {
                            title: "Getting your things".into(),
                            info: None,
                            id: crate::core0354::GETTING_ROW,
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        Row::Action {
                            title: "Music pieces".into(),
                            info: None,
                            id: "sample_music",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        // Plenty Core 0.35.0's shell pieces
                        Row::Action {
                            title: "Emergency numbers".into(),
                            info: Some("What the phone counts, and whether blocking is paused".into()),
                            id: "sample_emergency",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        Row::Action {
                            title: "Push apps for instant sync".into(),
                            info: None,
                            id: "sample_push_apps",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        Row::Action {
                            title: "Look for TVs".into(),
                            info: Some("Casting, not yet tested on a real TV".into()),
                            id: "sample_tvs",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Share sheet".into(),
                            info: None,
                            id: "sample_share_sheet",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                        settings::Row::Action {
                            title: "Send once: a long recipe".into(),
                            info: None,
                            id: "sample_send_big",
                            value: None,
                            danger: false,
                            icon: None,
                        },
                    ],
                });
                if let Some(checks) = p.sections.last_mut() {
                    crate::core0350_sync::rows(&mut checks.rows);
                    selftest_rows(&mut checks.rows);
                }
                p
            }
        }
    }

    pub fn row(&self, s: usize, r: usize) -> Option<Row> {
        self.page().sections.get(s)?.rows.get(r).cloned()
    }

    /// Sets a setting by its key (the Kotlin apps' keys).
    pub fn set(&mut self, key: &str, v: &Value) {
        let c = &mut self.choices;
        let int = |v: &Value| match v {
            Value::Int(i) => *i as i32,
            _ => 0,
        };
        let text = |v: &Value| match v {
            Value::Text(t) => t.clone(),
            _ => String::new(),
        };
        let on = matches!(v, Value::Bool(true));
        match key {
            "plenty_theme_mode" => c.theme_mode = int(v),
            "plenty_widget_style" => c.widget_style = int(v),
            "plenty_accent_color" => c.accent = Some(int(v) as u32),
            "plenty_bar_color" => c.bar = Some(int(v) as u32),
            "plenty_style" => c.style = int(v),
            "plenty_true_black" => c.true_black = on,
            "plenty_band" => c.band = on,
            "plenty_family_colours" => c.family = on,
            "plenty_roundness" => c.roundness = int(v),
            "plenty_density" => c.density = int(v),
            "plenty_tab_labels" => c.tab_labels = int(v),
            "font_size" => c.font_size = int(v),
            "plenty_bold" => c.bold = on,
            "plenty_high_contrast" => c.high_contrast = on,
            "plenty_spacing" => c.spacing = on,
            "plenty_big_touch" => c.big_touch = on,
            "plenty_no_swiping" => c.no_swiping = on,
            "plenty_reduce_motion" => c.reduce_motion = on,
            "plenty_long_messages" => c.long_messages = on,
            "plenty_simple_mode" => c.simple_mode = on,
            "plenty_simple_mode_locked" => c.simple_locked = on,
            "show_checkmarks_on_switches" => self.switch_marks = on,
            "plenty_secure_screen" => self.hide_screens = on,
            "sample_done" => self.things_done = on,
            "plenty_region_country" => self.region.country = text(v),
            "plenty_region_units" => self.region.units = text(v),
            "plenty_format_temperature" => self.region.temperature = text(v),
            "plenty_format_currency" => self.region.currency = text(v),
            "plenty_region_date" => self.region.date = text(v),
            "plenty_region_hours" => self.region.hours = text(v),
            "plenty_region_week" => self.region.week = text(v),
            // Core 0.35.0's privacy pages' own switches and choices
            _ => {
                crate::core0350_pages::set(key, v);
            }
        }
    }

    pub fn kind_of(&self, s: usize, r: usize) -> Option<Kind> {
        self.row(s, r).map(|x| x.shown_row().kind)
    }
}

/// The screens check's self-test (`selftest` feature only: Screens' self-test run builds it, never a release): Settings
/// › Sample checks starts with a row that opens Android's settings and closes the sample, so the walk loses its place
/// on Settings itself, and Recovery self-test, a page with a button with no words, a second such row, and a row after
/// them. tools/screens.py with PLENTY_SCREENS_SELFTEST=1 passes only when it lists the three planted problems, comes
/// back after both rows and walks the rest (Plenty Core 0.33.0: every problem in one run).
///
/// Since Plenty Core 0.34.1 (track D): Recovery self-test's row after the planted ones makes the row under it drop out
/// of the page as the walk reaches it, which the walk must list as seen, never walked; and Cut-off rows self-test is
/// a page of rows longer than the screen, every one of which the walk must reach by scrolling, never by a tap below
/// its list.
#[cfg(feature = "selftest")]
pub const SELFTEST_PAGE: &str = "selftest";

/// The Cut-off rows self-test page (the `selftest` feature only).
#[cfg(feature = "selftest")]
pub const CUT_OFF_PAGE: &str = "selftest_cut_off";

/// How many rows Cut-off rows self-test has (tools/screens.py's `CUT_OFF_ROWS`).
#[cfg(feature = "selftest")]
const CUT_OFF_ROWS: usize = 16;

#[cfg(feature = "selftest")]
static DROPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Recovery self-test's row that drops out: gone from the page from now on (until the sample starts again).
#[cfg(feature = "selftest")]
pub fn drop_row() {
    DROPPED.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(feature = "selftest")]
fn selftest_rows(rows: &mut Vec<Row>) {
    rows.insert(
        0,
        Row::Action {
            title: "Self-test: open Android's settings and stay away".into(),
            info: None,
            id: "selftest_away",
            value: None,
            danger: false,
            icon: None,
        },
    );
    rows.insert(
        1,
        Row::Page {
            title: "Recovery self-test".into(),
            icon: "help",
            page: SELFTEST_PAGE.into(),
            summary: None,
        },
    );
    rows.insert(
        2,
        Row::Page {
            title: "Cut-off rows self-test".into(),
            icon: "help",
            page: CUT_OFF_PAGE.into(),
            summary: None,
        },
    );
}

#[cfg(not(feature = "selftest"))]
fn selftest_rows(_rows: &mut Vec<Row>) {}

#[cfg(feature = "selftest")]
fn selftest_page() -> Page {
    let action = |title: &str, id: &'static str| Row::Action {
        title: title.into(),
        info: None,
        id,
        value: None,
        danger: false,
        icon: None,
    };
    let mut rows = vec![
        // no words: a screen reader can't name it (a planted problem)
        action("", "selftest_nameless"),
        action("Self-test: stay away from this page too", "selftest_away"),
        // tapped, nothing happens at all (a planted problem: did nothing twice): a tap that
        // leaves every button in place must still fail when nothing changed (Plenty Core 0.34.1)
        action("Self-test: a button that does nothing", "selftest_dead"),
        // tapped, it stays off (a planted problem: did nothing twice): a switch that changes
        // nothing fails like a dead button
        Row::Toggle {
            title: "Self-test: a switch that won't switch".into(),
            info: None,
            key: "selftest_stuck",
            on: false,
            summary: None,
        },
        // and one stuck on: an on/off switch that stays on is a dead switch too, never a choice
        // already chosen (Android's Switch, Plenty Core 0.34.1)
        Row::Toggle {
            title: "Self-test: a switch stuck on".into(),
            info: None,
            key: "selftest_stuck_on",
            on: true,
            summary: None,
        },
        // tapped, it makes the row under it drop out (a planted problem: seen, never walked)
        action("Self-test: the row after", "selftest_after"),
    ];
    if !DROPPED.load(std::sync::atomic::Ordering::Relaxed) {
        rows.push(action(
            "Self-test: a row that drops out",
            "selftest_dropped",
        ));
    }
    Page {
        id: SELFTEST_PAGE.into(),
        title: "Recovery self-test".into(),
        description: "Rows the screens check must get past".into(),
        sections: vec![settings::Section { label: None, rows }],
    }
}

#[cfg(feature = "selftest")]
fn cut_off_page() -> Page {
    Page {
        id: CUT_OFF_PAGE.into(),
        title: "Cut-off rows self-test".into(),
        description: "More rows than the screen holds".into(),
        sections: vec![settings::Section {
            label: None,
            rows: (1..=CUT_OFF_ROWS)
                .map(|i| Row::Action {
                    title: format!("Cut-off row {i}"),
                    info: None,
                    id: "selftest_cut_off",
                    value: None,
                    danger: false,
                    icon: None,
                })
                .collect(),
        }],
    }
}
