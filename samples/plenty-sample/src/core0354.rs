//! Plenty Core 0.35.4 in the sample (a test bench only, made-up data): Settings › Set-up, rerun (K24, Plenty
//! Connect's A14), every set-up step again with today's values and what's new since the set-up; and Getting your
//! things (A23), the join-progress hook's card over made-up apps, in the redesign's pages 41 and 32's words.

use std::cell::RefCell;

use plenty_sync::join_progress::{joining, AppJoin};
use plenty_ui::joining::{app_line, card, page_words};
use plenty_ui::setup_steps::{Choice, Rerun, Step};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{SampleWindow, SetupChoice, Thing};

/// The sample's row for the rerun (Settings › Set-up).
pub const RERUN_ROW: &str = plenty_ui::setup_steps::ROW_ID;

/// The sample's row for Getting your things.
pub const GETTING_ROW: &str = "sample_0354_getting";

/// The pages: the rerun and Getting your things.
const RERUN: i32 = 87;
const GETTING: i32 = 88;

/// The made-up household's set-up, as Plenty Connect's eight steps might be today (set up with 0.35.2).
fn steps() -> Vec<Step> {
    let c = Choice::new;
    vec![
        Step::new(
            "Welcome",
            vec![c("name", "Household name", "The Rivers", "")],
        ),
        Step::new("Admin", vec![c("admin", "Admin", "Alex Tester", "")]),
        Step::new(
            "Region",
            vec![c("region", "Region", "Queensland · scam list", "")],
        ),
        Step::new(
            "Away from home",
            vec![
                c("away", "Away address", "Tailscale · working", ""),
                c("outside", "Test from outside", "Last passed today", ""),
                c(
                    "instant",
                    "Instant sync",
                    "On · changes arrive in seconds",
                    "0.36.0",
                ),
            ],
        ),
        Step::new(
            "Storage",
            vec![c("room", "Room for each person", "50 GB", "")],
        ),
        Step::new(
            "Backups",
            vec![
                c("backups", "Backups", "Every night at 2 am", ""),
                c("offsite", "Off-site copy", "Off", "0.35.3"),
            ],
        ),
        Step::new("People", vec![c("people", "People", "4 joined", "")]),
        Step::new("Done", vec![c("apps", "Apps", "9 of 12 on", "")]),
    ]
}

thread_local! {
    static WALK: RefCell<Rerun> = RefCell::new(Rerun::new(steps(), "0.35.2"));
}

fn shown(list: Vec<&Choice>, new: bool) -> ModelRc<SetupChoice> {
    let rows: Vec<SetupChoice> = list
        .into_iter()
        .map(|c| SetupChoice {
            title: c.title.as_str().into(),
            value: c.value.as_str().into(),
            new,
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn show(w: &SampleWindow) {
    WALK.with(|r| {
        let r = r.borrow();
        w.set_s4_step(i32::try_from(r.at + 1).unwrap_or(1));
        w.set_s4_steps(i32::try_from(r.steps.len()).unwrap_or(1));
        w.set_s4_step_words(r.step_words().into());
        w.set_s4_spoken(r.spoken().into());
        w.set_s4_have(shown(r.have(), false));
        w.set_s4_new(shown(r.new_since(), true));
        w.set_s4_next_label(r.next_label().into());
    });
}

/// Opens the rerun at its first step.
pub fn open_rerun(w: &SampleWindow) {
    WALK.with(|r| *r.borrow_mut() = Rerun::new(steps(), "0.35.2"));
    w.set_s4_said("".into());
    show(w);
    w.set_screen(RERUN);
}

/// Opens Getting your things: three apps joined, one still getting its things, one installing (made up).
pub fn open_getting(w: &SampleWindow) {
    let apps = [
        ("Talk", AppJoin::Joined { got: 212 }, "contact", "contacts"),
        ("To Do", AppJoin::Joined { got: 38 }, "list", "lists"),
        (
            "Calendar",
            AppJoin::Getting {
                so_far: 954,
                of: Some(1080),
            },
            "event",
            "events",
        ),
        ("Find", AppJoin::NotHere, "place", "places"),
    ];
    let states: Vec<AppJoin> = apps.iter().map(|(_, a, _, _)| a.clone()).collect();
    let c = card(&joining(&states), Some(20));
    let (title, line) = page_words("The Rivers");
    w.set_s4_title(title.into());
    w.set_s4_line(line.into());
    w.set_s4_card_title(c.title.into());
    w.set_s4_fraction(c.fraction);
    w.set_s4_left(c.left_line.into());
    w.set_s4_right(c.right_line.into());
    let rows: Vec<Thing> = apps
        .iter()
        .map(|(name, a, one, many)| Thing {
            name: (*name).into(),
            line: app_line(a, one, many).into(),
        })
        .collect();
    w.set_s4_apps(ModelRc::new(VecModel::from(rows)));
    w.set_s4_said("".into());
    w.set_screen(GETTING);
}

/// Wires the rerun's callbacks: Back and Next walk the steps (and leave at either end); a choice says what it
/// would open. Nothing is changed.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_s4_next(move || {
        let Some(w) = weak.upgrade() else { return };
        if WALK.with(|r| r.borrow_mut().next_step()) {
            w.set_s4_said("".into());
            show(&w);
        } else {
            // the page change brings Back's focus back by itself
            w.set_screen(1);
        }
    });
    let weak = w.as_weak();
    w.on_s4_back(move || {
        let Some(w) = weak.upgrade() else { return };
        if WALK.with(|r| r.borrow_mut().back_step()) {
            w.set_s4_said("".into());
            show(&w);
        } else {
            // the page change brings Back's focus back by itself
            w.set_screen(1);
        }
    });
    let weak = w.as_weak();
    w.on_s4_open(move |new, i| {
        let Some(w) = weak.upgrade() else { return };
        let title = WALK.with(|r| {
            let r = r.borrow();
            let list = if new { r.new_since() } else { r.have() };
            usize::try_from(i)
                .ok()
                .and_then(|i| list.get(i).map(|c| c.title.clone()))
        });
        if let Some(t) = title {
            w.set_s4_said(format!("Opens {t}: nothing changes unless you change it").into());
        }
    });
}
