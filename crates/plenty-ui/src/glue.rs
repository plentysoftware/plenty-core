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
            use slint::ComponentHandle;
            let t = $crate::theme::Theme::for_app(c, phone_dark, bar, accent);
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
            g.set_page(plenty_colour(t.page));
            g.set_card(plenty_colour(card));
            g.set_text(plenty_colour(t.text));
            g.set_quiet(plenty_colour(t.hint_on(card)));
            g.set_bar(plenty_colour(t.bar));
            g.set_on_bar(plenty_colour(t.on_bar));
            g.set_accent(plenty_colour(t.accent));
            g.set_on_accent(plenty_colour(t.on_accent));
            g.set_text_accent(plenty_colour(t.text_accent));
            g.set_danger(plenty_colour(if t.dark { 0xFF6B6B } else { 0xD93A3A }));
            g.set_corner(t.corner);
            g.set_space(t.space);
            g.set_touch(t.touch);
            g.set_bold(c.bold);
            g.set_reduce_motion(c.reduce_motion);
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
            w.set_colour_swatch(word("plenty_colour_swatch").into());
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
