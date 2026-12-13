//! The sample app (see Cargo.toml). Sets PlentyTheme from plenty_ui's Theme, and keeps the person's choices.

use std::cell::RefCell;
use std::rc::Rc;

mod connect;
mod moving;
mod pairing;
mod picking;
mod settings;
mod system;

use plenty_ui::settings::{Row, Value};
use plenty_ui::theme::{Choices, Theme};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

pub(crate) fn show_settings(w: &SampleWindow, st: &settings::State) {
    let p = st.page();
    w.set_settings_title(p.title.clone().into());
    let main = st.stack.is_empty();
    w.set_settings_header(if !st.query.trim().is_empty() {
        SharedString::new()
    } else if main {
        "Plenty sample".into()
    } else {
        p.title.clone().into()
    });
    w.set_settings_line(p.description.clone().into());
    let sections: Vec<SettingsSectionData> = p
        .sections
        .iter()
        .map(|s| SettingsSectionData {
            label: s.label.clone().unwrap_or_default().into(),
            rows: ModelRc::new(VecModel::from(
                s.rows
                    .iter()
                    .map(|r| {
                        let x = r.shown_row();
                        SettingsRowData {
                            kind: x.kind as i32,
                            title: x.title.into(),
                            line: x.line.into(),
                            value: x.value.into(),
                            on: x.on,
                            danger: x.danger,
                            colour: colour(x.colour),
                            has_icon: plenty_ui::icons::svg(&x.icon).is_some(),
                            icon: plenty_ui::icons::svg(&x.icon)
                                .and_then(|b| slint::Image::load_from_svg_data(b).ok())
                                .unwrap_or_default(),
                        }
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect();
    w.set_settings_sections(ModelRc::new(VecModel::from(sections)));
}

slint::include_modules!();

fn colour(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub(crate) fn apply(w: &SampleWindow, c: &Choices) {
    let t = Theme::for_app(c, true, 0x0B4F6C, 0xF2994A);
    let g = w.global::<PlentyTheme>();
    let card = if t.dark {
        if t.page == 0 {
            0x1C1C1E
        } else {
            0x1B2433
        }
    } else {
        0xFFFFFF
    };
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
pub fn run(w: &SampleWindow, client: Option<std::sync::Arc<connect::Phone>>) {
    w.on_send_another_way(system::send_another_way);
    w.on_crash_copied(system::crash_copy);
    system::crash_note(w);
    let weak = w.as_weak();
    w.on_menu_picked(move |i| {
        if let Some(w) = weak.upgrade() {
            if i < 2 {
                w.set_sort_by(i);
            }
            w.set_message(format!("Menu: row {i}").into());
        }
    });
    connect::set(client);
    let choices = Rc::new(RefCell::new(Choices::default()));
    apply(w, &choices.borrow());
    let st = Rc::new(RefCell::new(settings::State::new()));
    // first open, a step at a time
    let all = plenty_ui::first_open::steps(true, false);
    let step = Rc::new(RefCell::new(0usize));
    let show_step = {
        let w = w.as_weak();
        let all = all.clone();
        let step = step.clone();
        move || {
            let Some(w) = w.upgrade() else { return };
            let i = *step.borrow();
            if i >= all.len() {
                w.set_screen(0);
                return;
            }
            let s = plenty_ui::first_open::screen(&all, i, "Plenty sample", None);
            w.set_fo_title(s.title.into());
            w.set_fo_body(s.body.into());
            w.set_fo_tagline(s.tagline.into());
            w.set_fo_points(ModelRc::new(VecModel::from(
                s.points
                    .into_iter()
                    .map(|(t, b)| Point {
                        title: t.into(),
                        body: b.into(),
                    })
                    .collect::<Vec<_>>(),
            )));
            w.set_fo_main(s.main.into());
            w.set_fo_second(s.second.into());
            w.set_fo_label(s.step_label.into());
            w.set_fo_step(i as i32);
            w.set_fo_steps(all.len() as i32);
            w.set_screen(2);
        }
    };
    show_step();
    let link = {
        let all = all.clone();
        move |i: usize| plenty_ui::first_open::screen(&all, i, "Plenty sample", None).second_link
    };
    // the recycle bin, with two things deleted a while ago
    {
        use plenty_ui::words::{fill, word};
        let now = 1_797_134_700_000i64;
        let bin = Rc::new(VecModel::from(vec![
            BinItem {
                title: "Old shopping list".into(),
                line: plenty_ui::bin::line(now - 3 * 86_400_000, now, 660, "dd/MM/yyyy", false)
                    .into(),
            },
            BinItem {
                title: "Draft letter".into(),
                line: plenty_ui::bin::line(now - 27 * 86_400_000, now, 660, "dd/MM/yyyy", false)
                    .into(),
            },
        ]));
        w.set_bin_items(ModelRc::from(bin.clone()));
        w.set_bin_title(word("plenty_bin").into());
        w.set_bin_explain(fill("plenty_bin_info", &["30"]).into());
        w.set_bin_empty_sure(word("plenty_bin_empty_sure").into());
        w.set_bin_nothing(word("plenty_bin_nothing").into());
        w.set_bin_empty_label(word("plenty_bin_empty").into());
        w.set_bin_choose(word("plenty_bin_choose").into());
        w.set_bin_restore(word("plenty_bin_restore").into());
        w.set_bin_forget(word("plenty_bin_delete_forever").into());
        let gone = {
            let bin = bin.clone();
            move |i: i32| {
                if (i as usize) < slint::Model::row_count(bin.as_ref()) {
                    bin.remove(i as usize);
                }
            }
        };
        w.on_bin_put_back(gone.clone());
        w.on_bin_delete(gone);
        w.on_bin_empty(move || bin.set_vec(Vec::new()));
    }
    w.on_fo_next({
        let step = step.clone();
        let show_step = show_step.clone();
        move || {
            *step.borrow_mut() += 1;
            show_step();
        }
    });
    // the other choice: a link (the full privacy policy) opens and stays; anything else goes on
    w.on_fo_other({
        let step = step.clone();
        let link = link.clone();
        move || {
            let at = *step.borrow();
            match link(at) {
                Some(url) => system::open_link(&url),
                None => {
                    *step.borrow_mut() += 1;
                    show_step();
                }
            }
        }
    });
    w.on_settings_tapped({
        let w = w.as_weak();
        let st = st.clone();
        move |s, r| {
            let Some(w) = w.upgrade() else { return };
            if s < 0 {
                st.borrow_mut().stack.clear();
                show_settings(&w, &st.borrow());
                w.set_screen(1);
                return;
            }
            let row = st.borrow().row(s as usize, r as usize);
            match row {
                Some(Row::Page { page, .. }) => {
                    st.borrow_mut().stack.push(page);
                    show_settings(&w, &st.borrow());
                }
                Some(Row::Choice {
                    title,
                    key,
                    options,
                    chosen,
                    ..
                }) => {
                    w.set_choice_title(title.into());
                    w.set_choice_index(
                        options.iter().position(|(v, _)| *v == chosen).unwrap_or(0) as i32
                    );
                    w.set_choice_options(ModelRc::new(VecModel::from(
                        options
                            .iter()
                            .map(|(_, n)| SharedString::from(n.as_str()))
                            .collect::<Vec<_>>(),
                    )));
                    st.borrow_mut().choosing =
                        Some((key, options.into_iter().map(|(v, _)| v).collect()));
                    w.set_dialog(3);
                }
                Some(Row::Action { id: "bin", .. }) => w.set_screen(3),
                Some(Row::Action { id: "paste", .. }) => {
                    w.set_link_text(SharedString::new());
                    w.set_dialog(5);
                }
                Some(Row::Action { id: "sync_now", .. }) => connect::sync_now(&w, &st),
                Some(Row::Action { id: "move", .. }) => {
                    st.borrow_mut().stack.push("move".into());
                    show_settings(&w, &st.borrow());
                }
                Some(Row::Action {
                    id: "move_nearby", ..
                }) => moving::send(&w),
                Some(Row::Action {
                    id: "open_phone", ..
                }) => {
                    st.borrow_mut()
                        .stack
                        .push(plenty_ui::settings::PHONE.into());
                    show_settings(&w, &st.borrow());
                }
                Some(Row::Action {
                    id: "open_folder", ..
                }) => {
                    st.borrow_mut()
                        .stack
                        .push(plenty_ui::settings::FOLDER.into());
                    show_settings(&w, &st.borrow());
                }
                Some(Row::Action { id: "pair", .. }) => {
                    st.borrow_mut().stack.push("pair".into());
                    show_settings(&w, &st.borrow());
                }
                Some(Row::Action {
                    id: "pair_show", ..
                }) => pairing::show(&w),
                Some(Row::Action {
                    id: "pair_scan", ..
                }) => pairing::scan(&w, &st),
                Some(Row::Action {
                    id: id @ ("notifications" | "camera"),
                    ..
                }) => system::ask(&w, &st, id),
                Some(Row::Action {
                    id: id @ ("choose_folder" | "choose_export" | "choose_import" | "sample_share"),
                    ..
                }) => system::files(&w, id),
                Some(Row::Action {
                    id: "sample_crash", ..
                }) => {
                    let none: Option<u8> = None;
                    // a crash on purpose, to show the crash note (the sample is a test bench)
                    let _ = none.expect("a crash on purpose, from the sample's checks");
                }
                Some(Row::Action {
                    id: "sample_date", ..
                }) => system::pick_date(&w),
                Some(Row::Action {
                    id: "sample_picker",
                    ..
                }) => system::open_picker(&w),
                Some(Row::Action {
                    id: "sample_tool", ..
                }) => system::open_pay(&w),
                Some(Row::Action {
                    id: "sample_share_sheet",
                    ..
                }) => system::share_sheet(&w),
                Some(Row::Action {
                    id: id @ ("sample_send_small" | "sample_send_big"),
                    ..
                }) => system::send_once(&w, id == "sample_send_big"),
                Some(Row::Colour {
                    title,
                    key,
                    palette,
                    chosen,
                    ..
                }) => picking::open(&w, &title, key, &palette, chosen),
                Some(Row::Action {
                    id: "move_scan", ..
                }) => moving::receive(&w),
                Some(_) => w.set_message("Not in the sample".into()),
                None => {}
            }
        }
    });
    w.on_choose({
        let w = w.as_weak();
        let st = st.clone();
        let choices = choices.clone();
        move |i| {
            let Some(w) = w.upgrade() else { return };
            let mut s = st.borrow_mut();
            if let Some((key, values)) = s.choosing.take() {
                if let Some(v) = values.get(i as usize) {
                    s.set(key, v);
                }
            }
            *choices.borrow_mut() = s.choices.clone();
            apply(&w, &s.choices);
            drop(s);
            show_settings(&w, &st.borrow());
        }
    });
    w.on_settings_toggled({
        let w = w.as_weak();
        let st = st.clone();
        let choices = choices.clone();
        move |s, r, on| {
            let Some(w) = w.upgrade() else { return };
            let row = st.borrow().row(s as usize, r as usize);
            if let Some(Row::Toggle { key, .. }) = row {
                st.borrow_mut().set(key, &Value::Bool(on));
            }
            let c = st.borrow().choices.clone();
            *choices.borrow_mut() = c.clone();
            apply(&w, &c);
            show_settings(&w, &st.borrow());
        }
    });
    connect::wire(w, &st);
    picking::wire(w, &st, &choices);
    w.on_settings_searched({
        let w = w.as_weak();
        let st = st.clone();
        move |text| {
            let Some(w) = w.upgrade() else { return };
            st.borrow_mut().query = text.to_string();
            show_settings(&w, &st.borrow());
        }
    });
    w.on_settings_back({
        let w = w.as_weak();
        let st = st.clone();
        move || {
            let Some(w) = w.upgrade() else { return };
            if st.borrow_mut().stack.pop().is_none() {
                w.set_screen(0);
                return;
            }
            show_settings(&w, &st.borrow());
        }
    });
    let names = ["Follow the phone", "Light", "Dark", "True black"];
    w.set_theme_name(names[0].into());
    let things = Rc::new(VecModel::from(vec![
        Thing {
            name: "Bins out".into(),
            line: "Tuesday night".into(),
        },
        Thing {
            name: "Renew the car registration".into(),
            line: "Due 3 January".into(),
        },
        Thing {
            name: "Call the plumber".into(),
            line: String::new().into(),
        },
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
            things.push(Thing {
                name: name.into(),
                line: SharedString::new(),
            });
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
    let app_for_client = app.clone();
    if slint::android::init(app).is_err() {
        return;
    }
    // the shell's phone: background work, notifications, permissions (src/system.rs)
    let (scheduled, ran) = system::start(&app_for_client);
    let phone = connect::Phone::new(&app_for_client);
    if let Ok(w) = SampleWindow::new() {
        w.set_key_line(line.into());
        match (scheduled, ran) {
            (Err(e), _) => w.set_message(e.into()),
            (Ok(()), Some(r)) => w.set_message(format!("Background job ran: {}", r.trim()).into()),
            _ => {}
        }
        // opened from the widget, the tile or a shortcut: say where to (the app would go there)
        if let Ok(p) = plenty_shell::phone::Phone::from_app(&app_for_client) {
            if let Some(place) = plenty_shell::widget::opened_at(&p, &["org.plentysoftware.sample.MODE"]) {
                p.log(&format!("opened at {place}"));
                w.set_message(format!("Opened at: {place}").into());
            }
        }
        // the sample's shortcut, set from code as the Kotlin apps do
        if let Ok(p) = plenty_shell::phone::Phone::from_app(&app_for_client) {
            let _ = plenty_shell::widget::set_shortcuts(&p, &[("sample_gst", "GST", "", "gst")]);
        }
        run(&w, phone);
    }
}

/// Makes (or finds) this app's key in the Keystore, signs with it, and checks the signature with its public half.
#[cfg(target_os = "android")]
fn key_check(app: &slint::android::AndroidApp) -> String {
    use plenty_crypto::signing::DeviceKey;
    let key = match plenty_shell::android::KeystoreKey::new(app, &plenty_shell::key_alias("sample"))
    {
        Ok(k) => k,
        Err(e) => return format!("Couldn't reach the Keystore: {e}"),
    };
    let spki = key.public_spki();
    if spki.is_empty() {
        return "The Keystore made no key".into();
    }
    let message = b"plenty-connect-v2 sample check";
    match key.sign(message) {
        Ok(sig) if plenty_crypto::signing::verify(&spki, message, &sig) => format!(
            "In the Keystore; signs and checks ({} byte public key)",
            spki.len()
        ),
        Ok(_) => "Signed, but the signature didn't check".into(),
        Err(e) => format!("Couldn't sign: {e}"),
    }
}

// The functions the shell calls in the sample, with the right names and signatures.
plenty_shell::app_hooks! {
    background: system::job,
    door: system::door,
    notification: system::notice,
    widget: system::widget_view,
}
