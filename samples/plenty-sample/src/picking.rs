//! The sample's colour picker: Make it yours' accent and bar colours.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

use plenty_ui::colour;
use plenty_ui::settings::Value;
use plenty_ui::theme::Choices;
use plenty_ui::words::word;
use slint::{Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};

use crate::settings::State;
use crate::SampleWindow;

struct Picking {
    key: &'static str,
    palette: Vec<u32>,
    colour: u32,
    hue: f32,
    sat: f32,
}

static NOW: Mutex<Option<Picking>> = Mutex::new(None);
const WHEEL: u32 = 240;

fn rgb(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn wheel(v: f32) -> Image {
    let px = colour::wheel_rgba(WHEEL, v);
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &px, WHEEL, WHEEL,
    ))
}

fn show(w: &SampleWindow, p: &Picking, code_too: bool) {
    w.set_colour_chosen(rgb(p.colour));
    if code_too {
        w.set_colour_code(colour::to_hex(p.colour).into());
    }
}

pub fn open(w: &SampleWindow, title: &str, key: &'static str, palette: &[u32], chosen: u32) {
    let (hue, sat, v) = colour::to_hsv(chosen);
    let p = Picking {
        key,
        palette: palette.to_vec(),
        colour: chosen,
        hue,
        sat,
    };
    w.set_colour_title(title.into());
    w.set_colour_palette(ModelRc::new(VecModel::from(
        palette.iter().map(|c| rgb(*c)).collect::<Vec<_>>(),
    )));
    w.set_colour_brightness(v.max(0.05));
    w.set_colour_wheel(wheel(v.max(0.05)));
    w.set_colour_swatch(word("plenty_colour_swatch").into());
    w.set_colour_brightness_label(word("plenty_brightness").into());
    w.set_colour_code_label(word("plenty_hex_colour").into());
    w.set_colour_hint(word("plenty_colour_wheel_hint").into());
    show(w, &p, true);
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
    w.set_dialog(7);
}

pub fn wire(w: &SampleWindow, st: &Rc<RefCell<State>>, choices: &Rc<RefCell<Choices>>) {
    {
        let weak = w.as_weak();
        w.on_colour_swatch_chosen(move |i| {
            if let (Some(win), Some(p)) = (
                weak.upgrade(),
                NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut(),
            ) {
                if let Some(c) = p.palette.get(i as usize) {
                    p.colour = *c;
                    let (h, s, v) = colour::to_hsv(*c);
                    (p.hue, p.sat) = (h, s);
                    win.set_colour_brightness(v.max(0.05));
                    win.set_colour_wheel(wheel(v.max(0.05)));
                    show(&win, p, true);
                }
            }
        });
    }
    {
        let weak = w.as_weak();
        w.on_colour_picked(move |x, y, size| {
            if let (Some(win), Some(p)) = (
                weak.upgrade(),
                NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut(),
            ) {
                if let Some((h, s)) = colour::pick(x, y, size) {
                    (p.hue, p.sat) = (h, s);
                    p.colour = colour::from_hsv(h, s, win.get_colour_brightness());
                    show(&win, p, true);
                }
            }
        });
    }
    {
        let weak = w.as_weak();
        w.on_colour_brightness_moved(move |v| {
            if let (Some(win), Some(p)) = (
                weak.upgrade(),
                NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut(),
            ) {
                p.colour = colour::from_hsv(p.hue, p.sat, v);
                win.set_colour_wheel(wheel(v));
                show(&win, p, true);
            }
        });
    }
    {
        let weak = w.as_weak();
        w.on_colour_code_typed(move |t| {
            if let (Some(win), Some(p)) = (
                weak.upgrade(),
                NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut(),
            ) {
                if let Some(c) = colour::parse_hex(&t) {
                    p.colour = c;
                    let (h, s, _) = colour::to_hsv(c);
                    (p.hue, p.sat) = (h, s);
                    show(&win, p, false);
                }
            }
        });
    }
    {
        let weak = w.as_weak();
        let st = st.clone();
        let choices = choices.clone();
        w.on_colour_use(move || {
            let Some(win) = weak.upgrade() else { return };
            let Some(p) = NOW.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                return;
            };
            st.borrow_mut().set(p.key, &Value::Int(i64::from(p.colour)));
            let c = st.borrow().choices.clone();
            *choices.borrow_mut() = c.clone();
            crate::apply(&win, &c);
            crate::show_settings(&win, &st.borrow());
        });
    }
}
