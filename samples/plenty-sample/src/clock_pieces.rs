//! The sample's "Clock pieces" screen (Settings › Sample checks): every piece Plenty Clock's rewrite added to
//! plenty-ui, wired to plenty-ui's helpers, for trying on the phone.

use std::cell::RefCell;

use plenty_ui::days;
use plenty_ui::keypad;
use plenty_ui::pick::{date_order, Date, Time};
use plenty_ui::warning::more_line;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{DayData, PinnedItem, SampleWindow};

struct Pieces {
    days: Vec<i32>,
    typed: String,
    time: Time,
    date: Date,
    h24: bool,
    fixes: usize,
}

thread_local! {
    static PIECES: RefCell<Pieces> = RefCell::new(Pieces {
        days: vec![2, 3, 4, 5, 6],
        typed: "1000".into(),
        time: Time::new(6, 0),
        date: Date::new(2026, 12, 15),
        h24: false,
        fixes: 2,
    });
}

fn icon(name: &str) -> slint::Image {
    plenty_ui::icons::svg(name)
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

fn show(w: &SampleWindow) {
    PIECES.with(|p| {
        let p = p.borrow();
        // Australia's week starts on Monday
        let week = days::week(2, |d| p.days.contains(&d));
        w.set_cp_days_spoken(days::spoken(&week).into());
        w.set_cp_days(ModelRc::new(VecModel::from(
            week.into_iter()
                .map(|d| DayData {
                    day: d.day,
                    letter: d.letter.into(),
                    name: d.name.into(),
                    on: d.on,
                })
                .collect::<Vec<_>>(),
        )));
        let (h, m, s) = keypad::hms(&p.typed);
        w.set_cp_typed(format!("{h:02}h {m:02}m {s:02}s").into());
        let t = p.time.shown(p.h24);
        w.set_cp_hour(t.hour.into());
        w.set_cp_minute(t.minute.into());
        w.set_cp_pm(t.pm);
        w.set_cp_h24(p.h24);
        w.set_cp_time_words(t.words.into());
        let d = p.date.shown();
        w.set_cp_day(d.day.into());
        w.set_cp_month(d.month.into());
        w.set_cp_year(d.year.into());
        w.set_cp_date_words(d.words.into());
        w.set_cp_order(ModelRc::new(VecModel::from(
            date_order("dd/MM/yyyy").to_vec(),
        )));
        w.set_cp_more(more_line(p.fixes).into());
    });
    let hours = w.get_cp_slide();
    let then = (10.5 + f64::from(hours)).rem_euclid(24.0);
    let (hh, mm) = (then.floor() as u32, ((then.fract()) * 60.0).round() as u32);
    w.set_cp_slide_text(
        if hours.abs() < 0.01 {
            "Now".to_string()
        } else {
            format!(
                "{} h {} · {} here",
                hours.abs(),
                if hours > 0.0 { "from now" } else { "ago" },
                plenty_ui::pick::time_words(hh, mm, false)
            )
        }
        .into(),
    );
}

/// Opens the screen and wires its pieces.
pub fn open(w: &SampleWindow) {
    w.set_cp_pinned(ModelRc::new(VecModel::from(vec![
        PinnedItem {
            text: "Next alarm in 7 h 30 min · Tue 6:00 am".into(),
            icon: icon("clock"),
            has_icon: true,
            spoken: "".into(),
            tappable: false,
        },
        PinnedItem {
            text: "All alarms paused until 2 January. Tap to turn them back on.".into(),
            icon: icon("bell"),
            has_icon: true,
            spoken: "".into(),
            tappable: true,
        },
    ])));
    let weak = w.as_weak();
    w.on_cp_chip_held(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_message(format!("Held chip {}: Rename · Remove group", i + 1).into());
        }
    });
    let weak = w.as_weak();
    w.on_cp_pinned_tapped(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_message(format!("Tapped pinned item {}", i + 1).into());
        }
    });
    let weak = w.as_weak();
    w.on_cp_group(move |on| {
        if let Some(w) = weak.upgrade() {
            w.set_message(format!("Work week: alarms {}", if on { "on" } else { "off" }).into());
        }
    });
    let weak = w.as_weak();
    w.on_cp_day_toggled(move |d, on| {
        PIECES.with(|p| {
            let mut p = p.borrow_mut();
            p.days.retain(|x| *x != d);
            if on {
                p.days.push(d);
            }
        });
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_slid(move |_| {
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_key(move |k| {
        PIECES.with(|p| {
            let mut p = p.borrow_mut();
            p.typed = keypad::press(&p.typed, &k, 6);
        });
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_key_held(move |k| {
        if k == "del" {
            PIECES.with(|p| p.borrow_mut().typed = keypad::press("", "clear", 6));
        }
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_time_step(move |part, by| {
        PIECES.with(|p| p.borrow_mut().time.step(part, by));
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_half(move |pm| {
        PIECES.with(|p| p.borrow_mut().time.set_pm(pm));
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_time_use(move || {
        let words = PIECES.with(|p| {
            let mut p = p.borrow_mut();
            let words = p.time.shown(p.h24).words;
            // the next time the picker opens it shows the other clock, to try both
            p.h24 = !p.h24;
            words
        });
        if let Some(w) = weak.upgrade() {
            w.set_message(format!("Picked {words}").into());
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_date_step(move |part, by| {
        PIECES.with(|p| p.borrow_mut().date.step(part, by));
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    let weak = w.as_weak();
    w.on_cp_date_use(move || {
        let words = PIECES.with(|p| p.borrow().date.shown().words);
        if let Some(w) = weak.upgrade() {
            w.set_message(format!("Picked {words}").into());
        }
    });
    let weak = w.as_weak();
    w.on_cp_fix(move || {
        PIECES.with(|p| {
            let mut p = p.borrow_mut();
            p.fixes = p.fixes.saturating_sub(1);
        });
        if let Some(w) = weak.upgrade() {
            show(&w);
        }
    });
    show(w);
    w.set_screen(8);
}
