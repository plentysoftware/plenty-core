//! The sample's "To Do pieces" screens (Settings › Sample checks): the arrangeable grid with selecting, the bottom bar
//! that gains and loses a Shopping tab, Pick your look's choice cards, and the form screen with Save pinned at the
//! bottom, each wired to plenty-ui's helpers, for trying on the phone.

use std::cell::RefCell;

use plenty_ui::arrange::{self, Selection};
use plenty_ui::form::{leave, Leave};
use plenty_ui::tabs::Tabs;
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{GridCard, SampleWindow, Tab};

struct List {
    id: &'static str,
    name: &'static str,
    colour: u32,
    rows: Vec<&'static str>,
    badge: &'static str,
    pinned: bool,
}

struct Pieces {
    lists: Vec<List>,
    selection: Selection,
    tabs: Tabs,
    announce: String,
    width: f32,
}

fn lists() -> Vec<List> {
    let l = |id, name, colour, rows: &[&'static str], badge, pinned| List {
        id,
        name,
        colour,
        rows: rows.to_vec(),
        badge,
        pinned,
    };
    vec![
        l(
            "house",
            "House",
            0xFFF0B3,
            &["Put the bins out", "Fix the gate latch", "Mow", "Gutters"],
            "HA",
            true,
        ),
        l(
            "errands",
            "Errands",
            0xD6E4FA,
            &["Pick up the dry cleaning", "Book the car service"],
            "",
            false,
        ),
        l(
            "christmas",
            "Christmas",
            0xFFC9C2,
            &["Order the ham", "Wrap presents", "Cards for Nan"],
            "Household",
            false,
        ),
        l(
            "garden",
            "Garden",
            0xD4F0DC,
            &["Plant the tomatoes"],
            "Shared",
            false,
        ),
        l("holiday", "Holiday packing", 0xE4DCFA, &[], "", false),
        l(
            "books",
            "Books to read",
            0xFFD9B8,
            &["Boy Swallows Universe", "The Dry"],
            "",
            false,
        ),
    ]
}

thread_local! {
    static PIECES: RefCell<Pieces> = RefCell::new(Pieces {
        lists: lists(),
        selection: Selection::new(),
        tabs: Tabs::new(&["today", "lists", "shopping"], "lists"),
        announce: String::new(),
        width: 411.0,
    });
}

fn colour(rgb: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | rgb)
}

fn icon(name: &str) -> slint::Image {
    plenty_ui::icons::svg(name)
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

fn show(w: &SampleWindow) {
    PIECES.with(|p| {
        let p = p.borrow();
        let shown: Vec<&str> = p.lists.iter().map(|l| l.id).collect();
        let cards: Vec<GridCard> = p
            .lists
            .iter()
            .map(|l| {
                let preview: Vec<SharedString> =
                    l.rows.iter().take(2).map(|r| (*r).into()).collect();
                let more = l.rows.len().saturating_sub(2);
                GridCard {
                    title: l.name.into(),
                    count: if l.rows.is_empty() {
                        "All done".into()
                    } else {
                        format!("{} to do", l.rows.len()).into()
                    },
                    rows: ModelRc::new(VecModel::from(preview)),
                    more: if more > 0 {
                        format!("and {more} more").into()
                    } else {
                        SharedString::new()
                    },
                    badge: l.badge.into(),
                    badge_colour: if l.badge == "HA" {
                        colour(0x18BCF2)
                    } else {
                        colour(0x2A2A2A)
                    },
                    badge_ink: if l.badge == "HA" {
                        colour(0x1A1A1A)
                    } else {
                        colour(0xFFFFFF)
                    },
                    coloured: true,
                    colour: colour(l.colour),
                    ink: colour(0x2A2A2A),
                    progress: -1.0,
                    round: false,
                    can_pin: true,
                    pinned: l.pinned,
                    pin_spoken: arrange::pin_words(l.name, l.pinned).into(),
                    selected: p.selection.has(l.id),
                    group: if l.pinned { 0 } else { 1 },
                    spoken: SharedString::new(),
                }
            })
            .collect();
        w.set_td_cards(ModelRc::new(VecModel::from(cards)));
        w.set_td_columns(arrange::columns(p.width, false));
        w.set_td_selecting(p.selection.is_on());
        w.set_td_count(p.selection.count_words().into());
        w.set_td_only(p.selection.only(&shown));
        w.set_td_announce(p.announce.clone().into());
        let tabs: Vec<Tab> = p
            .tabs
            .shown()
            .iter()
            .map(|id| {
                let (label, i) = match *id {
                    "today" => ("Today", "clock"),
                    "lists" => ("Lists", "checklist"),
                    _ => ("Shopping", "archive"),
                };
                Tab {
                    label: label.into(),
                    icon: icon(i),
                    action: false,
                }
            })
            .collect();
        w.set_td_tabs(ModelRc::new(VecModel::from(tabs)));
        w.set_td_tab(p.tabs.index());
    });
}

fn with(w: &slint::Weak<SampleWindow>, f: impl FnOnce(&mut Pieces, &SampleWindow)) {
    if let Some(w) = w.upgrade() {
        PIECES.with(|p| f(&mut p.borrow_mut(), &w));
        show(&w);
    }
}

/// Opens the screen and wires its pieces.
pub fn open(w: &SampleWindow) {
    let (earlier, later, _) = arrange::grid_words();
    w.set_td_earlier(earlier.into());
    w.set_td_later(later.into());
    let weak = w.as_weak();
    w.on_td_width(move |px| {
        with(&weak, |p, _| p.width = px);
    });
    let weak = w.as_weak();
    w.on_td_opened(move |i| {
        with(&weak, |p, w| {
            if let Some(l) = p.lists.get(i as usize) {
                w.set_td_message(format!("Opened {}", l.name).into());
            }
        });
    });
    let weak = w.as_weak();
    w.on_td_held(move |i| {
        with(&weak, |p, _| {
            if let Some(l) = p.lists.get(i as usize) {
                p.selection.add(l.id);
                p.announce.clear();
            }
        });
    });
    let weak = w.as_weak();
    w.on_td_toggled(move |i| {
        with(&weak, |p, _| {
            if let Some(l) = p.lists.get(i as usize) {
                p.selection.toggle(l.id);
                p.announce.clear();
            }
        });
    });
    let weak = w.as_weak();
    w.on_td_pin(move |i| {
        with(&weak, |p, _| pin(p, &[i as usize]));
    });
    let weak = w.as_weak();
    w.on_td_pin_selected(move || {
        with(&weak, |p, _| {
            let at: Vec<usize> = p
                .lists
                .iter()
                .enumerate()
                .filter(|(_, l)| p.selection.has(l.id))
                .map(|(i, _)| i)
                .collect();
            pin(p, &at);
        });
    });
    let weak = w.as_weak();
    w.on_td_moved(move |a, b| {
        with(&weak, |p, _| {
            let (a, b) = (a as usize, b as usize);
            let groups: Vec<i32> = p.lists.iter().map(|l| i32::from(!l.pinned)).collect();
            if arrange::allowed(&groups, a, b) && arrange::move_item(&mut p.lists, a, b) {
                p.announce = arrange::moved_words(b, p.lists.len());
            }
        });
    });
    let weak = w.as_weak();
    w.on_td_close(move || {
        with(&weak, |p, _| {
            p.selection.clear();
            p.announce.clear();
        });
    });
    let weak = w.as_weak();
    w.on_td_select_all(move || {
        with(&weak, |p, _| {
            let ids: Vec<&str> = p.lists.iter().map(|l| l.id).collect();
            p.selection.all(ids);
        });
    });
    let weak = w.as_weak();
    w.on_td_shopping(move || {
        with(&weak, |p, w| {
            let on = !p.tabs.is_shown("shopping");
            p.tabs.show("shopping", on);
            w.set_td_message(
                if on {
                    "Shopping tab shown"
                } else {
                    "Shopping tab hidden"
                }
                .into(),
            );
        });
    });
    let weak = w.as_weak();
    w.on_td_tab_chosen(move |i| {
        with(&weak, |p, _| {
            p.tabs.choose(i);
        });
    });
    // the form: changes are the title or notes being other than they started
    let weak = w.as_weak();
    w.on_td_form_back(move || {
        if let Some(w) = weak.upgrade() {
            let changed = w.get_td_title() != "Put the bins out" || !w.get_td_notes().is_empty();
            match leave(changed) {
                Leave::Go => w.set_screen(9),
                Leave::Ask => w.set_td_asking(true),
            }
        }
    });
    let weak = w.as_weak();
    w.on_td_save(move || {
        if let Some(w) = weak.upgrade() {
            if w.get_td_title().trim().is_empty() {
                w.set_td_problem("Give it a name first".into());
            } else {
                w.set_td_problem(SharedString::new());
                w.set_td_message("Saved".into());
                w.set_screen(9);
            }
        }
    });
    let weak = w.as_weak();
    w.on_td_thrown(move || {
        if let Some(w) = weak.upgrade() {
            w.set_screen(9);
        }
    });
    show(w);
    w.set_screen(9);
}

/// Pins (or, when all are pinned, unpins) these lists; pinned ones go to the top, as To Do keeps them.
fn pin(p: &mut Pieces, at: &[usize]) {
    let all = at.iter().all(|i| p.lists.get(*i).is_some_and(|l| l.pinned));
    for i in at {
        if let Some(l) = p.lists.get_mut(*i) {
            l.pinned = !all;
        }
    }
    p.lists.sort_by_key(|l| !l.pinned);
}
