//! The sample's "Core 0.34.0 pieces" screen (Settings › Sample checks): one page for each look piece Plenty Core
//! 0.34.0 adds for the apps' 0.23.0, with made-up things. What happened shows at the top of each page.

use slint::{ComponentHandle, Weak};

use crate::SampleWindow;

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

/// Wires the pages once, at start.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_c4_tapped(move |id| tapped(&weak, id.as_str()));
}

fn tapped(weak: &Weak<SampleWindow>, id: &str) {
    match id {
        // the screens check's busy step: the loading bar must be in the top bar within 300 ms, and gone after
        "wait" => {
            say(weak, "Waiting 3 seconds…");
            let w = weak.clone();
            crate::while_busy(
                || std::thread::sleep(std::time::Duration::from_secs(3)),
                move |()| say(&w, "Done waiting"),
            );
        }
        _ => say(weak, id),
    }
}
