//! The sample app (see Cargo.toml). Sets PlentyTheme from plenty_ui's Theme, and keeps the person's choices.

use std::cell::RefCell;
use std::rc::Rc;

mod alarms;
mod bin_pieces;
mod budget_pieces;
mod camera_pieces;
mod clock_pieces;
mod connect;
mod core033;
mod core034;
mod core0347;
mod core0350_lock;
mod core0350_pages;
mod core0350_shell;
mod core0350_sync;
mod core0351;
mod core0352;
mod core0352_send;
mod core0353;
mod core0354;
mod moving;
mod notes_pieces;
mod pairing;
mod picking;
mod plants_pieces;
mod recipes_pieces;
mod recorder_pieces;
mod settings;
mod system;
mod todo_pieces;
mod todo_shell;
mod wallet_pieces;
mod warranty_pieces;
mod weather_pieces;

use plenty_ui::settings::{Row, Value};
use plenty_ui::theme::Choices;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

pub(crate) fn show_settings(w: &SampleWindow, st: &settings::State) {
    let p = st.page();
    w.set_settings_title(p.title.clone().into());
    w.set_settings_rename(p.id == plenty_ui::settings::ids::ABOUT);
    let main = st.stack.is_empty();
    w.set_settings_header(if !st.query.trim().is_empty() {
        SharedString::new()
    } else if main {
        "Plenty sample".into()
    } else {
        p.title.clone().into()
    });
    w.set_settings_line(p.description.clone().into());
    // the header card's icon (Plenty Core 0.11.0): the app's own on the main page, the row's icon on the others
    let icon = if !st.query.trim().is_empty() {
        String::new()
    } else if main {
        plenty_ui::shared::HEADER_APP_ICON.to_string()
    } else {
        plenty_ui::settings::icon_for_page(&settings::app(), &p.id)
    };
    let (img, has, is_app) = settings_header_icon(
        &icon,
        plenty_ui::icons::svg("plenty-software").unwrap_or(b""),
    );
    w.set_settings_header_icon(img);
    w.set_settings_has_header_icon(has);
    w.set_settings_header_is_app(is_app);
    w.set_settings_sections(settings_sections(&p));
}

slint::include_modules!();
plenty_ui::slint_glue!(SampleWindow);
plenty_ui::colour_glue!(SampleWindow, 7);
// Join Plenty Connect, the one join flow (Plenty Core 0.33.0): `join_open`, `join_back`, `join_close`
plenty_ui::join_glue!(SampleWindow);
// the loading bar (Plenty Core 0.34.0): `wire_busy`, `while_busy`
plenty_ui::busy_glue!(SampleWindow);
// menus Rust opens (Plenty Core 0.34.0): `open_centred`, `open_sort`, `open_anchored`, `set_blur`
plenty_ui::menu_glue!(SampleWindow);
// the one dialog Rust opens (Plenty Core 0.34.3): `open_confirm`, `open_password`, `close_ask`
plenty_ui::ask_glue!(SampleWindow);
// the share menu and the QR code over everything (Plenty Core 0.34.7): `open_share`, `open_qr`
plenty_ui::share_menu_glue!(SampleWindow);
// selection's bulk actions off the screen's thread (Plenty Core 0.34.7): `run_bulk`
plenty_ui::bulk_glue!(SampleWindow);
// Choose what to export or import (Plenty Core 0.34.6): `open_choose`, `close_choose`
plenty_ui::choose_glue!(SampleWindow);
// Core's answers to the shared Settings rows (Plenty Core 0.34.3): `answer_shared_row`, `toggled_shared`
plenty_ui::shared_rows_glue!(SampleWindow);
// App lock over everything (Plenty Core 0.34.9): `open_lock`, `wire_lock`, `lock_showing`
plenty_ui::lock_glue!(SampleWindow);
// the start work that waits for the first frame (Plenty Core 0.34.4)
plenty_ui::first_frame_glue!(SampleWindow);

/// What the sample does for Core's shared Settings rows: a pretend folder lock and backup, kept while it runs.
struct SampleRows;

static SAMPLE_LOCK: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static SAMPLE_BACKUP_PASSWORD: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// How the sample's sync files are locked now (the Sync through a folder page shows it).
pub(crate) fn sample_lock() -> String {
    let l = SAMPLE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if l.is_empty() {
        "backup".into()
    } else {
        l
    }
}

impl plenty_ui::shared_rows::SharedRowsPhone for SampleRows {
    fn sync_lock(&self) -> String {
        sample_lock()
    }
    fn has_backup_password(&self) -> bool {
        SAMPLE_BACKUP_PASSWORD.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn set_sync_lock(
        &self,
        lock: &str,
        _password: Option<String>,
        done: plenty_ui::shared_rows::Done,
    ) {
        *SAMPLE_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = lock.to_string();
        done(format!("Sync files: {lock}"));
    }
    fn set_backup_password(&self, password: Option<String>, done: plenty_ui::shared_rows::Done) {
        SAMPLE_BACKUP_PASSWORD.store(password.is_some(), std::sync::atomic::Ordering::Relaxed);
        done(String::new());
    }
    fn back_up_now(&self, done: plenty_ui::shared_rows::Done) {
        done(plenty_ui::words::word("plenty_backups_done").to_string());
    }
}

fn sample_rows() -> std::sync::Arc<dyn plenty_ui::shared_rows::SharedRowsPhone + Send + Sync> {
    std::sync::Arc::new(SampleRows)
}

/// What a shared row did: said over the page, which is drawn again (the lock's value changes).
fn sample_said(w: &SampleWindow, words: String) {
    if !words.is_empty() {
        w.set_message(words.into());
    }
    w.invoke_settings_redraw();
}

pub(crate) fn apply(w: &SampleWindow, c: &Choices) {
    apply_theme(w, c, true, 0x0B4F6C, 0xF2994A);
}

/// Runs the sample.
pub fn run(w: &SampleWindow, client: Option<std::sync::Arc<connect::Phone>>) {
    // a tab chosen is timed to its frame (plenty_ui::timing, Screens' speed check)
    w.on_tab_marked(|| plenty_ui::timing::mark("tab"));
    wire_busy(w);
    core034::wire(w);
    core0347::wire_sample_lock(w);
    core0351::wire(w);
    core0352::wire(w);
    core0352_send::wire(w);
    core0353::wire(w);
    core0354::wire(w);
    let weak = w.as_weak();
    w.on_mp_open(move |from| {
        if let Some(w) = weak.upgrade() {
            system::open_picker(&w, from);
        }
    });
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
        // the two made-up things, as they were deleted
        fn made_up(now: i64) -> Vec<BinItem> {
            vec![
                BinItem {
                    title: plenty_ui::words::no_lone_word("Old shopping list").into(),
                    line: plenty_ui::bin::line(now - 3 * 86_400_000, now, 660, "dd/MM/yyyy", false)
                        .into(),
                },
                BinItem {
                    title: "Draft letter".into(),
                    line: plenty_ui::bin::line(
                        now - 27 * 86_400_000,
                        now,
                        660,
                        "dd/MM/yyyy",
                        false,
                    )
                    .into(),
                },
            ]
        }
        let now = 1_797_134_700_000i64;
        let bin = Rc::new(VecModel::from(made_up(now)));
        w.set_bin_items(ModelRc::from(bin.clone()));
        w.set_bin_title(word("plenty_bin").into());
        w.set_bin_explain(fill("plenty_bin_info", &["30"]).into());
        w.set_bin_empty_sure(word("plenty_bin_empty_sure").into());
        w.set_bin_nothing(word("plenty_bin_nothing").into());
        w.set_bin_empty_label(word("plenty_bin_empty").into());
        w.set_bin_choose(word("plenty_bin_choose").into());
        w.set_bin_restore(plenty_ui::words::no_lone_word(word("plenty_bin_restore")).into());
        w.set_bin_forget(word("plenty_bin_delete_forever").into());
        let gone = {
            let bin = bin.clone();
            move |i: i32| {
                if (i as usize) < slint::Model::row_count(bin.as_ref()) {
                    bin.remove(i as usize);
                }
                // the made-up bin fills again once the last thing is brought back, so the rows the bin shows only
                // while it has things (Export the bin) are still there to try (Screens 50933567359)
                if slint::Model::row_count(bin.as_ref()) == 0 {
                    bin.set_vec(made_up(now));
                }
            }
        };
        w.on_bin_put_back(gone.clone());
        w.on_bin_delete(gone);
        // Empty bin, selecting and the big jobs (Plenty Core 0.34.9)
        bin_pieces::wire(w);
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
        let all = all.clone();
        let w = w.as_weak();
        move || {
            let at = *step.borrow();
            // Join your household server?'s Join: first open ends, and the one join flow opens over the app
            if all.get(at) == Some(&plenty_ui::first_open::Step::Join) {
                *step.borrow_mut() = all.len();
                show_step();
                if let Some(w) = w.upgrade() {
                    connect::open_join(&w);
                }
                return;
            }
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
            // a row with a line under it acts as the row itself
            let row = st
                .borrow()
                .row(s as usize, r as usize)
                .map(|r| r.base().clone());
            match row {
                Some(Row::Fixed {
                    info: Some(info), ..
                }) => w.set_message(info.into()),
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
                    // never one word alone on the title's last line (Plenty Core 0.34.8)
                    w.set_choice_title(plenty_ui::words::no_lone_word(&title).into());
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
                // Plenty Connect's Join Plenty Connect: the one join flow
                Some(Row::Action { id, .. }) if id == plenty_ui::join_start::JOIN_ID => {
                    connect::open_join(&w)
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
                    id: "sample_lock_waits",
                    ..
                }) => core0350_lock::waits(&w),
                Some(Row::Action {
                    id: "sample_data_lock",
                    ..
                }) => core0350_lock::data_lock(&w),
                Some(Row::Action {
                    id: "sample_bulk", ..
                }) => core0347::bulk_delete(&w),
                Some(Row::Action {
                    id: "sample_share_card",
                    ..
                }) => core0347::share_card(&w),
                Some(Row::Action {
                    id: "sample_screenshot_notice",
                    ..
                }) => core0347::screenshot_notice(&w),
                Some(Row::Action {
                    id: "sample_screenshot_twice",
                    ..
                }) => core0347::screenshot_notice_twice(&w),
                // Plenty Core 0.35.0's shell pieces: emergency numbers, push apps, TVs to cast to
                Some(Row::Action {
                    id: id @ ("sample_emergency" | "sample_push_apps" | "sample_tvs"),
                    ..
                }) => core0350_shell::tap(&w, id),
                // Plenty Core 0.35.0's sync pieces (core0350_sync.rs)
                Some(Row::Action { id, .. }) if core0350_sync::handles(id) => {
                    core0350_sync::tapped(&w, id)
                }
                // the screens check's self-test (the `selftest` feature only, never in a release)
                #[cfg(feature = "selftest")]
                Some(Row::Action {
                    id: "selftest_away",
                    ..
                }) => system::stay_away(),
                #[cfg(feature = "selftest")]
                Some(Row::Action {
                    id: "selftest_after",
                    ..
                }) => {
                    settings::drop_row();
                    show_settings(&w, &st.borrow());
                    w.set_message("Self-test: the row under this one dropped out".into());
                }
                // each says which it is, so two in a row never look the same on screen
                #[cfg(feature = "selftest")]
                Some(Row::Action {
                    id: "selftest_cut_off",
                    title,
                    ..
                }) => w.set_message(format!("{title}: tapped").into()),
                Some(Row::Action {
                    id: "sample_picker",
                    ..
                }) => system::open_picker(&w, 1),
                Some(Row::Action {
                    id: "sample_tool", ..
                }) => system::open_pay(&w),
                Some(Row::Action {
                    id: "sample_clock", ..
                }) => clock_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_todo", ..
                }) => todo_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_weather",
                    ..
                }) => weather_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_wallet",
                    ..
                }) => wallet_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_warranty",
                    ..
                }) => warranty_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_budget",
                    ..
                }) => budget_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_recipes",
                    ..
                }) => recipes_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_camera",
                    ..
                }) => camera_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_recorder",
                    ..
                }) => recorder_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_notes", ..
                }) => notes_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_plants",
                    ..
                }) => plants_pieces::open(&w),
                Some(Row::Action {
                    id: "sample_music", ..
                }) => w.set_screen(29),
                Some(Row::Action {
                    id: "sample_033", ..
                }) => core033::open(&w),
                Some(Row::Action {
                    id: "sample_034", ..
                }) => core034::open(&w),
                Some(Row::Action {
                    id: "sample_0348", ..
                }) => core0347::open_look(&w),
                Some(Row::Action {
                    id: core0351::ROW,
                    ..
                }) => core0351::open(&w),
                Some(Row::Action {
                    id: core0352::ROW,
                    ..
                }) => core0352::open(&w),
                Some(Row::Action {
                    id: core0352_send::ROW,
                    ..
                }) => core0352_send::open(&w),
                Some(Row::Action {
                    id: core0353::ROW,
                    ..
                }) => core0353::open(&w),
                Some(Row::Action {
                    id: core0353::GUIDE_ROW,
                    ..
                }) => core0353::open_guide(&w),
                Some(Row::Action {
                    id: core0354::RERUN_ROW,
                    ..
                }) => core0354::open_rerun(&w),
                Some(Row::Action {
                    id: core0354::GETTING_ROW,
                    ..
                }) => core0354::open_getting(&w),
                // Core 0.35.2's Widgets, tiles and shortcuts: the widget's settings, and asking for the tile
                Some(Row::Action { id, .. }) if core0352::answers(id) => {
                    let st = st.clone();
                    core0352::tapped(&w, id, move |w| show_settings(w, &st.borrow()));
                }
                Some(Row::Action {
                    id: "sample_people",
                    ..
                }) => core034::open_people(&w),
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
                // the self-test's dead button: nothing at all changes on screen
                #[cfg(feature = "selftest")]
                Some(Row::Action {
                    id: "selftest_dead",
                    ..
                }) => {}
                // Lock the sync files and Back up now: Core answers them (Plenty Core 0.34.3)
                Some(Row::Action {
                    id: id @ (plenty_ui::shared_rows::FOLDER_LOCK | plenty_ui::shared_rows::BACKUP_NOW),
                    ..
                }) => {
                    answer_shared_row(&w, id, sample_rows(), sample_said);
                }
                // Core 0.35.0's pages' own actions
                Some(Row::Action { id, .. }) if core0350_pages::answers(id) => {
                    core0350_pages::tapped(&w, id)
                }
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
            if let Some(kind) = row.as_ref().and_then(Row::sends_kind) {
                w.set_message(format!("Sends {kind}: {}", if on { "on" } else { "off" }).into());
            }
            if let Some(Row::Toggle { key, .. }) = row.as_ref().map(Row::base) {
                // the backup password: Core asks for it (Plenty Core 0.34.3), and the page is drawn again when done
                if toggled_shared(&w, key, on, sample_rows(), sample_said) {
                    return;
                }
                // the self-test's stuck switch keeps its off, drawn again as it was
                if !(cfg!(feature = "selftest") && *key == "selftest_stuck") {
                    st.borrow_mut().set(key, &Value::Bool(on));
                }
                // Hide from screenshots: FLAG_SECURE follows it, and a screenshot tried opens the notice (0.34.7)
                if *key == "plenty_secure_screen" {
                    core0347::hide_screens(&w, on);
                }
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
    w.on_settings_redraw({
        let w = w.as_weak();
        let st = st.clone();
        move || {
            let Some(w) = w.upgrade() else { return };
            if w.get_screen() == 1 {
                show_settings(&w, &st.borrow());
            }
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
    #[cfg(target_os = "android")]
    start_mark("event loop");
    let _ = w.run();
}

/// How long each part of the start took, in ms from `android_main` (Plenty Core 0.34.4, the start speed round): put in
/// the log once the first frame is drawn, as "start: …".
#[cfg(target_os = "android")]
static START: std::sync::Mutex<Vec<(&str, u128)>> = std::sync::Mutex::new(Vec::new());
#[cfg(target_os = "android")]
static START_AT: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
fn start_mark(what: &'static str) {
    let ms = START_AT
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis();
    if let Ok(mut m) = START.lock() {
        m.push((what, ms));
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    start_mark("main");
    let line = key_check(&app);
    start_mark("key");
    let app_for_client = app.clone();
    if slint::android::init(app).is_err() {
        return;
    }
    start_mark("slint");
    // the shell's phone: background work, notifications, permissions (src/system.rs)
    let (scheduled, ran) = system::start(&app_for_client);
    start_mark("shell");
    let phone = connect::Phone::new(&app_for_client);
    start_mark("connect");
    // Core's round gets the sample's data once; the repeat follows the kept choice (15 minutes)
    if let Some(p) = &phone {
        plenty_shell::sync_job::register(p.clone());
        if let Some(shell) = system::phone() {
            let _ = plenty_shell::sync_job::ensure(shell);
        }
    }
    start_mark("sync job");
    if let Ok(w) = SampleWindow::new() {
        start_mark("window");
        // the data key was lost for good at this start: say so once (plenty_ui::data_lock::started_again)
        if connect::take_started_again() {
            let (title, body, _) = plenty_ui::data_lock::started_again("Sample", false);
            w.set_message(format!("{title}. {body}").into());
        }
        // the start work the first screen doesn't need waits for its first frame (Plenty Core 0.34.4), and each time
        // marked (the start, a tab chosen) goes to the log once its frame is drawn, for Screens' speed check: the
        // sample's own times, Plenty Core's baseline (plenty_ui::timing, Plenty Core 0.35.0). One rendering notifier
        // does both, as a window has only one
        plenty_ui::timing::start();
        let _ = w.window().set_rendering_notifier(|state, _| {
            if matches!(state, slint::RenderingState::AfterRendering) {
                plenty_ui::first_frame::first_frame_drawn();
                if let Some(line) = plenty_ui::timing::line() {
                    if let Some(phone) = system::phone() {
                        phone.log(&line);
                    }
                }
            }
        });
        plenty_ui::first_frame::after_first_frame(|| {
            start_mark("first frame");
            if let (Some(phone), Ok(m)) = (system::phone(), START.lock()) {
                let parts: Vec<String> = m.iter().map(|(w, ms)| format!("{w} {ms}")).collect();
                phone.log(&format!("start: {}", parts.join(", ")));
            }
        });
        w.set_key_line(line.into());
        match (scheduled, ran) {
            (Err(e), _) => w.set_message(e.into()),
            (Ok(()), Some(r)) => w.set_message(format!("Background job ran: {}", r.trim()).into()),
            _ => {}
        }
        // opened from the widget, the tile or a shortcut: say where to (the app would go there)
        if let Ok(p) = plenty_shell::phone::Phone::from_app(&app_for_client) {
            if let Some(place) =
                plenty_shell::widget::opened_at(&p, &["org.plentysoftware.sample.MODE"])
            {
                p.log(&format!("opened at {place}"));
                w.set_message(format!("Opened at: {place}").into());
                // the shell's Clock pieces, tried out from adb (src/alarms.rs)
                if let Some(phone) = system::phone() {
                    alarms::try_out(phone, &place);
                    todo_shell::try_out(phone, &place);
                }
            }
        }
        // the sample's shortcut, set from code as the Kotlin apps do, once the first frame is drawn
        let for_shortcut = app_for_client.clone();
        plenty_ui::first_frame::after_first_frame(move || {
            if let Ok(p) = plenty_shell::phone::Phone::from_app(&for_shortcut) {
                let _ =
                    plenty_shell::widget::set_shortcuts(&p, &[("sample_gst", "GST", "", "gst")]);
            }
        });
        start_mark("run");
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
    alarm: alarms::event,
    reminder: todo_shell::reminder_event,
    table: todo_shell::table,
    sync: connect::sync_app,
}
