//! Plenty Core 0.35.2's pieces in the sample (a test bench only, made-up data): a widget's own settings page with
//! its live preview (N2, T29), Widgets, tiles and shortcuts in Make it yours (C6), the statistics bars (T26), the
//! scanner frame (T18), a contact's form with the round × and the people row's round icon, the emergency sheet and
//! the admin's letter as they print (K15, K18), and the shared safety page (HEALTH-01).

use std::cell::RefCell;

use plenty_ui::printed::{EmergencySheet, Letter, LetterLine, SheetLine};
use plenty_ui::reach::{self, Tapped, Tile, Widget};
use plenty_ui::safety::{self, Safety, Source};
use plenty_ui::settings::Page;
use plenty_ui::stats::{self, BigNumber, Moment, Period};
use plenty_ui::viewfinder::{self, Found};
use plenty_ui::widget_look::{self, Behind, Colours, Corners, Look, Size, Style};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{
    FoundOutline, LetterLineData, SafetySource, SampleWindow, SheetGroupData, SheetLineData,
    StatBarRow, StatNumber, WidgetLook,
};

/// The sample's row (Settings › Core 0.35.2 pieces).
pub const ROW: &str = "sample_0352";

/// The sample's widget's row on Widgets, tiles and shortcuts, and its made-up tile's.
const WIDGET: &str = "sample_0352_widget";
const TILE: &str = "sample_0352_tile";

/// The sample's colours (as `crate::apply`).
const BAR: u32 = 0x0B4F6C;
const ACCENT: u32 = 0xF2994A;
/// The made-up wallpaper's middle colour (WidgetWallpaper's), as Android's WallpaperColors would say it.
const WALLPAPER: u32 = 0x152A45;

/// A made-up now: Sunday 27 December 2026, 00:00 UTC.
const NOW: i64 = 1_798_329_600_000;
const DAY: i64 = 86_400_000;

/// The widget sizes the sample offers, cells across and down.
const SIZES: [Size; 3] = [
    Size { across: 4, down: 1 },
    Size { across: 4, down: 2 },
    Size { across: 2, down: 2 },
];

/// One colour's choices (One colour): the sample's accent, a green and a purple.
const ONE: [u32; 3] = [0xF2994A, 0x2E7D5B, 0x6A4C93];

struct State {
    look: Look,
    size: usize,
    tile_added: bool,
    chosen: Vec<bool>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        look: Look::default(),
        size: 0,
        tile_added: false,
        chosen: Vec::new(),
    });
}

fn colour(rgb: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | (rgb & 0xFF_FFFF))
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn say(w: &SampleWindow, words: &str) {
    w.invoke_k2_say(words.into());
}

fn tile() -> Tile {
    Tile {
        id: TILE,
        name: "New thing".into(),
        what: "One tap opens a new thing in the sample.".into(),
        added: STATE.with(|s| s.borrow().tile_added),
    }
}

/// Whether the sample draws settings page `id` here (Widgets, tiles and shortcuts).
pub fn owns(id: &str) -> bool {
    id == reach::PAGE
}

/// Widgets, tiles and shortcuts, for the sample (Make it yours' row).
pub fn page(_id: &str) -> Page {
    let size = STATE.with(|s| s.borrow().size);
    let size = SIZES
        .get(size)
        .copied()
        .unwrap_or(Size { across: 4, down: 1 });
    reach::page(
        "Plenty sample",
        &[Widget {
            id: WIDGET,
            name: "Up next".into(),
            size: size.words(),
        }],
        &[tile()],
        &["New thing".to_string(), "Search".to_string()],
        Vec::new(),
        true,
    )
}

/// Whether a tap on action `id` is answered here.
pub fn answers(id: &str) -> bool {
    id == WIDGET || id == TILE
}

/// A tap on the page's rows: the widget opens its settings page; the tile asks first, as an app does before
/// Android's own add-tile prompt (the sample has no tile, so Add tile only marks it added). `again` draws the page
/// again once it changed.
pub fn tapped(w: &SampleWindow, id: &str, again: impl Fn(&SampleWindow) + 'static) {
    if id == WIDGET {
        open_widget(w);
        return;
    }
    let t = tile();
    match reach::tapped(&t, true) {
        Tapped::Added(words) | Tapped::Explain(words) => w.set_message(words.into()),
        Tapped::Ask => {
            let (title, words, ok) = reach::add_question(&t);
            let weak = w.as_weak();
            crate::open_confirm(w, &title, &words, &ok, "Cancel", false, move |yes| {
                let Some(w) = weak.upgrade() else { return };
                if yes {
                    STATE.with(|s| s.borrow_mut().tile_added = true);
                }
                w.set_message(reach::after_asking(&tile(), yes).into());
                again(&w);
            });
        }
    }
}

fn drawn(look: &Look) -> WidgetLook {
    let behind = Behind {
        wallpaper: Some(WALLPAPER),
        ..Behind::dark_theme(BAR, ACCENT)
    };
    let d = widget_look::draw(look, &behind);
    WidgetLook {
        fill: colour(d.fill),
        cover: d.cover,
        words: colour(d.words),
        quiet: colour(d.quiet),
        accent: colour(d.accent),
        edge: colour(d.edge.unwrap_or(d.fill)),
        has_edge: d.edge.is_some(),
        corner: d.corner,
    }
}

fn show_widget(w: &SampleWindow) {
    let (look, size) = STATE.with(|s| {
        let s = s.borrow();
        (s.look, s.size)
    });
    let size = SIZES
        .get(size)
        .copied()
        .unwrap_or(Size { across: 4, down: 1 });
    w.set_k2_look(drawn(&look));
    w.set_k2_styles(model(
        Style::ALL
            .iter()
            .map(|s| SharedString::from(s.name()))
            .collect(),
    ));
    w.set_k2_style(look.style.index() as i32);
    w.set_k2_style_line(widget_look::style_line(look.style).into());
    let l = widget_look::labels();
    w.set_k2_labels(model(
        [l.style, l.see_through, l.colours, l.size, l.corners, l.add]
            .into_iter()
            .map(SharedString::from)
            .collect(),
    ));
    w.set_k2_sees_through(look.style.sees_through());
    w.set_k2_see_through(f32::from(look.see_through));
    w.set_k2_see_words(look.see_through_words().into());
    w.set_k2_colours(look.colours.name("Plenty sample").into());
    w.set_k2_has_colours(look.style != Style::Clear);
    w.set_k2_size(size.words().into());
    w.set_k2_across(i32::from(size.across));
    w.set_k2_down(i32::from(size.down));
    w.set_k2_corners(look.corners.name().into());
    w.set_k2_names(look.names);
    w.set_k2_preview(look.spoken("Up next", "Plenty sample").into());
}

fn change(w: &SampleWindow, f: impl FnOnce(&mut State) -> String) {
    let said = STATE.with(|s| f(&mut s.borrow_mut()));
    show_widget(w);
    say(w, &said);
}

fn open_widget(w: &SampleWindow) {
    show_widget(w);
    // Back goes to Widgets, tiles and shortcuts, where it was opened
    w.set_k2_from(1);
    w.set_screen(67);
}

fn show_stats(w: &SampleWindow) {
    // a made-up month of calls: three people, a call most days
    let people = ["Ava Nguyen", "Sam Rivers", "Grandma June"];
    let moments: Vec<Moment> = (0..40_i64)
        .map(|i| Moment {
            at: NOW - (i * 17 % 28) * DAY - (i % 5) * 3_600_000,
            amount: (120 + (i * 37 % 11) * 95) as f64,
            who: people
                .get(usize::try_from(i % 3).unwrap_or(0))
                .copied()
                .unwrap_or("Ava Nguyen")
                .to_string(),
        })
        .collect();
    let week = stats::total(&moments, Period::Week, NOW);
    let month = stats::total(&moments, Period::Month, NOW);
    let numbers = [
        BigNumber {
            value: stats::duration_words(week as u64),
            label: "this week".into(),
        },
        BigNumber {
            value: stats::duration_words(month as u64),
            label: "this month".into(),
        },
        BigNumber {
            value: stats::count_words(moments.len() as u64),
            label: "calls".into(),
        },
    ];
    w.set_k2_numbers(model(
        numbers
            .iter()
            .map(|n| StatNumber {
                value: n.value.clone().into(),
                label: n.label.clone().into(),
            })
            .collect(),
    ));
    w.set_k2_numbers_spoken(stats::big_spoken(&numbers).into());
    let bars = stats::weeks(&moments, NOW, 0, 4);
    w.set_k2_week_heights(model(bars.iter().map(|b| b.height).collect()));
    w.set_k2_week_labels(model(
        bars.iter()
            .map(|b| SharedString::from(b.label.as_str()))
            .collect(),
    ));
    w.set_k2_week_spoken(
        stats::weeks_spoken("Time on calls, by week", &bars, |a| {
            stats::duration_words(a as u64)
        })
        .into(),
    );
    w.set_k2_top(model(
        stats::top(&moments, Period::Month, NOW, 3)
            .iter()
            .map(|t| {
                let value = stats::duration_words(t.amount as u64);
                StatBarRow {
                    spoken: format!("{}, {value}", t.who).into(),
                    name: t.who.clone().into(),
                    value: value.into(),
                    fraction: t.fraction,
                }
            })
            .collect(),
    ));
}

/// The made-up business card's lines, where they are on a 1600 × 1000 photo (the reader's boxes).
fn card_lines() -> Vec<Found> {
    [
        ("Jordan Lee", 120, 150, 620, 90),
        ("Plenty Garden Supplies", 120, 270, 900, 60),
        ("0491 570 110", 120, 520, 520, 64),
        ("jordan@example.com", 120, 620, 700, 64),
        ("plentygarden.example", 120, 720, 760, 64),
    ]
    .iter()
    .map(|&(text, left, top, width, height)| Found {
        text: text.into(),
        left,
        top,
        width,
        height,
    })
    .collect()
}

fn show_found(w: &SampleWindow) {
    let outlines = viewfinder::outlines(&card_lines(), 1600, 1000);
    let chosen = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.chosen.resize(outlines.len(), false);
        s.chosen.clone()
    });
    w.set_k2_found(model(
        outlines
            .iter()
            .zip(chosen.iter())
            .map(|(o, c)| FoundOutline {
                x: o.x,
                y: o.y,
                w: o.w,
                h: o.h,
                room_above: o.room_above,
                room_below: o.room_below,
                spoken: o.spoken.clone().into(),
                chosen: *c,
            })
            .collect(),
    ));
    w.set_k2_found_said(viewfinder::summary(&outlines).into());
    w.set_k2_read_here(viewfinder::read_here().into());
}

fn sheet() -> EmergencySheet {
    let mut groups = plenty_ui::printed::starting_groups();
    let lines: [&[(&str, &str)]; 4] = [
        &[
            ("Ava Nguyen", "0491 570 156"),
            ("Sam Rivers", "0491 570 157"),
        ],
        &[("Dr Mira Vale", "(02) 5550 1234")],
        &[("Sam", "Peanuts"), ("Grandma June", "Penicillin")],
        &[("Under the laundry tub", "")],
    ];
    for (g, l) in groups.iter_mut().zip(lines) {
        g.lines = l
            .iter()
            .map(|(left, right)| SheetLine {
                left: (*left).into(),
                right: (*right).into(),
            })
            .collect();
    }
    EmergencySheet {
        household: "The Rivers".into(),
        groups,
        foot: "Printed 27 December 2026".into(),
    }
}

fn letter() -> Letter {
    Letter {
        title: "The Rivers · December 2026".into(),
        lines: [
            ("Backups", "every phone backed up this month"),
            ("New", "Sam joined the household on 12 December"),
            ("Space", "4.2 GB of 64 GB used on the server"),
        ]
        .iter()
        .map(|(lead, text)| LetterLine {
            lead: (*lead).into(),
            text: (*text).into(),
        })
        .collect(),
        foot: "From Alex, the household's admin".into(),
    }
}

fn show_printed(w: &SampleWindow) {
    let s = sheet();
    w.set_k2_sheet_title(s.title().into());
    w.set_k2_sheet_spoken(s.spoken().into());
    w.set_k2_sheet(model(
        s.groups
            .iter()
            .map(|g| SheetGroupData {
                heading: g.heading.clone().into(),
                note: g.note.clone().into(),
                lines: model(
                    g.lines
                        .iter()
                        .map(|l| SheetLineData {
                            left: l.left.clone().into(),
                            right: l.right.clone().into(),
                        })
                        .collect(),
                ),
            })
            .collect(),
    ));
    let l = letter();
    w.set_k2_letter_title(l.title.clone().into());
    w.set_k2_letter_spoken(l.spoken().into());
    w.set_k2_letter(model(
        l.lines
            .iter()
            .map(|x| LetterLineData {
                lead: x.lead.clone().into(),
                text: x.text.clone().into(),
            })
            .collect(),
    ));
}

/// Makes the page's PDF in Rust, as Print would hand it to Android's print screen, and says how big it is.
fn made(pdf: Result<Vec<u8>, plenty_pdf::Problem>, pages: usize) -> String {
    match pdf {
        Ok(bytes) => format!(
            "Made the PDF: {pages} A4 page{}, {} KB. Print hands it to Android's print screen.",
            if pages == 1 { "" } else { "s" },
            bytes.len().div_ceil(1024)
        ),
        Err(_) => "The PDF couldn't be made".into(),
    }
}

fn show_safety(w: &SampleWindow) {
    let s = Safety {
        app: "Plenty sample".into(),
        intro: "The sample's made-up growth chart is for trying the page. It isn't advice.".into(),
        warnings: safety::health_warnings(),
        sources: vec![
            Source {
                name: "Made-up growth standards".into(),
                dated: "2006".into(),
                about: "The growth chart's lines".into(),
            },
            Source {
                name: "Made-up sleep guide".into(),
                dated: "Updated March 2026".into(),
                about: "How long a baby sleeps".into(),
            },
        ],
    };
    let (please, sources, statement) = safety::headings();
    w.set_k2_safety_title(s.title().into());
    w.set_k2_safety_intro(s.intro.clone().into());
    w.set_k2_warnings(model(
        s.warnings
            .iter()
            .map(|x| SharedString::from(x.as_str()))
            .collect(),
    ));
    w.set_k2_sources(model(
        s.sources
            .iter()
            .map(|x| SafetySource {
                name: x.name.clone().into(),
                line: x.line().into(),
            })
            .collect(),
    ));
    w.set_k2_headings(model(vec![please.into(), sources.into(), statement.into()]));
    w.set_k2_statement(safety::family_statement().into());
}

/// Opens the pieces' screen.
pub fn open(w: &SampleWindow) {
    show_widget(w);
    show_stats(w);
    show_found(w);
    show_printed(w);
    show_safety(w);
    w.set_screen(66);
}

/// The pieces' callbacks.
pub fn wire(w: &SampleWindow) {
    w.on_k2_style_picked({
        let weak = w.as_weak();
        move |i| {
            let Some(w) = weak.upgrade() else { return };
            change(&w, |s| {
                s.look.style = Style::at(usize::try_from(i).unwrap_or(0));
                format!("Style: {}", s.look.style.name())
            });
        }
    });
    w.on_k2_see_moved({
        let weak = w.as_weak();
        move |v| {
            let Some(w) = weak.upgrade() else { return };
            change(&w, |s| {
                let five = (v / 5.0).round() * 5.0;
                s.look.see_through =
                    (five.clamp(0.0, f32::from(widget_look::MOST_SEE_THROUGH))) as u8;
                format!("See-through: {}", s.look.see_through_words())
            });
        }
    });
    w.on_k2_colours_tapped({
        let weak = w.as_weak();
        move || {
            let Some(w) = weak.upgrade() else { return };
            change(&w, |s| {
                s.look.colours = match s.look.colours {
                    Colours::App => Colours::Theme,
                    Colours::Theme => Colours::Wallpaper,
                    Colours::Wallpaper => Colours::One(ONE.first().copied().unwrap_or(ACCENT)),
                    Colours::One(c) => match ONE.iter().position(|x| *x == c) {
                        Some(i) if i + 1 < ONE.len() => {
                            Colours::One(ONE.get(i + 1).copied().unwrap_or(ACCENT))
                        }
                        _ => Colours::App,
                    },
                };
                format!("Colours: {}", s.look.colours.name("Plenty sample"))
            });
        }
    });
    w.on_k2_size_tapped({
        let weak = w.as_weak();
        move || {
            let Some(w) = weak.upgrade() else { return };
            change(&w, |s| {
                s.size = (s.size + 1) % SIZES.len();
                let size = SIZES
                    .get(s.size)
                    .copied()
                    .unwrap_or(Size { across: 4, down: 1 });
                format!("Size: {}", size.words())
            });
        }
    });
    w.on_k2_corners_tapped({
        let weak = w.as_weak();
        move || {
            let Some(w) = weak.upgrade() else { return };
            change(&w, |s| {
                let i = Corners::ALL
                    .iter()
                    .position(|c| *c == s.look.corners)
                    .unwrap_or(0);
                s.look.corners = Corners::ALL
                    .get((i + 1) % Corners::ALL.len())
                    .copied()
                    .unwrap_or(Corners::Round);
                format!("Corners: {}", s.look.corners.name())
            });
        }
    });
    w.on_k2_names_toggled({
        let weak = w.as_weak();
        move |on| {
            let Some(w) = weak.upgrade() else { return };
            change(&w, |s| {
                s.look.names = on;
                (if on { "Times shown" } else { "Times hidden" }).to_string()
            });
        }
    });
    w.on_k2_found_tapped({
        let weak = w.as_weak();
        move |i| {
            let Some(w) = weak.upgrade() else { return };
            let i = usize::try_from(i).unwrap_or(0);
            let on = STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.chosen.get_mut(i).map(|c| {
                    *c = !*c;
                    *c
                })
            });
            show_found(&w);
            let line = card_lines()
                .get(i)
                .map(|f| f.text.clone())
                .unwrap_or_default();
            say(
                &w,
                &match on {
                    Some(true) => format!("Chose {line} for the contact"),
                    _ => format!("Left out {line}"),
                },
            );
        }
    });
    w.on_k2_print_sheet({
        let weak = w.as_weak();
        move || {
            let Some(w) = weak.upgrade() else { return };
            let s = sheet();
            say(&w, &made(s.pdf(), s.sheets().len()));
        }
    });
    w.on_k2_print_letter({
        let weak = w.as_weak();
        move || {
            let Some(w) = weak.upgrade() else { return };
            let l = letter();
            say(&w, &made(l.pdf(), l.sheets().len()));
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_made_up_card_is_found_line_by_line() {
        let o = viewfinder::outlines(&card_lines(), 1600, 1000);
        assert_eq!(o.len(), 5);
        assert_eq!(
            viewfinder::summary(&o),
            "Found a number, an email, a web address and 2 more lines"
        );
    }

    #[test]
    fn the_sheet_and_letter_print() {
        assert!(sheet().pdf().unwrap().starts_with(b"%PDF"));
        assert!(letter().pdf().unwrap().starts_with(b"%PDF"));
        assert!(sheet()
            .spoken()
            .contains("ALLERGIES (each person chose): Sam, Peanuts"));
    }

    #[test]
    fn every_widget_look_reads() {
        for style in Style::ALL {
            let look = Look {
                style,
                ..Look::default()
            };
            let behind = Behind {
                wallpaper: Some(WALLPAPER),
                ..Behind::dark_theme(BAR, ACCENT)
            };
            assert!(
                widget_look::draw(&look, &behind).worst_contrast() >= 4.5,
                "{style:?}"
            );
        }
    }
}
