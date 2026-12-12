//! The sample app (see Cargo.toml). Sets PlentyTheme from plenty_ui's Theme, and keeps the person's choices.

use std::cell::RefCell;
use std::rc::Rc;

use plenty_ui::theme::{Choices, Theme};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

slint::include_modules!();

fn colour(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn apply(w: &SampleWindow, c: &Choices) {
    let t = Theme::for_app(c, true, 0x0B4F6C, 0xF2994A);
    let g = w.global::<PlentyTheme>();
    let card = if t.dark { if t.page == 0 { 0x1C1C1E } else { 0x1B2433 } } else { 0xFFFFFF };
    g.set_page(colour(t.page));
    g.set_card(colour(card));
    g.set_text(colour(t.text));
    g.set_quiet(colour(t.hint_on(card)));
    g.set_bar(colour(t.bar));
    g.set_on_bar(colour(t.on_bar));
    g.set_accent(colour(t.accent));
    g.set_on_accent(colour(t.on_accent));
    g.set_text_accent(colour(t.text_accent));
    g.set_danger(colour(if t.dark { 0xFF6B6B } else { 0xD93A3A }));
    g.set_corner(t.corner);
    g.set_space(t.space);
    g.set_touch(t.touch);
    g.set_bold(c.bold);
    g.set_reduce_motion(c.reduce_motion);
}

/// Runs the sample.
pub fn run(w: &SampleWindow) {
    let choices = Rc::new(RefCell::new(Choices::default()));
    apply(w, &choices.borrow());
    let names = ["Follow the phone", "Light", "Dark", "True black"];
    w.set_theme_name(names[0].into());
    let things = Rc::new(VecModel::from(vec![
        Thing { name: "Bins out".into(), line: "Tuesday night".into() },
        Thing { name: "Renew the car registration".into(), line: "Due 3 January".into() },
        Thing { name: "Call the plumber".into(), line: String::new().into() },
    ]));
    w.set_things(ModelRc::from(things.clone()));
    let removed: Rc<RefCell<Option<Thing>>> = Rc::new(RefCell::new(None));

    w.on_use_theme({
        let w = w.as_weak();
        let choices = choices.clone();
        move |i| {
            let Some(w) = w.upgrade() else { return };
            choices.borrow_mut().theme_mode = i;
            w.set_theme_name(names.get(i as usize).copied().unwrap_or(names[0]).into());
            apply(&w, &choices.borrow());
        }
    });
    w.on_accessibility_changed({
        let w = w.as_weak();
        let choices = choices.clone();
        move || {
            let Some(w) = w.upgrade() else { return };
            let mut c = choices.borrow_mut();
            c.bold = w.get_bold();
            c.high_contrast = w.get_high_contrast();
            c.big_touch = w.get_big_touch();
            apply(&w, &c);
        }
    });
    w.on_add({
        let w = w.as_weak();
        let things = things.clone();
        move |name: SharedString| {
            let Some(w) = w.upgrade() else { return };
            let name = name.trim().to_string();
            if name.is_empty() {
                w.set_new_problem("Give it a name first.".into());
                return;
            }
            w.set_new_problem(SharedString::new());
            things.push(Thing { name: name.into(), line: SharedString::new() });
            w.set_dialog(0);
            w.set_message("Added".into());
        }
    });
    w.on_undo({
        let w = w.as_weak();
        let things = things.clone();
        let removed = removed.clone();
        move || {
            let Some(w) = w.upgrade() else { return };
            if let Some(t) = removed.borrow_mut().take() {
                things.push(t);
            } else if slint::Model::row_count(things.as_ref()) > 0 {
                things.remove(slint::Model::row_count(things.as_ref()) - 1);
            }
            w.set_message(SharedString::new());
        }
    });
    let _ = w.run();
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let line = key_check(&app);
    if slint::android::init(app).is_err() {
        return;
    }
    if let Ok(w) = SampleWindow::new() {
        w.set_key_line(line.into());
        run(&w);
    }
}

/// Makes (or finds) this app's key in the Keystore, signs with it, and checks the signature with its public half.
#[cfg(target_os = "android")]
fn key_check(app: &slint::android::AndroidApp) -> String {
    use plenty_crypto::signing::DeviceKey;
    let key = match plenty_shell::android::KeystoreKey::new(app, &plenty_shell::key_alias("sample")) {
        Ok(k) => k,
        Err(e) => return format!("Couldn't reach the Keystore: {e}"),
    };
    let spki = key.public_spki();
    if spki.is_empty() {
        return "The Keystore made no key".into();
    }
    let message = b"plenty-connect-v2 sample check";
    match key.sign(message) {
        Ok(sig) if plenty_crypto::signing::verify(&spki, message, &sig) => format!("In the Keystore; signs and checks ({} byte public key)", spki.len()),
        Ok(_) => "Signed, but the signature didn't check".into(),
        Err(e) => format!("Couldn't sign: {e}"),
    }
}
