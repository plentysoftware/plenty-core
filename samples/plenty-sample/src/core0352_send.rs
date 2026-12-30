//! Plenty Core 0.35.2's Send my settings and I'm OK in the sample (a test bench only, made-up data): the Send my
//! settings page with made-up groups (`plenty_backup::send`), the other side's "Use these settings?" from a pack made
//! here, and the full-screen I'm OK (`ImOkScreen`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use plenty_backup::send::{self, Group};
use plenty_backup::settings::Setting;
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{SampleWindow, TickRowData};

/// The sample's row (Settings › Core 0.35.2 settings and I'm OK).
pub const ROW: &str = "sample_0352_send";

/// The screens: the list of pieces, Send my settings, Settings sent to you, and I'm OK.
pub const LIST: i32 = 80;
const SEND: i32 = 81;
const TAKE: i32 = 82;
const IM_OK: i32 = 83;

thread_local! {
    static TICKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TAKE_TICKED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// The made-up app's groups (a Talk-like app): look, sounds, and one privacy group that starts unticked.
fn groups() -> Vec<Group> {
    vec![
        Group::new(
            "look",
            "Look and feel",
            "Theme, accent and text size",
            &["theme", "accent"],
        ),
        Group::new(
            "sounds",
            "Sounds",
            "Notification sound and vibration",
            &["sound"],
        ),
        Group::new(
            "privacy",
            "Privacy",
            "Read receipts and typing",
            &["read_receipts"],
        )
        .private(),
    ]
}

/// The made-up app's id, which a pack carries and the other side checks.
const APP: &str = "org.plentysoftware.sample";

/// This made-up phone's settings: what a pack is made from (the PIN never goes).
fn current() -> BTreeMap<String, Setting> {
    BTreeMap::from([
        ("theme".to_string(), Setting::Text("dark".into())),
        ("accent".to_string(), Setting::Text("orange".into())),
        ("sound".to_string(), Setting::Text("chime".into())),
        ("read_receipts".to_string(), Setting::Bool(false)),
        ("app_lock_pin".to_string(), Setting::Text("000000".into())),
    ])
}

/// A pack of the `chosen` groups.
fn make_pack(chosen: &[String]) -> Value {
    send::pack(APP, &current(), &groups(), chosen, &|_| false)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn say(w: &SampleWindow, words: &str) {
    w.set_m2_said(words.into());
}

fn fill_send(w: &SampleWindow) {
    let ticked = TICKED.with(|t| t.borrow().clone());
    let rows: Vec<TickRowData> = groups()
        .iter()
        .map(|g| TickRowData {
            title: g.title.clone().into(),
            line: g.line.clone().into(),
            ticked: ticked.contains(&g.id),
            own: false,
            remove_spoken: Default::default(),
        })
        .collect();
    w.set_m2_groups(model(rows));
    w.set_m2_send_label(send::button_words(ticked.len()).into());
}

fn fill_take(w: &SampleWindow) {
    let pack = make_pack(&send::ticked_to_start(&groups()));
    let Ok(got) = send::unpack(&pack, APP) else {
        say(w, "The pack couldn't be read");
        return;
    };
    let ticks = TAKE_TICKED.with(|t| {
        let mut t = t.borrow_mut();
        if t.len() != got.groups.len() {
            *t = vec![true; got.groups.len()];
        }
        t.clone()
    });
    w.set_m2_take_line(
        format!(
            "Alex sent you {} settings. Nothing changes until you tap Use them.",
            got.groups.iter().map(|g| g.settings.len()).sum::<usize>()
        )
        .into(),
    );
    w.set_m2_take_groups(model(
        got.groups
            .iter()
            .zip(ticks.iter())
            .map(|(g, t)| TickRowData {
                title: g.title.clone().into(),
                line: format!("{} settings", g.settings.len()).into(),
                ticked: *t,
                own: false,
                remove_spoken: Default::default(),
            })
            .collect(),
    ));
}

/// Opens the list of pieces.
pub fn open(w: &SampleWindow) {
    TICKED.with(|t| *t.borrow_mut() = send::ticked_to_start(&groups()));
    TAKE_TICKED.with(|t| t.borrow_mut().clear());
    say(w, "");
    w.set_m2_ok_answered("".into());
    w.set_screen(LIST);
}

/// Wires the pages' callbacks.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_m2_open(move |which| {
        let Some(w) = weak.upgrade() else { return };
        match which {
            1 => {
                fill_send(&w);
                w.set_screen(SEND);
            }
            2 => {
                fill_take(&w);
                w.set_screen(TAKE);
            }
            3 => {
                w.set_m2_ok_answered("".into());
                w.set_screen(IM_OK);
            }
            _ => say(&w, "Drawn only"),
        }
    });
    let weak = w.as_weak();
    w.on_m2_group_toggled(move |i| {
        let Some(w) = weak.upgrade() else { return };
        let all = groups();
        let Some(g) = usize::try_from(i).ok().and_then(|i| all.get(i)) else {
            return;
        };
        TICKED.with(|t| {
            let mut t = t.borrow_mut();
            if let Some(at) = t.iter().position(|id| *id == g.id) {
                t.remove(at);
            } else {
                t.push(g.id.clone());
            }
        });
        fill_send(&w);
    });
    let weak = w.as_weak();
    w.on_m2_send(move || {
        let Some(w) = weak.upgrade() else { return };
        let ticked = TICKED.with(|t| t.borrow().clone());
        if ticked.is_empty() {
            say(&w, "Choose a group first");
            return;
        }
        let pack = make_pack(&ticked);
        let words = match w.get_m2_to() {
            0 => {
                let out = send::to_my_phone(&pack, "sample-phone", "This phone", 0);
                format!("Copied to your other phones ({})", out.share)
            }
            1 => {
                let out = send::to_someone(&pack, "alex", "sample-phone", "This phone", 0);
                format!("Sent to Alex ({})", out.share)
            }
            _ => format!("Saved as {}", send::file_name("Plenty Sample")),
        };
        say(&w, &words);
        w.set_screen(LIST);
    });
    let weak = w.as_weak();
    w.on_m2_take_toggled(move |i| {
        let Some(w) = weak.upgrade() else { return };
        TAKE_TICKED.with(|t| {
            let mut t = t.borrow_mut();
            if let Some(v) = usize::try_from(i).ok().and_then(|i| t.get_mut(i)) {
                *v = !*v;
            }
        });
        fill_take(&w);
    });
    let weak = w.as_weak();
    w.on_m2_use_them(move || {
        let Some(w) = weak.upgrade() else { return };
        let n = TAKE_TICKED.with(|t| t.borrow().iter().filter(|v| **v).count());
        say(&w, &format!("Used {n} groups"));
        w.set_screen(LIST);
    });
    let weak = w.as_weak();
    w.on_m2_decline(move || {
        let Some(w) = weak.upgrade() else { return };
        say(&w, "Nothing changed");
        w.set_screen(LIST);
    });
    let weak = w.as_weak();
    w.on_m2_ok(move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_m2_ok_answered("Ava and Sam know you're OK".into());
    });
    let weak = w.as_weak();
    w.on_m2_call_me(move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_m2_ok_answered("Ava and Sam will ring you soon".into());
    });
}
