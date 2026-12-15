//! The sample's "Camera pieces" screen 28 (Settings › Sample checks): Plenty Camera's Plenty Core pieces: the quick
//! panel, the action card with and without a warning, and a made-up QR code read back by `plenty-codes`. The live
//! camera itself (the shell's `android-camera`) is checked in Plenty Camera, which carries CameraX.

use std::cell::RefCell;
use std::rc::Rc;

use plenty_ui::action_card::Card;
use plenty_ui::quick::{Quick, QuickRow};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{QuickRowData, SampleWindow};

fn quick(shape: &str, grid: bool) -> Quick {
    Quick {
        title: "Quick settings".into(),
        rows: vec![
            QuickRow::chips(
                "Shape",
                "shape",
                &[
                    ("4:3", "4:3"),
                    ("16:9", "16:9"),
                    ("1:1", "1:1"),
                    ("full", "Full"),
                ],
                shape,
            ),
            QuickRow::switch("Grid", "grid", grid),
            QuickRow::locked("Shutter sound", "Needed in this country", "sound", true),
        ],
        link: Some("All settings".into()),
    }
}

fn rows(q: &Quick) -> ModelRc<QuickRowData> {
    let v: Vec<QuickRowData> = q
        .rows
        .iter()
        .map(|r| match r {
            QuickRow::Chips { label, options, .. } => QuickRowData {
                kind: 0,
                label: label.into(),
                line: "".into(),
                chips: ModelRc::new(VecModel::from(
                    options
                        .iter()
                        .map(|(_, w)| w.into())
                        .collect::<Vec<slint::SharedString>>(),
                )),
                chosen: r.chosen_index().map_or(-1, |i| i as i32),
                on: false,
                locked: false,
            },
            QuickRow::Switch {
                label,
                line,
                on,
                locked,
                ..
            } => QuickRowData {
                kind: 1,
                label: label.into(),
                line: line.into(),
                chips: ModelRc::default(),
                chosen: -1,
                on: *on,
                locked: *locked,
            },
        })
        .collect();
    ModelRc::new(VecModel::from(v))
}

/// A QR code drawn as a grey frame and read back.
fn read_made_up_code() -> String {
    let text = "https://plentysoftware.org/camera";
    let Some((n, dots)) = plenty_ui::qr::squares(text) else {
        return "The code couldn't be drawn".into();
    };
    let (scale, pad) = (4, 16);
    let side = n * scale + pad * 2;
    let mut luma = vec![255u8; side * side];
    for (i, dark) in dots.iter().enumerate() {
        if *dark {
            let (x, y) = (i % n, i / n);
            for dy in 0..scale {
                for dx in 0..scale {
                    if let Some(p) =
                        luma.get_mut((pad + y * scale + dy) * side + pad + x * scale + dx)
                    {
                        *p = 0;
                    }
                }
            }
        }
    }
    match plenty_codes::find_luma(&luma, side, side) {
        Some(c) if c.text == text => format!("Read back: {} ({})", c.text, c.format),
        Some(c) => format!("Read something else: {}", c.text),
        None => "Nothing read (wrong!)".into(),
    }
}

/// Opens the Camera pieces screen.
pub fn open(w: &SampleWindow) {
    let state = Rc::new(RefCell::new(("full".to_string(), false, false)));
    let show = {
        let state = state.clone();
        move |w: &SampleWindow| {
            let Ok(s) = state.try_borrow() else { return };
            let q = quick(&s.0, s.1);
            w.set_cm_title(q.title.clone().into());
            w.set_cm_rows(rows(&q));
            w.set_cm_link(q.link.clone().unwrap_or_default().into());
            let mut card = Card::new(
                "Link",
                "plentysoftware.org",
                "https://plentysoftware.org/camera",
            )
            .button("Open", "open")
            .button("Copy", "copy")
            .button("Share", "share");
            if s.2 {
                card = card.warned("This link isn't secure: what's sent can be read on the way.");
                if let Some(b) = card.buttons.first_mut() {
                    b.0 = "Open anyway".into();
                }
            }
            w.set_cm_kind(card.kind.clone().into());
            w.set_cm_big(card.big.clone().into());
            w.set_cm_small(card.small.clone().into());
            w.set_cm_warning(card.warning.clone().unwrap_or_default().into());
            w.set_cm_buttons(ModelRc::new(VecModel::from(
                card.labels()
                    .into_iter()
                    .map(Into::into)
                    .collect::<Vec<slint::SharedString>>(),
            )));
        }
    };
    show(w);
    w.set_cm_read("".into());
    w.set_cm_said("".into());
    let weak = w.as_weak();
    let st = state.clone();
    let sh = show.clone();
    w.on_cm_chip(move |row, chip| {
        let Some(w) = weak.upgrade() else { return };
        let q = st.try_borrow().map(|s| quick(&s.0, s.1)).ok();
        if let (Some(q), Ok(mut s)) = (q, st.try_borrow_mut()) {
            if let Some((_, v)) = q.tap_chip(row.max(0) as usize, chip.max(0) as usize) {
                s.0 = v;
            }
        }
        sh(&w);
    });
    let weak = w.as_weak();
    let st = state.clone();
    let sh = show.clone();
    w.on_cm_switched(move |row| {
        let Some(w) = weak.upgrade() else { return };
        let q = st.try_borrow().map(|s| quick(&s.0, s.1)).ok();
        if let (Some(q), Ok(mut s)) = (q, st.try_borrow_mut()) {
            if let Some((_, on)) = q.tap_switch(row.max(0) as usize) {
                s.1 = on;
            }
        }
        sh(&w);
    });
    let weak = w.as_weak();
    let st = state.clone();
    let sh = show.clone();
    w.on_cm_warn(move || {
        let Some(w) = weak.upgrade() else { return };
        if let Ok(mut s) = st.try_borrow_mut() {
            s.2 = !s.2;
        }
        sh(&w);
    });
    let weak = w.as_weak();
    w.on_cm_pressed(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_cm_said(format!("Pressed button {}", i + 1).into());
        }
    });
    let weak = w.as_weak();
    w.on_cm_read_code(move || {
        if let Some(w) = weak.upgrade() {
            w.set_cm_read(read_made_up_code().into());
        }
    });
    w.set_screen(28);
}
