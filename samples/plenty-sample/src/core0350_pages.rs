//! Plenty Core 0.35.0's pages and pieces in the sample (a test bench only): Plenty Connect's privacy pages (F1 to
//! F10) with made-up people (Alex, Sam, Jordan, Riley, Grandma June), the household defaults at joining, What's new
//! after an update and in full, the set-up steps, the health card and the storage meter.

use std::cell::RefCell;
use std::collections::HashMap;

use plenty_sync::privacy::{Ask, Emergency, Named, Reset, Role, Seen, SeenList};
use plenty_ui::privacy_pages::{self as pp, actions, ids, keys};
use plenty_ui::settings::{Page, Row, Section, Value};
use slint::{Color, Image, ModelRc, SharedString, VecModel};

use crate::{MeterPart, SampleWindow, WhatsNewRow};

/// The sample's page of Core 0.35.0's pages (Settings › Core 0.35.0 pages).
pub const PAGE: &str = "sample_0350";
/// Opens the pieces' screen.
pub const PIECES: &str = "sample_0350_pieces";
/// Applies a made-up household's defaults to a fresh install's settings, and says what changed.
pub const HOUSEHOLD: &str = "sample_0350_household";

/// A made-up now: 27 December 2026, 9:30 pm UTC.
const NOW: i64 = 1_798_407_000_000;
const DAY: i64 = 86_400_000;

thread_local! {
    static SET: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
}

/// Keeps one of the privacy pages' switches or choices (`plenty_privacy_…`); false for any other key.
pub fn set(key: &str, v: &Value) -> bool {
    if !key.starts_with("plenty_privacy_") {
        return false;
    }
    SET.with(|s| s.borrow_mut().insert(key.to_string(), v.clone()));
    true
}

fn get(key: &str) -> Option<Value> {
    SET.with(|s| s.borrow().get(key).cloned())
}

fn on(key: &str, default: bool) -> bool {
    match get(key) {
        Some(Value::Bool(b)) => b,
        _ => default,
    }
}

fn int(key: &str, default: i64) -> i64 {
    match get(key) {
        Some(Value::Int(i)) => i,
        _ => default,
    }
}

fn text(key: &str, default: &str) -> String {
    match get(key) {
        Some(Value::Text(t)) => t,
        _ => default.to_string(),
    }
}

/// Whether the sample draws page `id` here.
pub fn owns(id: &str) -> bool {
    id == PAGE || id.starts_with("plenty_privacy_")
}

/// Whether a tap on action `id` is answered here.
pub fn answers(id: &str) -> bool {
    id == PIECES || id == HOUSEHOLD || id.starts_with("plenty_privacy_")
}

fn jordan() -> Named {
    Named {
        person: "per_jordan01".into(),
        name: Some("Jordan".into()),
        days: int(keys::EMERGENCY_WAIT, 3),
    }
}

fn emergency() -> Emergency {
    Emergency {
        named: vec![jordan()],
        asks: vec![Ask {
            id: "emg_sample01".into(),
            by: "per_jordan01".into(),
            by_name: Some("Jordan".into()),
            at: NOW - DAY,
            until: NOW + 2 * DAY,
            status: "waiting".into(),
        }],
        for_me: vec![(
            Named {
                person: "per_june0001".into(),
                name: Some("Grandma June".into()),
                days: 7,
            },
            None,
        )],
        waits: vec![1, 3, 7, 14, 30],
        default_wait: 7,
    }
}

fn seen() -> SeenList {
    let one = |at: i64, kind: &str, name: &str, everyone: bool| Seen {
        at,
        kind: kind.into(),
        name: name.into(),
        by: "per_riley001".into(),
        by_name: Some("Riley".into()),
        everyone,
        password: false,
    };
    SeenList {
        seen: vec![
            one(NOW - 3_600_000, "contacts", "Contacts", false),
            one(NOW - DAY - 7_200_000, "all", "Everything", true),
        ],
        days: 90,
        limit: String::new(),
    }
}

fn reset() -> Reset {
    Reset {
        things: 6,
        people: 4,
        links: 2,
        phones: 2,
    }
}

fn kinds() -> Vec<pp::KeepKind> {
    vec![
        pp::KeepKind {
            title: "Texts".into(),
            key: "plenty_privacy_keep_texts",
            days: int("plenty_privacy_keep_texts", 0),
        },
        pp::KeepKind {
            title: "Call history".into(),
            key: "plenty_privacy_keep_calls",
            days: int("plenty_privacy_keep_calls", 0),
        },
    ]
}

/// The page `id` ([`owns`]).
pub fn page(id: &str) -> Page {
    match id {
        ids::ROLE => pp::role_page("Sam", Role::of(&text(keys::ROLE, "teen"))),
        ids::ROLES => pp::roles_page("Sam", Role::of(&text(keys::ROLE, "teen"))),
        ids::WHO_SEES => pp::who_sees_page(
            &[
                pp::SeenBy {
                    what: "My card".into(),
                    who: "Everyone at home · name and photo".into(),
                },
                pp::SeenBy {
                    what: "\"Family\" calendar".into(),
                    who: "Alex, Jordan and Riley".into(),
                },
            ],
            &[pp::SeenBy {
                what: "Contacts".into(),
                who: format!("Only you · {}", plenty_ui::format::count(2512)),
            }],
            &["Riley".into()],
        ),
        ids::WHO_SAW => pp::who_saw_page(&seen(), NOW, 0, false),
        ids::SAFETY => pp::safety_page(
            on(keys::RESET_SHARING, true),
            on(keys::RESET_PHONES, true),
            "",
        ),
        ids::KEEP => pp::keep_page(&kinds()),
        ids::CHILD => pp::child_page(
            "Sam",
            &pp::ChildLimits {
                reach: int(keys::CHILD_REACH, 1),
                block_unknown: on(keys::CHILD_BLOCK_UNKNOWN, true),
                apps: "7 of 18".into(),
                quiet: on(keys::CHILD_QUIET, false),
                quiet_words: "9 pm to 7 am".into(),
            },
        ),
        ids::EMERGENCY => pp::emergency_page(&emergency()),
        ids::EMERGENCY_PERSON => pp::emergency_person_page(&jordan(), &[1, 3, 7, 14, 30]),
        ids::CONSENT => pp::consent_page(),
        ids::MAP => pp::map_page(&[
            pp::Where {
                place: pp::Place::Phone,
                how: "Locked with this phone's key".into(),
                kinds: vec!["Texts".into(), "Contacts".into()],
            },
            pp::Where {
                place: pp::Place::Connect,
                how: "Encrypted at rest".into(),
                kinds: vec![],
            },
            pp::Where {
                place: pp::Place::Backups,
                how: "Your own backup file, locked".into(),
                kinds: vec![],
            },
        ]),
        ids::MAP_KIND => pp::map_kind_page(&pp::KindPlace {
            kind: "Texts".into(),
            line: "9,804 texts with 212 people".into(),
            phone: "All 9,804 · locked".into(),
            connect: "All · encrypted at rest".into(),
            backup: "Today 3:00 am".into(),
            who: "Only you".into(),
            kept: pp::keep_words(int("plenty_privacy_keep_texts", 0)),
        }),
        _ => {
            let mut connect = pp::connect_section(true);
            connect.rows.insert(
                1,
                Row::Page {
                    title: "Sam's role, as the admin picks it".into(),
                    icon: "people",
                    page: ids::ROLES.into(),
                    summary: None,
                },
            );
            connect.rows.insert(
                2,
                Row::Page {
                    title: "Sam's limits".into(),
                    icon: "timer",
                    page: ids::CHILD.into(),
                    summary: None,
                },
            );
            Page {
                id: PAGE.into(),
                title: "Core 0.35.0 pages".into(),
                description: "Privacy pages, household defaults and new pieces".into(),
                sections: vec![
                    connect,
                    Section {
                        label: Some("Foundations".into()),
                        rows: vec![
                            Row::Action {
                                title: "What's new, steps, health and storage".into(),
                                info: None,
                                id: PIECES,
                                value: None,
                                danger: false,
                                icon: Some("sparkle"),
                            },
                            Row::Action {
                                title: "Join a household with defaults".into(),
                                info: None,
                                id: HOUSEHOLD,
                                value: None,
                                danger: false,
                                icon: Some("home"),
                            },
                        ],
                    },
                ],
            }
        }
    }
}

/// Answers a tap on action `id` ([`answers`]): what an app would do, said in the message.
pub fn tapped(w: &SampleWindow, id: &str) {
    let said = match id {
        PIECES => {
            open(w);
            return;
        }
        HOUSEHOLD => {
            let hello = serde_json::json!({ "household": { "region": "AU", "defaults": {
                "timeFormat": "24", "firstDay": "monday", "currency": "AUD", "theme": "device" } } });
            let mut s = plenty_ui::shared::Shared::default();
            let changed = plenty_ui::household::at_join(&mut s, &hello);
            format!("Household defaults applied: {}", changed.join(", "))
        }
        actions::RESET => {
            let (title, words, _) = pp::reset_confirm(
                &reset(),
                on(keys::RESET_SHARING, true),
                on(keys::RESET_PHONES, true),
            );
            format!("{title} {words}")
        }
        actions::LEAVE => "Opens Plenty Connect's Leave this server".into(),
        actions::DOWNLOAD_ALL | actions::DOWNLOAD_KIND => "Downloads your own things".into(),
        actions::ASK_WHY => "Sends Riley a request in the Plenty Connect app".into(),
        actions::OPEN_SHARING => "Opens that thing's sharing".into(),
        actions::EMERGENCY_ADD => "Picks someone at home to name".into(),
        actions::EMERGENCY_REFUSE => "Said no: Jordan doesn't get access".into(),
        actions::EMERGENCY_ASK => "Asked for access to Grandma June's things".into(),
        actions::EMERGENCY_REMOVE => "Jordan is taken off emergency access".into(),
        actions::CHILD_APPS => "Picks the apps Sam has".into(),
        actions::MAP_PLACE => "How it's protected there is beside it".into(),
        other => format!("Not in the sample: {other}"),
    };
    w.set_message(said.into());
}

const NOTES: &str = r#"[
  {"version":"0.25.0","date":"27 December 2026","items":[
    {"icon":"share","title":"Share a contact","line":"Send a card to family, by QR code or as a file"},
    {"icon":"shield","title":"Safety reset","line":"Stop all your sharing at once"},
    {"icon":"eye-log","title":"Who saw what","line":"You're told when an admin downloads your things"},
    {"icon":"sparkle","title":"Simple mode","line":"Bigger and calmer, in Accessibility"},
    {"icon":"history","title":"Keep for…","line":"Choose how long each kind is kept"}]},
  {"version":"0.24.9","date":"23 December 2026","items":[
    {"icon":"sync","title":"Instant sync","line":"Changes reach your other phones straight away"}]},
  {"version":"0.24.8","date":"20 December 2026","items":[
    {"icon":"backup","title":"Back up now","line":"From Your data, any time"}]}
]"#;

fn icon(name: &str) -> Image {
    plenty_ui::icons::svg(name)
        .and_then(|b| Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

fn rows(list: Vec<plenty_ui::whats_new::ScreenRow>) -> ModelRc<WhatsNewRow> {
    ModelRc::new(VecModel::from(
        list.into_iter()
            .map(|r| WhatsNewRow {
                heading: r.heading,
                icon: icon(&r.icon),
                title: r.title.into(),
                line: r.line.into(),
            })
            .collect::<Vec<_>>(),
    ))
}

/// Opens the pieces' screen, everything on it made from Core's words.
pub fn open(w: &SampleWindow) {
    use plenty_ui::whats_new as wn;
    let notes = wn::parse(NOTES);
    let (current, seen) = ("0.25.0", "0.24.7");
    if let Some(v) = wn::this_version(&notes, current) {
        w.set_c35_new(rows(wn::after_rows(v)));
        w.set_c35_version(wn::version_line(v).into());
    }
    let skipped = wn::skipped(&notes, seen, current);
    w.set_c35_title(wn::title("Plenty sample").into());
    w.set_c35_skipped_title(wn::skipped_title(skipped.len()).into());
    w.set_c35_skipped_line(wn::skipped_line(&skipped).into());
    w.set_c35_skipped(rows(wn::every_row(
        &notes,
        current,
        seen,
        Some(skipped.as_slice()),
    )));
    w.set_c35_every(rows(wn::every_row(&notes, current, seen, None)));
    w.set_c35_every_title(plenty_ui::words::word("plenty_about_whats_new").into());
    let steps = plenty_ui::foundations::steps(2, &["Region", "Name", "Admin", "Done"]);
    w.set_c35_step(steps.step as i32);
    w.set_c35_step_words(steps.words.into());
    w.set_c35_step_spoken(steps.spoken.into());
    w.set_c35_step_names(ModelRc::new(VecModel::from(
        steps
            .names
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    )));
    w.set_c35_health(plenty_ui::foundations::health_headline(0).into());
    w.set_c35_health_lines(ModelRc::new(VecModel::from(vec![
        SharedString::from("5 people · 9 phones"),
        SharedString::from("Last backup today, 3:00 am"),
    ])));
    w.set_c35_live(plenty_ui::foundations::live_words(3).into());
    let m = plenty_ui::foundations::meter(
        &[
            ("Photos".into(), 612_000_000_000),
            ("Backups".into(), 240_000_000_000),
            ("Everything else".into(), 48_000_000_000),
        ],
        2_000_000_000_000,
    );
    let colours = [0x2D6A4F, 0xF2994A, 0x1F6FD1];
    w.set_c35_meter_summary(m.summary.into());
    w.set_c35_meter(ModelRc::new(VecModel::from(
        m.parts
            .into_iter()
            .enumerate()
            .map(|(i, p)| MeterPart {
                label: p.label.into(),
                value: p.value.into(),
                start: p.start,
                share: p.share,
                colour: if p.free {
                    Color::from_argb_u8(0, 0, 0, 0)
                } else {
                    Color::from_rgb_u8(
                        (colours.get(i).copied().unwrap_or(0x888888) >> 16) as u8,
                        (colours.get(i).copied().unwrap_or(0x888888) >> 8) as u8,
                        colours.get(i).copied().unwrap_or(0x888888) as u8,
                    )
                },
            })
            .collect::<Vec<_>>(),
    )));
    w.set_screen(60);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn every_page_here_has_its_id_and_words() {
        for id in [
            PAGE,
            ids::ROLE,
            ids::ROLES,
            ids::WHO_SEES,
            ids::WHO_SAW,
            ids::SAFETY,
            ids::KEEP,
            ids::CHILD,
            ids::EMERGENCY,
            ids::EMERGENCY_PERSON,
            ids::CONSENT,
            ids::MAP,
            ids::MAP_KIND,
        ] {
            assert!(owns(id));
            let p = page(id);
            assert_eq!(p.id, id);
            for r in p.sections.iter().flat_map(|s| &s.rows) {
                assert!(!r.title().starts_with("plenty_"), "{id}: {}", r.title());
            }
        }
        assert!(!owns("plenty_core_x") && !answers("sample_033"));
    }

    #[test]
    fn every_page_row_opens_a_page_here() {
        for id in [PAGE, ids::EMERGENCY, ids::MAP] {
            for r in page(id).sections.iter().flat_map(|s| &s.rows) {
                match r {
                    Row::Page { page: to, .. } => assert!(owns(to), "{to}"),
                    Row::Action { id: a, .. } => assert!(answers(a), "{a}"),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn switches_and_choices_are_kept() {
        assert!(set(keys::RESET_PHONES, &Value::Bool(false)));
        assert!(!on(keys::RESET_PHONES, true));
        assert!(!set("plenty_bold", &Value::Bool(true)));
        assert!(set(keys::ROLE, &Value::Text("child".into())));
        assert_eq!(page(ids::ROLE).title, "What a Child can do");
    }

    #[test]
    fn the_notes_parse() {
        let notes = plenty_ui::whats_new::parse(NOTES);
        assert_eq!(notes.len(), 3);
        assert_eq!(
            plenty_ui::whats_new::skipped(&notes, "0.24.7", "0.25.0").len(),
            2
        );
    }
}
