//! Phase 0 screen toolkit trial, Slint: the three screens of `trial/SPEC.md` (Calculator, History, Settings), with
//! the shared maths (`trial/calc-core`). Trial code only: it never ships.
//!
//! `#[no_mangle]` on the entry point is how Android finds a native app. In Plenty Core that entry point will live in
//! `plenty-shell`, the one crate allowed reviewed system code (guide §2, rule 7).

use plenty_trial_calc_core as calc;
use slint::{Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

slint::slint! {
    export { AppWindow, KeyData, Row, Theme } from "ui/app.slint";
}

fn keypad() -> ModelRc<ModelRc<KeyData>> {
    let rows: Vec<ModelRc<KeyData>> = calc::KEYPAD
        .iter()
        .map(|row| {
            let keys: Vec<KeyData> = row
                .iter()
                .map(|(shown, spoken, key)| KeyData {
                    shown: (*shown).into(),
                    spoken: (*spoken).into(),
                    kind: match key {
                        calc::Key::Op(_) | calc::Key::Percent | calc::Key::Brackets => 1,
                        calc::Key::Clear => 2,
                        calc::Key::Equals => 3,
                        _ => 0,
                    },
                })
                .collect();
            ModelRc::new(VecModel::from(keys))
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn run(window: &AppWindow) {
    let state = Rc::new(RefCell::new(calc::Calc::new(10)));
    let all: Rc<Vec<(String, String)>> = Rc::new(calc::history(5000));
    let shown = Rc::new(VecModel::from(all.iter().map(|(s, a)| Row { sum: s.into(), answer: a.into() }).collect::<Vec<_>>()));
    window.set_keys(keypad());
    window.set_rows(ModelRc::from(shown.clone()));

    let refresh = {
        let w = window.as_weak();
        let state = state.clone();
        move || {
            if let Some(w) = w.upgrade() {
                let c = state.borrow();
                w.set_sum(SharedString::from(c.sum()));
                w.set_answer(SharedString::from(c.answer()));
            }
        }
    };
    refresh();

    window.on_key({
        let state = state.clone();
        let refresh = refresh.clone();
        move |r, c| {
            let key = usize::try_from(r).ok().and_then(|r| calc::KEYPAD.get(r)).and_then(|row| usize::try_from(c).ok().and_then(|c| row.get(c)));
            if let Some((_, _, key)) = key {
                state.borrow_mut().press(*key);
                refresh();
            }
        }
    });
    window.on_chosen({
        let state = state.clone();
        let shown = shown.clone();
        let refresh = refresh.clone();
        move |i| {
            if let Some(row) = usize::try_from(i).ok().and_then(|i| shown.row_data(i)) {
                let answer = row.answer.trim_start_matches("= ").replace('−', "−");
                state.borrow_mut().set(&answer);
                refresh();
            }
        }
    });
    window.on_searched({
        let shown = shown.clone();
        move |text| {
            let t = text.to_lowercase();
            let rows: Vec<Row> = all
                .iter()
                .filter(|(s, a)| t.is_empty() || s.to_lowercase().contains(&t) || a.contains(&t))
                .map(|(s, a)| Row { sum: s.into(), answer: a.into() })
                .collect();
            shown.set_vec(rows);
        }
    });
    window.on_save_places({
        let w = window.as_weak();
        let state = state.clone();
        let refresh = refresh.clone();
        move |text| {
            let Some(w) = w.upgrade() else { return };
            match calc::check_places(&text) {
                Ok(n) => {
                    state.borrow_mut().places = n;
                    w.set_places(i32::from(n));
                    w.set_places_problem(SharedString::new());
                    w.set_dialog(0);
                    refresh();
                }
                Err(words) => w.set_places_problem(words.into()),
            }
        }
    });
    let _ = window.run();
}

#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    if slint::android::init(app).is_err() {
        return;
    }
    if let Ok(window) = AppWindow::new() {
        run(&window);
    }
}
