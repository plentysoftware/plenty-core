//! Plenty Core 0.35.1's pieces in the sample (a test bench only, made-up data): the Messages bundle's pieces (the
//! media grid, link previews, the swipe row, the voice message, text size by pinch, reactions and the any-emoji
//! sheet, suggestion chips and a look for one person), a question asked from inside another's answer (C-T7) and a
//! sync clash side by side (`ClashCompare`, Plenty Core 0.35.0).

use std::cell::RefCell;

use plenty_ui::emoji::{self, Recent};
use plenty_ui::person_look::{PersonLook, COLOURS};
use plenty_ui::suggest;
use slint::{Color, ComponentHandle, Image, ModelRc, SharedString, VecModel};

use plenty_sync::clash::Clash;
use plenty_ui::words::word;
use serde_json::json;

use crate::{ClashLine, ClashSide, EmojiGroup, EmojiItem, MediaItem, SampleWindow, SuggestionChip};

/// The sample's row (Settings › Core 0.35.1 pieces).
pub const ROW: &str = "sample_0351";

/// A made-up text with a day, a time and an address in it.
const TEXT: &str = "Dinner at Jordan's on Friday at 6:30 pm, 12 Wattle Street, Bayside";

/// Ava's made-up colour in Contacts, and the sample's accent.
const AVA: u32 = 0x4C8DF6;
const ACCENT: u32 = 0xF2994A;

thread_local! {
    static RECENT: RefCell<Recent> = RefCell::new(Recent::default());
    static CHOSEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

fn colour(rgb: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | (rgb & 0xFF_FFFF))
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn fill_sheet(w: &SampleWindow) {
    let group = usize::try_from(w.get_m1_emoji_group()).unwrap_or(0);
    let typed = w.get_m1_emoji_search().to_string();
    let (title, shown) = RECENT.with(|r| emoji::for_sheet(group, &typed, &r.borrow()));
    w.set_m1_emoji_title(title.into());
    w.set_m1_emoji_items(model(
        shown
            .into_iter()
            .map(|(glyph, name)| EmojiItem {
                glyph: glyph.into(),
                name: name.into(),
            })
            .collect(),
    ));
}

fn fill_media(w: &SampleWindow) {
    let lengths = ["", "0:42", "", "", "1:05", "", "", ""];
    let days = [
        "Monday 21 December",
        "Monday 21 December",
        "Sunday 20 December",
        "Friday 18 December",
        "Friday 18 December",
        "Tuesday 15 December",
        "Saturday 12 December",
        "Wednesday 2 December",
    ];
    let chosen = CHOSEN.with(|c| c.borrow().clone());
    w.set_m1_media(model(
        lengths
            .iter()
            .zip(days.iter())
            .enumerate()
            .map(|(i, (len, day))| {
                let what = if len.is_empty() { "Photo" } else { "Video" };
                MediaItem {
                    picture: Image::default(),
                    has_picture: false,
                    length: (*len).into(),
                    spoken: format!("{what} from Jordan, {day}").into(),
                    chosen: chosen.get(i).copied().unwrap_or(false),
                }
            })
            .collect(),
    ));
}

fn fill_look(w: &SampleWindow) {
    let look = PersonLook {
        on: w.get_m1_look(),
        theirs: COLOURS.first().map(|c| c.0),
        mine: COLOURS.get(1).map(|c| c.0),
        glow: true,
        icon: None,
    };
    let shown = look.shown(AVA, ACCENT).unwrap_or_default();
    w.set_m1_theirs(colour(shown.theirs));
    w.set_m1_theirs_words(colour(shown.theirs_words));
    w.set_m1_mine(colour(shown.mine));
    w.set_m1_mine_words(colour(shown.mine_words));
}

fn say(w: &SampleWindow, words: &str) {
    w.set_m1_said(words.into());
}

/// A question, and from inside its answer another (C-T7: the second one opens, it isn't dropped).
fn ask_nested(w: &SampleWindow) {
    let weak = w.as_weak();
    crate::open_confirm(
        w,
        "Archive Cafe Plenty?",
        "It leaves Messages until a new text comes.",
        "Archive",
        "Cancel",
        false,
        move |yes| {
            let Some(w) = weak.upgrade() else { return };
            if !yes {
                say(&w, "Kept in Messages");
                return;
            }
            let again = w.as_weak();
            crate::open_confirm(
                &w,
                "Cafe Plenty archived",
                "Bring it back to Messages now?",
                "Bring back",
                "Leave archived",
                false,
                move |back| {
                    if let Some(w) = again.upgrade() {
                        say(
                            &w,
                            if back {
                                "Brought back to Messages"
                            } else {
                                "Left archived"
                            },
                        );
                    }
                },
            );
        },
    );
}

fn ask_delete(w: &SampleWindow) {
    let weak = w.as_weak();
    crate::open_confirm(
        w,
        "Delete this conversation?",
        "All 48 texts with Cafe Plenty leave this phone. They stay in the recycle bin for 30 days.",
        "Delete",
        "Cancel",
        true,
        move |yes| {
            if let Some(w) = weak.upgrade() {
                say(
                    &w,
                    if yes {
                        "Deleted: in the recycle bin"
                    } else {
                        "Kept"
                    },
                );
            }
        },
    );
}

fn clash_side(side: plenty_ui::clash::Side) -> ClashSide {
    ClashSide {
        who: side.who.into(),
        lines: model(
            side.lines
                .into_iter()
                .map(|l| ClashLine {
                    label: l.label.into(),
                    value: l.value.into(),
                    changed: l.changed,
                })
                .collect(),
        ),
    }
}

/// A made-up clash, both versions side by side (Plenty Core 0.35.0's `ClashCompare`).
fn open_clash(w: &SampleWindow) {
    let c = Clash {
        c: "contacts".into(),
        id: "june".into(),
        mine: json!({ "name": "Grandma June", "mobile": "0400 000 003", "address": "4 Example St" }),
        theirs: json!({ "name": "Grandma June", "mobile": "0400 000 002", "address": "4 Example St" }),
        at: 0,
    };
    let labels = |k: &str| match k {
        "name" => "Name".to_string(),
        "mobile" => "Mobile".to_string(),
        "address" => "Address".to_string(),
        _ => String::new(),
    };
    let (mine, theirs) = plenty_ui::clash::sides(&c, "9:58 am", "10:12 am", &labels);
    w.set_m1_clash_title(word("plenty_core_clash_title").into());
    w.set_m1_clash_explain(plenty_ui::clash::explain("Grandma June", "contact").into());
    w.set_m1_clash_after(word("plenty_core_clash_after").into());
    w.set_m1_clash_mine(clash_side(mine));
    w.set_m1_clash_theirs(clash_side(theirs));
    w.set_m1_clash_chosen(0);
    w.set_m1_clash_keep(plenty_ui::clash::keep_label(0).into());
    w.set_screen(65);
}

/// Wires the page's callbacks.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_m1_emoji_changed(move || {
        if let Some(w) = weak.upgrade() {
            fill_sheet(&w);
        }
    });
    let weak = w.as_weak();
    w.on_m1_emoji_picked(move |glyph| {
        let Some(w) = weak.upgrade() else { return };
        RECENT.with(|r| r.borrow_mut().used(&glyph));
        w.set_m1_given(glyph.clone());
        w.set_m1_sheet(false);
        say(&w, &format!("Reacted with {}", emoji::name(&glyph)));
    });
    let weak = w.as_weak();
    w.on_m1_media_tapped(move |i, held| {
        let Some(w) = weak.upgrade() else { return };
        let i = usize::try_from(i).unwrap_or(0);
        if held || w.get_m1_choosing() {
            w.set_m1_choosing(true);
            let n = CHOSEN.with(|c| {
                let mut c = c.borrow_mut();
                c.resize(8, false);
                if let Some(x) = c.get_mut(i) {
                    *x = held || !*x;
                }
                c.iter().filter(|x| **x).count()
            });
            if n == 0 {
                w.set_m1_choosing(false);
            }
            fill_media(&w);
            say(&w, &format!("{n} selected"));
        } else {
            say(&w, &format!("Opened photo {}", i + 1));
        }
    });
    let weak = w.as_weak();
    w.on_m1_look_changed(move || {
        if let Some(w) = weak.upgrade() {
            fill_look(&w);
        }
    });
    let weak = w.as_weak();
    w.on_m1_clash_open(move || {
        if let Some(w) = weak.upgrade() {
            open_clash(&w);
        }
    });
    let weak = w.as_weak();
    w.on_m1_clash_picked(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_m1_clash_keep(plenty_ui::clash::keep_label(i).into());
        }
    });
    let weak = w.as_weak();
    w.on_m1_ask(move |what| {
        let Some(w) = weak.upgrade() else { return };
        match what.as_str() {
            "nested" => ask_nested(&w),
            "delete" => ask_delete(&w),
            _ => {}
        }
    });
}

/// Opens the page, everything on it made from Core.
pub fn open(w: &SampleWindow) {
    say(w, "Tap, hold or swipe something to try it.");
    w.set_m1_text(TEXT.into());
    w.set_m1_chips(model(
        suggest::chips(&suggest::find(TEXT))
            .into_iter()
            .map(|c| SuggestionChip {
                id: c.id.into(),
                label: c.label.into(),
            })
            .collect(),
    ));
    w.set_m1_quick_spoken(model(
        emoji::QUICK
            .iter()
            .map(|g| SharedString::from(emoji::name(g)))
            .collect(),
    ));
    w.set_m1_groups(model(
        emoji::Group::ALL
            .iter()
            .map(|g| EmojiGroup {
                glyph: g.glyph().into(),
                name: g.title().into(),
            })
            .collect(),
    ));
    // a made-up recording's bars, loud and soft
    w.set_m1_bars(model(
        (0..40)
            .map(|i| {
                let f = i as f32;
                0.25 + 0.6 * ((f * 0.7).sin() * (f * 0.23).cos()).abs()
            })
            .collect(),
    ));
    w.set_m1_emoji_group(0);
    w.set_m1_emoji_search("".into());
    fill_sheet(w);
    CHOSEN.with(|c| c.borrow_mut().clear());
    w.set_m1_choosing(false);
    fill_media(w);
    fill_look(w);
    w.set_m1_sheet(false);
    w.set_m1_revealed(false);
    w.set_m1_loaded(false);
    w.set_m1_words(false);
    w.set_m1_playing(false);
    w.set_m1_pos(0.0);
    w.set_m1_given("".into());
    w.set_screen(64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_made_up_text_gives_calendar_and_maps() {
        let ids: Vec<&str> = suggest::chips(&suggest::find(TEXT))
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["calendar", "maps"]);
    }
}
