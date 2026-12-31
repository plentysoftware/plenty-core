//! Plenty Core 0.35.3 in the sample (a test bench only, made-up data): a swipe row around a people row that holds,
//! as in Talk's conversation list, which the screens walk swipes (tools/screens.py, swipe_check); and the switching
//! guide (X14) with one of its steps, in the redesign's page 29's words.

use std::cell::RefCell;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{GuideInstruction, GuideStep, SampleWindow};

/// The sample's row for the swipe row (Settings › Swipe a row that holds).
pub const ROW: &str = "sample_0353_swipe";

/// The sample's row for the guide (Settings › Switching guide).
pub const GUIDE_ROW: &str = "sample_0353_guide";

/// The pages: the swipe row, the guide and one step.
const SWIPE: i32 = 84;
const GUIDE: i32 = 85;
const STEP: i32 = 86;

/// The guide's parts (made up for the sample: the app's own words in an app), and whether each is done.
const PARTS: [(&str, &str); 5] = [
    ("Contacts", "Google Contacts or Outlook"),
    ("Calendar", "Google or Outlook calendar"),
    ("Texts and calls", "From Google Messages"),
    ("Photos", "Google Photos or OneDrive"),
    ("Notes and to-dos", "Keep, OneNote, To Do"),
];

thread_local! {
    static DONE: RefCell<[bool; 5]> = const { RefCell::new([true, true, false, false, false]) };
    static OPEN: RefCell<usize> = const { RefCell::new(0) };
}

/// Opens the swipe row's page, with nothing said yet.
pub fn open(w: &SampleWindow) {
    w.set_s3_said("".into());
    w.set_screen(SWIPE);
}

/// Opens the guide, its first two parts done.
pub fn open_guide(w: &SampleWindow) {
    DONE.with(|d| *d.borrow_mut() = [true, true, false, false, false]);
    w.set_s3_said("".into());
    fill_steps(w);
    w.set_screen(GUIDE);
}

fn fill_steps(w: &SampleWindow) {
    let done = DONE.with(|d| *d.borrow());
    let steps: Vec<GuideStep> = PARTS
        .iter()
        .zip(done)
        .map(|((title, line), done)| GuideStep {
            title: (*title).into(),
            line: (*line).into(),
            done,
        })
        .collect();
    w.set_s3_steps(ModelRc::new(VecModel::from(steps)));
}

/// Wires the guide's callbacks.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_s3_open_step(move |i| {
        let Some(w) = weak.upgrade() else { return };
        let Some((i, (title, _))) = usize::try_from(i)
            .ok()
            .and_then(|i| PARTS.get(i).map(|p| (i, p)))
        else {
            return;
        };
        OPEN.with(|o| *o.borrow_mut() = i);
        let steps = [
            // the web address in the quieter line: a long word in the bold title is wider than a small phone's
            // row at large text, and widened the whole page past its margins (round 1's Screens)
            (
                "Open Google Contacts",
                "contacts.google.com, on a computer or this phone's browser",
            ),
            ("Export › vCard", "Choose \"Contacts\", then Export"),
            (
                "Bring it into Talk",
                "Tap the button below and pick the file",
            ),
        ];
        let rows: Vec<GuideInstruction> = steps
            .iter()
            .map(|(title, line)| GuideInstruction {
                title: (*title).into(),
                line: (*line).into(),
            })
            .collect();
        w.set_s3_step_title(format!("{title} from Google").into());
        w.set_s3_instructions(ModelRc::new(VecModel::from(rows)));
        w.set_s3_note(
            "Talk only adds people who aren't already here, and tells you how many came in.".into(),
        );
        w.set_s3_said("".into());
        w.set_screen(STEP);
    });
    let weak = w.as_weak();
    w.on_s3_pick(move || {
        let Some(w) = weak.upgrade() else { return };
        let i = OPEN.with(|o| *o.borrow());
        DONE.with(|d| {
            if let Some(done) = d.borrow_mut().get_mut(i) {
                *done = true;
            }
        });
        fill_steps(&w);
        w.set_s3_said("Picked contacts.vcf: 42 people came in, 3 were already here".into());
    });
    let weak = w.as_weak();
    w.on_s3_open_page(move || {
        let Some(w) = weak.upgrade() else { return };
        // the sample opens nothing: an app hands the address to the phone's browser
        w.set_s3_said("Opens contacts.google.com in the browser".into());
    });
}
