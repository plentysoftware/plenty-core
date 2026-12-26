//! The sample's "Core 0.34.0 pieces" screen (Settings › Sample checks): one page for each look piece Plenty Core
//! 0.34.0 adds for the apps' 0.23.0, with made-up things. What happened shows at the top of each page.

use slint::{ComponentHandle, Weak};

use crate::{GroupedItem, MenuItem, SampleWindow};

fn say(w: &Weak<SampleWindow>, text: &str) {
    if let Some(w) = w.upgrade() {
        w.set_c4_said(text.into());
    }
}

/// Opens the screen and wires its pages.
pub fn open(w: &SampleWindow) {
    w.set_c4_said("Tap something to try it.".into());
    w.set_screen(35);
}

/// Opens the people and call pieces' page (Settings › Sample checks › People and calls), the call screen ringing
/// when opened from it, with the ✱'s spoken words from the words table.
pub fn open_people(w: &SampleWindow) {
    w.set_c4_said("Tap something to try it.".into());
    w.set_pc_mark(plenty_ui::people::mark_label().into());
    w.set_pc_ringing(true);
    w.set_pc_pad(false);
    w.set_pc_typed("".into());
    w.set_screen(46);
}

/// Wires the pages once, at start.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_c4_tapped(move |id| tapped(&weak, id.as_str()));
}

fn tapped(weak: &Weak<SampleWindow>, id: &str) {
    match id {
        // the dial pad's backspace (Plenty Core 0.34.8): the last digit off
        "dial-back" => {
            let Some(w) = weak.upgrade() else { return };
            let mut number = w.get_lk_number().to_string();
            number.pop();
            w.set_lk_number(number.into());
        }
        // Core's App lock over everything (Plenty Core 0.34.9)
        "lock-open" => {
            let Some(w) = weak.upgrade() else { return };
            crate::core0347::open_sample_lock(&w);
        }
        // a reminder-style notification carrying data, tapped while locked (Plenty Core 0.34.9)
        "lock-notice" => {
            let Some(w) = weak.upgrade() else { return };
            crate::core0347::arm_relock(&w);
            crate::core0347::locked_notice();
        }
        // a bin of 3,000 (Plenty Core 0.34.9)
        "big-bin" => {
            let Some(w) = weak.upgrade() else { return };
            crate::bin_pieces::open_big(&w);
        }
        "lock-arm" => {
            let Some(w) = weak.upgrade() else { return };
            crate::core0347::arm_relock(&w);
        }
        // the screens check's busy step: the loading bar must be in the top bar within 300 ms, and gone after
        "wait" => {
            say(weak, "Waiting 3 seconds…");
            let w = weak.clone();
            crate::while_busy(
                || std::thread::sleep(std::time::Duration::from_secs(3)),
                move |()| say(&w, "Done waiting"),
            );
        }
        "sort" => {
            let Some(w) = weak.upgrade() else { return };
            let row = |group: &str, first: bool, title: &str, ticked: bool| GroupedItem {
                group: group.into(),
                first,
                title: title.into(),
                line: "".into(),
                ticked,
                danger: false,
            };
            let groups = vec![
                row("Sort by", true, "Date changed", true),
                row("Sort by", false, "Date made", false),
                row(
                    "Sort by",
                    false,
                    "Name, from A to Z, with the pinned ones always kept first",
                    false,
                ),
                row("Show as", true, "List", true),
                row("Show as", false, "Grid", false),
            ];
            let back = weak.clone();
            crate::open_sort(&w, groups, move |picked| match picked {
                Some(i) => say(&back, &format!("Sort: row {i}")),
                None => say(&back, "Sort: cancelled"),
            });
        }
        "add" => {
            let Some(w) = weak.upgrade() else { return };
            let item = |title: &str, line: &str| MenuItem {
                title: title.into(),
                line: line.into(),
                ticked: false,
                danger: false,
            };
            let items = vec![
                item("New folder", ""),
                item("New file", ""),
                item(
                    "Scan a document with a very long name to see the menu wrap it",
                    "Number 1234567890123456789",
                ),
            ];
            let back = weak.clone();
            crate::open_centred(&w, "Add", items, move |picked| match picked {
                Some(i) => say(&back, &format!("Add: row {i}")),
                None => say(&back, "Add: cancelled"),
            });
        }
        "refresh" => {
            let Some(w) = weak.upgrade() else { return };
            if w.get_c4_checking() {
                return;
            }
            w.set_c4_checking(true);
            let back = weak.clone();
            crate::while_busy(
                || std::thread::sleep(std::time::Duration::from_secs(2)),
                move |()| {
                    if let Some(w) = back.upgrade() {
                        w.set_c4_checking(false);
                        w.set_c4_said("Checked".into());
                    }
                },
            );
        }
        "server" => {
            let Some(w) = weak.upgrade() else { return };
            match plenty_ui::server::check(&w.get_c4_sv_home(), &w.get_c4_sv_away()) {
                Ok(()) => {
                    w.set_c4_problem("".into());
                    w.set_c4_said("Saved (not really: it's the sample)".into());
                }
                Err(problem) => w.set_c4_problem(problem.into()),
            }
        }
        // the shell's local frames (Phone::with on the screen's thread, many times over)
        "frames" => {
            if let Some(w) = weak.upgrade() {
                crate::system::many_reads(&w);
            }
        }
        // Plenty Core 0.34.1: the quick chooser (where a call's sound goes), made-up routes with one device
        "sound" => {
            let Some(w) = weak.upgrade() else { return };
            let owned = |s: &str| s.to_string();
            let routes = [
                owned("earpiece"),
                owned("speaker"),
                owned("bluetooth"),
                owned("headset"),
            ];
            let devices = [("00:11".to_string(), "Kitchen speaker".to_string())];
            let rows = plenty_ui::people::sound_choices(&routes, &devices, "speaker", "");
            let icons = rows
                .iter()
                .map(|r| {
                    plenty_ui::icons::svg(r.icon)
                        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
                        .unwrap_or_default()
                })
                .collect();
            let items = rows
                .iter()
                .map(|r| MenuItem {
                    title: r.title.as_str().into(),
                    line: r.line.as_str().into(),
                    ticked: r.chosen,
                    danger: false,
                })
                .collect();
            let back = weak.clone();
            let title = plenty_ui::people::sound_title();
            crate::open_quick(&w, title, items, icons, move |picked| match picked {
                Some(i) => say(&back, &format!("Sound: row {i}")),
                None => say(&back, "Sound: cancelled"),
            });
        }
        // Plenty Core 0.34.1: a held row's menu, titled with its name
        "hold" => {
            let Some(w) = weak.upgrade() else { return };
            let item = |title: &str, danger: bool| MenuItem {
                title: title.into(),
                line: "".into(),
                ticked: false,
                danger,
            };
            let items = vec![
                item("Pin", false),
                item("Copy number", false),
                item("Delete", true),
            ];
            let back = weak.clone();
            crate::open_hold(&w, "Jess Lee", items, move |picked| match picked {
                Some(i) => say(&back, &format!("Hold: row {i}")),
                None => say(&back, "Hold: cancelled"),
            });
        }
        "blur_on" | "blur_off" => {
            if let Some(w) = weak.upgrade() {
                crate::set_blur(&w, id == "blur_on");
            }
        }
        _ => say(weak, id),
    }
}
