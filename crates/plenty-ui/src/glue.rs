//! The glue between plenty-ui's rules and each app's Slint window (Plenty Core 0.10.0). Slint makes its types inside
//! each app, so this is a macro the app calls once, after `slint::include_modules!()`:
//!
//! ```ignore
//! slint::include_modules!();
//! plenty_ui::slint_glue!(CalcWindow);
//! // then: apply_theme(&w, &choices, phone_dark, 0xB3471D, 0xFF8A4C);
//! //       w.set_settings_sections(settings_sections(&page));
//! ```

/// Makes `apply_theme(&window, &choices, phone_dark, app_bar, app_accent)` (the person's look onto `PlentyTheme`)
/// and `settings_sections(&page)` (a Settings page as the `SettingsList` piece draws it) for the app's window type.
/// A second argument, `fn(&str) -> Option<&'static [u8]>`, gives the app's own icons (SVG) for its own rows.
#[macro_export]
macro_rules! slint_glue {
    ($window:ty) => {
        $crate::slint_glue!($window, |_: &str| -> Option<&'static [u8]> { None });
    };
    // with the app's own icons (Calculator's Numbers and keys): looked up when Plenty Core has none by that name
    ($window:ty, $app_icon:expr) => {
        fn plenty_colour(c: u32) -> slint::Color {
            slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
        }

        /// The person's look onto the window's `PlentyTheme`.
        #[allow(dead_code)]
        pub(crate) fn apply_theme(
            w: &$window,
            c: &$crate::theme::Choices,
            phone_dark: bool,
            bar: u32,
            accent: u32,
        ) {
            apply_theme_over(w, c, phone_dark, bar, accent, None);
        }

        /// [`apply_theme`] with an app's own colours laid over it (`theme::Overlay`; Little Joey's night look).
        #[allow(dead_code)]
        pub(crate) fn apply_theme_over(
            w: &$window,
            c: &$crate::theme::Choices,
            phone_dark: bool,
            bar: u32,
            accent: u32,
            over: Option<&$crate::theme::Overlay>,
        ) {
            use slint::ComponentHandle;
            let base = $crate::theme::Theme::for_app(c, phone_dark, bar, accent);
            let t = match over {
                Some(o) => base.overlay(o),
                None => base,
            };
            let g = w.global::<PlentyTheme>();
            let card = $crate::theme::card_on(t.page, t.dark);
            g.set_page(plenty_colour(t.page));
            g.set_card(plenty_colour(card));
            g.set_text(plenty_colour(t.text));
            // the hint grey, 4.5:1 on every surface (Plenty Core 0.35.0, DES-05)
            g.set_quiet(plenty_colour(t.hint()));
            g.set_bar(plenty_colour(t.bar));
            g.set_on_bar(plenty_colour(t.on_bar));
            g.set_accent(plenty_colour(t.accent));
            g.set_on_accent(plenty_colour(t.on_accent));
            g.set_text_accent(plenty_colour(t.text_accent));
            // Edition 5's surfaces and the faint row line (Plenty Core 0.34.8; the Standard 5.0.0 §0c A3, B11)
            let field = $crate::theme::field_on(t.page, t.dark);
            g.set_raised(plenty_colour($crate::theme::raised_on(t.page, t.dark)));
            g.set_field(plenty_colour(field));
            g.set_field_accent(plenty_colour($crate::theme::readable_text_accent(
                t.text_accent,
                field,
                field,
                c.high_contrast,
            )));
            // every ⓘ blue (Plenty Core 0.34.8; Declan, 26 Dec)
            g.set_info(plenty_colour($crate::theme::info_on(t.dark)));
            // the app lock's typed digits, read as how many (Plenty Core 0.34.8): words, never English in the piece
            {
                use $crate::words::word;
                g.set_lock_none_entered(word("plenty_core_lock_none_entered").into());
                g.set_lock_one_entered(word("plenty_core_lock_one_entered").into());
                let many = word("plenty_core_lock_many_entered");
                let (before, after) = many.split_once("%d").unwrap_or(("", many));
                g.set_lock_many_before(before.into());
                g.set_lock_many_after(after.into());
            }
            let line = $crate::theme::line_on(t.dark);
            g.set_line(slint::Color::from_argb_u8(
                (line >> 24) as u8,
                (line >> 16) as u8,
                (line >> 8) as u8,
                line as u8,
            ));
            g.set_danger(plenty_colour(if t.dark { 0xFF6B6B } else { 0xD93A3A }));
            g.set_over(plenty_colour($crate::chart::over_colour(t.dark)));
            g.set_money_in(plenty_colour($crate::chart::money_in_colour(t.dark)));
            g.set_hang_up(plenty_colour($crate::people::HANG_UP));
            g.set_on_hang_up(plenty_colour($crate::people::ink($crate::people::HANG_UP)));
            // the call bar (Plenty Core 0.34.1): the accent the person chose, or green; orange while muted
            let call = $crate::people::call_colour(c.accent);
            g.set_call(plenty_colour(call));
            g.set_on_call(plenty_colour($crate::people::ink(call)));
            g.set_call_muted(plenty_colour($crate::people::CALL_MUTED));
            g.set_on_call_muted(plenty_colour($crate::people::ink(
                $crate::people::CALL_MUTED,
            )));
            g.set_corner(t.corner);
            g.set_space(t.space);
            // Simple mode (Plenty Core 0.35.0) makes the touch size and text bigger and the motion calmer
            g.set_touch($crate::accessibility::touch(c, &t));
            g.set_bold(c.bold);
            // the app's Text size on the phone's (Plenty Core 0.34.1): PlentyWindow reads the phone's again
            g.set_text_size($crate::accessibility::text_size(c, &t));
            g.set_text_check(g.get_text_check().wrapping_add(1));
            g.set_reduce_motion($crate::accessibility::reduce_motion(c));
            g.set_no_swiping(c.no_swiping);
            g.set_simple(c.simple_mode);
        }

        /// The header card's icon for a page (Plenty Core 0.11.0): `name` from `Nav::header_icon`; `app_logo` is the
        /// app's own icon (its launcher SVG). Gives the picture, whether there is one, and whether it's the app's.
        #[allow(dead_code)]
        pub(crate) fn settings_header_icon(
            name: &str,
            app_logo: &'static [u8],
        ) -> (slint::Image, bool, bool) {
            let app_icon: fn(&str) -> Option<&'static [u8]> = $app_icon;
            let (svg, is_app) = if name == $crate::shared::HEADER_APP_ICON {
                (Some(app_logo), true)
            } else {
                ($crate::icons::svg(name).or_else(|| app_icon(name)), false)
            };
            match svg.and_then(|b| slint::Image::load_from_svg_data(b).ok()) {
                Some(img) => (img, true, is_app),
                None => (slint::Image::default(), false, false),
            }
        }

        /// A Settings page's sections as `SettingsList` draws them (each row's icon tinted by the piece).
        #[allow(dead_code)]
        pub(crate) fn settings_sections(
            p: &$crate::settings::Page,
        ) -> slint::ModelRc<SettingsSectionData> {
            let sections: Vec<SettingsSectionData> = p
                .sections
                .iter()
                .map(|s| SettingsSectionData {
                    label: s.label.clone().unwrap_or_default().into(),
                    rows: slint::ModelRc::new(slint::VecModel::from(
                        s.rows
                            .iter()
                            .map(|r| {
                                let x = r.shown_row();
                                let app_icon: fn(&str) -> Option<&'static [u8]> = $app_icon;
                                let svg = $crate::icons::svg(&x.icon).or_else(|| app_icon(&x.icon));
                                SettingsRowData {
                                    kind: x.kind as i32,
                                    title: x.title.into(),
                                    line: x.line.into(),
                                    value: x.value.into(),
                                    on: x.on,
                                    danger: x.danger,
                                    colour: plenty_colour(x.colour),
                                    has_icon: svg.is_some(),
                                    opens: x.opens,
                                    own_colours: $crate::icons::OWN_COLOURS
                                        .contains(&x.icon.as_str()),
                                    info: x.info.into(),
                                    icon: svg
                                        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
                                        .unwrap_or_default(),
                                }
                            })
                            .collect::<Vec<_>>(),
                    )),
                })
                .collect();
            slint::ModelRc::new(slint::VecModel::from(sections))
        }
    };
}

/// Makes `open_colour(&window, title, key, palette, chosen)` and `wire_colour(&window, on_use)` for an app window
/// with the standard colour properties (`colour-title`, `colour-palette`, `colour-chosen`, `colour-wheel`,
/// `colour-brightness`, `colour-code`, the labels, and the callbacks `colour-swatch-chosen`, `colour-picked`,
/// `colour-brightness-moved`, `colour-code-typed`, `colour-use`) and a `Dialog` numbered `$dialog` around
/// `ColourPicker` (Plenty Core 0.10.2: the sample's picking code, so no app copies it). `on_use` gets the key and
/// the colour chosen.
#[macro_export]
macro_rules! colour_glue {
    ($window:ty, $dialog:expr) => {
        struct PlentyPicking {
            key: &'static str,
            palette: Vec<u32>,
            colour: u32,
            hue: f32,
            sat: f32,
        }

        static PLENTY_PICKING: std::sync::Mutex<Option<PlentyPicking>> =
            std::sync::Mutex::new(None);
        const PLENTY_WHEEL: u32 = 240;

        fn plenty_rgb(c: u32) -> slint::Color {
            slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
        }

        fn plenty_wheel(v: f32) -> slint::Image {
            let px = $crate::colour::wheel_rgba(PLENTY_WHEEL, v);
            slint::Image::from_rgba8(
                slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &px,
                    PLENTY_WHEEL,
                    PLENTY_WHEEL,
                ),
            )
        }

        fn plenty_show_colour(w: &$window, p: &PlentyPicking, code_too: bool) {
            w.set_colour_chosen(plenty_rgb(p.colour));
            if code_too {
                w.set_colour_code($crate::colour::to_hex(p.colour).into());
            }
        }

        /// Opens the colour picker for the setting `key`.
        #[allow(dead_code)]
        pub(crate) fn open_colour(
            w: &$window,
            title: &str,
            key: &'static str,
            palette: &[u32],
            chosen: u32,
        ) {
            use $crate::words::word;
            let (hue, sat, v) = $crate::colour::to_hsv(chosen);
            let p = PlentyPicking {
                key,
                palette: palette.to_vec(),
                colour: chosen,
                hue,
                sat,
            };
            w.set_colour_title(title.into());
            w.set_colour_palette(slint::ModelRc::new(slint::VecModel::from(
                palette.iter().map(|c| plenty_rgb(*c)).collect::<Vec<_>>(),
            )));
            w.set_colour_brightness(v.max(0.05));
            w.set_colour_wheel(plenty_wheel(v.max(0.05)));
            // the picker adds each swatch's number itself ("Colour 3"), so the word goes in without its place for one
            w.set_colour_swatch(
                $crate::words::fill("plenty_colour_swatch", &[""])
                    .trim()
                    .into(),
            );
            w.set_colour_brightness_label(word("plenty_brightness").into());
            w.set_colour_code_label(word("plenty_hex_colour").into());
            w.set_colour_hint(word("plenty_colour_wheel_hint").into());
            plenty_show_colour(w, &p, true);
            *PLENTY_PICKING.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
            w.set_dialog($dialog);
        }

        /// Wires the colour picker's callbacks; `on_use` gets the key and the colour once Use is tapped.
        #[allow(dead_code)]
        pub(crate) fn wire_colour(w: &$window, on_use: impl Fn(&'static str, u32) + 'static) {
            use slint::ComponentHandle;
            let now = || PLENTY_PICKING.lock().unwrap_or_else(|e| e.into_inner());
            {
                let weak = w.as_weak();
                w.on_colour_swatch_chosen(move |i| {
                    if let (Some(win), Some(p)) = (weak.upgrade(), now().as_mut()) {
                        if let Some(c) = p.palette.get(i as usize) {
                            p.colour = *c;
                            let (h, s, v) = $crate::colour::to_hsv(*c);
                            (p.hue, p.sat) = (h, s);
                            win.set_colour_brightness(v.max(0.05));
                            win.set_colour_wheel(plenty_wheel(v.max(0.05)));
                            plenty_show_colour(&win, p, true);
                        }
                    }
                });
            }
            {
                let weak = w.as_weak();
                w.on_colour_picked(move |x, y, size| {
                    if let (Some(win), Some(p)) = (weak.upgrade(), now().as_mut()) {
                        if let Some((h, s)) = $crate::colour::pick(x, y, size) {
                            (p.hue, p.sat) = (h, s);
                            p.colour = $crate::colour::from_hsv(h, s, win.get_colour_brightness());
                            plenty_show_colour(&win, p, true);
                        }
                    }
                });
            }
            {
                let weak = w.as_weak();
                w.on_colour_brightness_moved(move |v| {
                    if let (Some(win), Some(p)) = (weak.upgrade(), now().as_mut()) {
                        p.colour = $crate::colour::from_hsv(p.hue, p.sat, v);
                        win.set_colour_wheel(plenty_wheel(v));
                        plenty_show_colour(&win, p, true);
                    }
                });
            }
            {
                let weak = w.as_weak();
                w.on_colour_code_typed(move |t| {
                    if let (Some(win), Some(p)) = (weak.upgrade(), now().as_mut()) {
                        if let Some(c) = $crate::colour::parse_hex(&t) {
                            p.colour = c;
                            let (h, s, _) = $crate::colour::to_hsv(c);
                            (p.hue, p.sat) = (h, s);
                            plenty_show_colour(&win, p, false);
                        }
                    }
                });
            }
            w.on_colour_use(move || {
                if let Some(p) = now().take() {
                    on_use(p.key, p.colour);
                }
            });
        }
    };
}

/// Makes `open_lock(&window, purpose, &lock)`, `wire_lock(&window, get, put, ask_fingerprint)` and
/// `lock_showing(&window)` for an app window. App lock's page is drawn by `PlentyWindow` over everything from Plenty
/// Core 0.34.9 (the `PlentyLockHost` global, which the app exports from its main `.slint`), with the app's screens and
/// every menu, dialog and page hidden under it, so nothing under the lock is drawn, tapped or read by a screen reader.
/// `get` gives the lock as kept; `put` keeps it and hears what happened (`None`: cancelled); `ask_fingerprint` opens
/// Android's prompt and answers once. Lock again after locks on Android's Start (the shell's `PlentyAway`,
/// [`crate::lock::on_return`]), by [`crate::lock::locks_on_return`]'s rule, and never while [`crate::lock::hold`] is on.
#[macro_export]
macro_rules! lock_glue {
    ($window:ty) => {
        struct PlentyLockNow {
            asking: $crate::lock::Asking,
            pin: String,
            dots: Vec<u8>,
            // every wait used up: only the phone's own unlock opens it (Plenty Core 0.35.0, SEC-04)
            by_phone_now: bool,
        }

        static PLENTY_LOCK: std::sync::Mutex<Option<PlentyLockNow>> = std::sync::Mutex::new(None);

        fn plenty_lock_show(w: &$window, now: &PlentyLockNow, title: &str, wrong: bool) {
            use slint::ComponentHandle;
            use $crate::lock::Purpose;
            w.global::<PlentyLockHost>().set_title(title.into());
            w.global::<PlentyLockHost>().set_wrong(wrong);
            // the phone's own unlock is the fingerprint page's one button (Plenty Core 0.35.0)
            let kind = if now.by_phone_now { 2 } else { now.asking.kind.number() as i32 };
            w.global::<PlentyLockHost>().set_kind(kind);
            let by_phone = now.by_phone_now || now.asking.by_phone();
            w.global::<PlentyLockHost>().set_fingerprint_label(
                $crate::words::word(if by_phone { "plenty_core_lock_phone" } else { "plenty_core_lock_fingerprint" }).into(),
            );
            w.global::<PlentyLockHost>().set_can_switch(now.asking.purpose == Purpose::TurnOn);
            w.global::<PlentyLockHost>().set_can_cancel(now.asking.purpose != Purpose::Open);
            w.global::<PlentyLockHost>().set_pin_shown("*".repeat(now.pin.chars().count()).into());
            let lit: Vec<bool> = (0..9u8).map(|d| now.dots.contains(&d)).collect();
            w.global::<PlentyLockHost>().set_dots(slint::ModelRc::new(slint::VecModel::from(lit)));
            w.global::<PlentyLockHost>().set_path($crate::lock::pattern_path(&now.dots).into());
        }

        /// Shows the lock screen to open the app, or to turn App lock on or off.
        #[allow(dead_code)]
        pub(crate) fn open_lock(w: &$window, purpose: $crate::lock::Purpose, lock: &$crate::lock::Lock) {
            use slint::ComponentHandle;
            use $crate::words::word;
            w.global::<PlentyLockHost>().set_pattern_label(word("plenty_core_lock_pattern").into());
            w.global::<PlentyLockHost>().set_pin_label(word("plenty_core_lock_pin").into());
            w.global::<PlentyLockHost>().set_cancel_label(word("cancel").into());
            w.global::<PlentyLockHost>().set_delete_label(word("plenty_core_lock_delete").into());
            w.global::<PlentyLockHost>().set_ok_label(word("plenty_core_lock_ok").into());
            let mut now = PlentyLockNow {
                asking: $crate::lock::Asking::new(purpose, lock),
                pin: String::new(),
                dots: vec![],
                by_phone_now: false,
            };
            // past every wait, the phone's own unlock first (Plenty Core 0.35.0, SEC-04)
            let title = match now.asking.first_look(lock) {
                Some($crate::lock::Outcome::PhoneUnlock(s)) => {
                    now.by_phone_now = true;
                    s
                }
                _ => now.asking.title(),
            };
            plenty_lock_show(w, &now, &title, false);
            *PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
            w.global::<PlentyLockHost>().set_open(true);
        }

        /// Whether App lock's page is up now (what `lock-shown` said before Plenty Core 0.34.9).
        #[allow(dead_code)]
        pub(crate) fn lock_showing(w: &$window) -> bool {
            use slint::ComponentHandle;
            w.global::<PlentyLockHost>().get_open()
        }

        /// Wires the lock screen.
        #[allow(dead_code)]
        pub(crate) fn wire_lock(
            w: &$window,
            get: impl Fn() -> $crate::lock::Lock + 'static,
            put: impl Fn($crate::lock::Lock, Option<&$crate::lock::Outcome>) + 'static,
            ask_fingerprint: impl Fn(Box<dyn FnOnce(bool) + Send + 'static>) + 'static,
        ) {
            use slint::ComponentHandle;
            use std::rc::Rc;
            use $crate::lock::{Kind, Outcome};
            let get = Rc::new(get);
            let put = Rc::new(put);
            let now_ms = || {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0)
            };
            // what an answer does on screen
            let answer = {
                Rc::new(move |win: &$window, outcome: Outcome| {
                    let mut guard = PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(now) = guard.as_mut() else { return };
                    now.pin.clear();
                    now.dots.clear();
                    match &outcome {
                        Outcome::Wrong(s) | Outcome::Wait(s) => plenty_lock_show(win, now, s, true),
                        Outcome::PhoneUnlock(s) => {
                            now.by_phone_now = true;
                            plenty_lock_show(win, now, s, true);
                        }
                        Outcome::Again(s) => plenty_lock_show(win, now, s, false),
                        Outcome::Opened | Outcome::On(_) | Outcome::Off => {
                            *guard = None;
                            win.global::<PlentyLockHost>().set_open(false);
                        }
                    }
                })
            };
            let typed = {
                let get = get.clone();
                let put = put.clone();
                let answer = answer.clone();
                Rc::new(move |win: &$window, secret: String| {
                    let mut lock = get();
                    let outcome = {
                        let mut guard = PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(now) = guard.as_mut() else { return };
                        now.asking.typed(&mut lock, &secret, now_ms())
                    };
                    put(lock, Some(&outcome));
                    answer(win, outcome);
                })
            };
            {
                let weak = w.as_weak();
                let typed = typed.clone();
                w.global::<PlentyLockHost>().on_key(move |k| {
                    let Some(win) = weak.upgrade() else { return };
                    let pin = {
                        let mut guard = PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(now) = guard.as_mut() else { return };
                        match k.as_str() {
                            "C" => {
                                now.pin.pop();
                            }
                            "OK" => return {
                                let pin = std::mem::take(&mut now.pin);
                                drop(guard);
                                typed(&win, pin);
                            },
                            d if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) => {
                                if now.pin.chars().count() < 16 {
                                    now.pin.push_str(d);
                                }
                            }
                            _ => {}
                        }
                        "*".repeat(now.pin.chars().count())
                    };
                    win.global::<PlentyLockHost>().set_pin_shown(pin.into());
                });
            }
            {
                let weak = w.as_weak();
                let typed = typed.clone();
                w.global::<PlentyLockHost>().on_dot_touch(move |x, y, size, up| {
                    let Some(win) = weak.upgrade() else { return };
                    let done = {
                        let mut guard = PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(now) = guard.as_mut() else { return };
                        if let Some(d) = $crate::lock::pattern_dot(x, y, size) {
                            $crate::lock::pattern_add(&mut now.dots, d);
                        }
                        let lit: Vec<bool> = (0..9u8).map(|d| now.dots.contains(&d)).collect();
                        win.global::<PlentyLockHost>().set_dots(slint::ModelRc::new(slint::VecModel::from(lit)));
                        win.global::<PlentyLockHost>().set_path($crate::lock::pattern_path(&now.dots).into());
                        (up && !now.dots.is_empty()).then(|| $crate::glue::applock_text(&now.dots))
                    };
                    if let Some(secret) = done {
                        typed(&win, secret);
                    }
                });
            }
            {
                let weak = w.as_weak();
                w.global::<PlentyLockHost>().on_switch(move |k| {
                    let Some(win) = weak.upgrade() else { return };
                    let mut guard = PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(now) = guard.as_mut() else { return };
                    now.asking.switch(Kind::from_number(i64::from(k)));
                    now.pin.clear();
                    now.dots.clear();
                    let title = now.asking.title();
                    plenty_lock_show(&win, now, &title, false);
                });
            }
            {
                let weak = w.as_weak();
                let get = get.clone();
                let put = put.clone();
                let answer = answer.clone();
                let ask = Rc::new(ask_fingerprint);
                w.global::<PlentyLockHost>().on_fingerprint(move || {
                    let answered = |weak2: slint::Weak<$window>| -> Box<dyn FnOnce(bool) + Send + 'static> {
                        Box::new(move |ok| {
                            let _ = weak2.upgrade_in_event_loop(move |win| {
                                PLENTY_FINGERPRINT.with(|f| {
                                    if let Some(done) = f.borrow().as_ref() {
                                        done(&win, ok);
                                    }
                                });
                            });
                        })
                    };
                    // the phone's own unlock (fingerprint, face or the phone's PIN) wherever the phone has a screen
                    // lock, or once every wait is used up (Plenty Core 0.35.0); the app's fingerprint prompt otherwise
                    let by_phone = PLENTY_LOCK
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_ref()
                        .is_some_and(|n| n.by_phone_now || n.asking.by_phone());
                    if !(by_phone && $crate::lock::ask_phone_unlock(answered(weak.clone()))) {
                        ask(answered(weak.clone()));
                    }
                });
                let done: Rc<dyn Fn(&$window, bool)> = Rc::new(move |win: &$window, ok: bool| {
                    let mut lock = get();
                    let outcome = {
                        let mut guard = PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(now) = guard.as_mut() else { return };
                        now.asking.fingerprint(&mut lock, ok, now_ms())
                    };
                    put(lock, Some(&outcome));
                    answer(win, outcome);
                });
                PLENTY_FINGERPRINT.with(|f| *f.borrow_mut() = Some(done));
            }
            {
                let weak = w.as_weak();
                let get = get.clone();
                let put = put.clone();
                w.global::<PlentyLockHost>().on_cancel(move || {
                    let Some(win) = weak.upgrade() else { return };
                    *PLENTY_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    win.global::<PlentyLockHost>().set_open(false);
                    put(get(), None);
                });
            }
            // Lock again after (Plenty Core 0.34.9): on Android's Start, through the shell's PlentyAway, before the
            // screen is drawn again (0.34.8 looked every 400 ms, so the page could show for a moment first); the rule
            // is lock::locks_on_return: away longer than the choice, the lock not up already, nothing holding it off
            {
                let kept: Rc<dyn Fn() -> $crate::lock::Lock> = get.clone();
                PLENTY_LOCK_GET.with(|g| *g.borrow_mut() = Some(kept));
                let weak = std::sync::Mutex::new(w.as_weak());
                $crate::lock::on_return(move |left| {
                    let weak = weak.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let _ = weak.upgrade_in_event_loop(move |win| {
                        let Some(lock) = PLENTY_LOCK_GET.with(|g| g.borrow().as_ref().map(|g| g())) else { return };
                        let showing = win.global::<PlentyLockHost>().get_open();
                        if $crate::lock::locks_on_return(&lock, left, now_ms(), showing) {
                            open_lock(&win, $crate::lock::Purpose::Open, &lock);
                        }
                    });
                });
            }
            // every other comeback hook runs on the event loop after the first frame back (Plenty Core 0.35.0)
            $crate::lock::set_poster(|job| {
                let _ = slint::invoke_from_event_loop(move || {
                    slint::Timer::single_shot($crate::lock::COMEBACK_AFTER, job);
                });
            });
        }

        thread_local! {
            static PLENTY_FINGERPRINT: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(&$window, bool)>>> = const { std::cell::RefCell::new(None) };
            static PLENTY_LOCK_GET: std::cell::RefCell<Option<std::rc::Rc<dyn Fn() -> $crate::lock::Lock>>> = const { std::cell::RefCell::new(None) };
        }
    };
}

/// A pattern's dots as the text that's hashed (for `lock_glue!`).
pub fn applock_text(dots: &[u8]) -> String {
    plenty_crypto::applock::pattern_text(dots)
}
