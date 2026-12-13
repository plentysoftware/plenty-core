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
