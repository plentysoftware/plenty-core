//! The sample's colour picker: Make it yours' accent and bar colours.

use std::cell::RefCell;
use std::rc::Rc;

use plenty_ui::settings::Value;
use plenty_ui::theme::Choices;
use slint::ComponentHandle;

use crate::settings::State;
use crate::SampleWindow;

/// Opens the colour picker (Plenty Core's colour_glue).
pub fn open(w: &SampleWindow, title: &str, key: &'static str, palette: &[u32], chosen: u32) {
    crate::open_colour(w, title, key, palette, chosen);
}

/// Wires it: the colour chosen goes into the setting and the theme.
pub fn wire(w: &SampleWindow, st: &Rc<RefCell<State>>, choices: &Rc<RefCell<Choices>>) {
    let weak = w.as_weak();
    let st = st.clone();
    let choices = choices.clone();
    crate::wire_colour(w, move |key, colour| {
        let Some(win) = weak.upgrade() else { return };
        st.borrow_mut().set(key, &Value::Int(i64::from(colour)));
        let c = st.borrow().choices.clone();
        *choices.borrow_mut() = c.clone();
        crate::apply(&win, &c);
        crate::show_settings(&win, &st.borrow());
    });
}
