//! Phase 0 screen toolkit trial, egui: the three screens of `trial/SPEC.md` (Calculator, History, Settings), with
//! the shared maths (`trial/calc-core`). Trial code only: it never ships.
//!
//! GameActivity, not NativeActivity: egui's screen-reader support (AccessKit) only works with GameActivity on Android.
//! `#[no_mangle]` on the entry point is how Android finds a native app; in Plenty Core it will live in `plenty-shell`.

use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Sense, Vec2};
use egui_winit::winit::platform::android::activity::AndroidApp;
use plenty_trial_calc_core as calc;

const APP: Color32 = Color32::from_rgb(0xB3, 0x47, 0x1D);
const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x4C);
const ON_ACCENT: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
const TOUCH: f32 = 48.0;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Black,
    Dark,
    Light,
}

impl Mode {
    const ALL: [(Mode, &'static str); 3] = [(Mode::Black, "True black"), (Mode::Dark, "Dark"), (Mode::Light, "Light")];
    fn name(self) -> &'static str {
        Mode::ALL.iter().find(|(m, _)| *m == self).map(|(_, n)| *n).unwrap_or("True black")
    }
}

/// The colours of one theme (trial/SPEC.md).
struct Colours {
    background: Color32,
    card: Color32,
    text: Color32,
    quiet: Color32,
    op_text: Color32,
    op_key: Color32,
    red: Color32,
}

fn colours(mode: Mode) -> Colours {
    let light = mode == Mode::Light;
    Colours {
        background: match mode {
            Mode::Black => Color32::BLACK,
            Mode::Dark => Color32::from_rgb(0x12, 0x12, 0x12),
            Mode::Light => Color32::from_rgb(0xF3, 0xF4, 0xF8),
        },
        card: match mode {
            Mode::Black => Color32::from_rgb(0x1C, 0x1C, 0x1E),
            Mode::Dark => Color32::from_rgb(0x1E, 0x1E, 0x1E),
            Mode::Light => Color32::WHITE,
        },
        text: if light { Color32::from_rgb(0x14, 0x21, 0x3D) } else { Color32::WHITE },
        quiet: if light { Color32::from_rgb(0x5B, 0x66, 0x78) } else { Color32::from_rgb(0xA8, 0xB0, 0xBD) },
        op_text: if light { APP } else { ACCENT },
        op_key: if light { Color32::from_rgb(0xFF, 0xE3, 0xD5) } else { Color32::from_rgb(0x3A, 0x2A, 0x22) },
        red: if light { Color32::from_rgb(0xD9, 0x3A, 0x3A) } else { Color32::from_rgb(0xFF, 0x6B, 0x6B) },
    }
}

#[derive(PartialEq)]
enum Screen {
    Calculator,
    History,
    Settings,
}

#[derive(PartialEq)]
enum Dialog {
    None,
    Theme(Mode),
    Places(String, Option<&'static str>),
}

struct Trial {
    android: AndroidApp,
    screen: Screen,
    mode: Mode,
    calc: calc::Calc,
    history: Vec<(String, String)>,
    search: String,
    settings_search: String,
    sounds: bool,
    dialog: Dialog,
}

fn icon(name: &str) -> egui::ImageSource<'static> {
    match name {
        "gear" => egui::include_image!("../../icons/gear.svg"),
        "clock" => egui::include_image!("../../icons/clock.svg"),
        "back" => egui::include_image!("../../icons/back.svg"),
        "backspace" => egui::include_image!("../../icons/backspace.svg"),
        _ => egui::include_image!("../../icons/chevron.svg"),
    }
}

/// A 48-point icon button with a spoken label.
fn icon_button(ui: &mut egui::Ui, name: &str, label: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TOUCH), Sense::click());
    egui::Image::new(icon(name)).tint(Color32::WHITE).paint_at(ui, egui::Rect::from_center_size(rect.center(), Vec2::splat(24.0)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.clicked()
}

impl Trial {
    /// How far down the screen the status bar reaches, in points. Android draws apps edge to edge, and
    /// android-activity 0.6 has no safe call for the status bar's height (only GameActivity's raw C call), so in
    /// Plenty Core it would come from `plenty-shell`. TRIAL STAND-IN: the Pixel 9a's status bar, 58 dp, unless
    /// Android's content area reports one.
    fn inset_top(&self, ctx: &egui::Context) -> f32 {
        let reported = self.android.content_rect().top as f32 / ctx.pixels_per_point();
        if reported > 0.0 { reported } else { 58.0 }
    }

    /// The top bar: app colour, behind the status bar, curved bottom corners.
    fn top_bar(&self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        let inset = self.inset_top(ui.ctx());
        egui::Frame::new()
            .fill(APP)
            .corner_radius(CornerRadius { nw: 0, ne: 0, sw: 24, se: 24 })
            .inner_margin(egui::Margin { left: 8, right: 8, top: inset as i8, bottom: 8 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
    }

    fn calculator(&mut self, ui: &mut egui::Ui, c: &Colours) {
        let mut go = None;
        self.top_bar(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Basic").color(Color32::WHITE).size(22.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, "gear", "Settings") {
                        go = Some(Screen::Settings);
                    }
                    if icon_button(ui, "clock", "History") {
                        go = Some(Screen::History);
                    }
                });
            });
        });
        if let Some(s) = go {
            self.screen = s;
            self.search.clear();
        }
        let pad = 12.0;
        egui::Frame::new().inner_margin(pad).show(ui, |ui| {
            let keys_height = 5.0 * 64.0 + 5.0 * 10.0;
            let display_height = (ui.available_height() - keys_height - 10.0).max(160.0);
            let width = ui.available_width();
            ui.allocate_ui(Vec2::new(width, display_height), |ui| {
                egui::Frame::new().fill(c.card).corner_radius(24).inner_margin(20).show(ui, |ui| {
                    let inner = Vec2::new(width - 40.0, display_height - 40.0);
                    ui.allocate_ui_with_layout(inner, egui::Layout::bottom_up(egui::Align::Max), |ui| {
                        ui.set_min_size(inner);
                        ui.add(egui::Label::new(RichText::new(self.calc.answer()).color(c.text).size(44.0)).wrap());
                        ui.add(egui::Label::new(RichText::new(self.calc.sum()).color(c.quiet).size(22.0)).wrap());
                    });
                });
            });
            ui.add_space(10.0);
            let width = (ui.available_width() - 3.0 * 10.0) / 4.0;
            for row in calc::KEYPAD.iter() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for (shown, spoken, key) in row.iter() {
                        let (fill, colour, bold) = match key {
                            calc::Key::Equals => (ACCENT, ON_ACCENT, true),
                            calc::Key::Op(_) | calc::Key::Percent | calc::Key::Brackets => (c.op_key, c.op_text, true),
                            calc::Key::Clear => (c.card, c.red, true),
                            _ => (c.card, c.text, false),
                        };
                        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::click());
                        ui.painter().rect_filled(rect, 18, fill);
                        if *key == calc::Key::Delete {
                            egui::Image::new(icon("backspace")).tint(c.text).paint_at(ui, egui::Rect::from_center_size(rect.center(), Vec2::splat(28.0)));
                        } else {
                            let font = if bold { FontId::proportional(26.0) } else { FontId::proportional(26.0) };
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, *shown, font, colour);
                        }
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *spoken));
                        if response.clicked() {
                            self.calc.press(*key);
                        }
                    }
                });
                ui.add_space(10.0);
            }
        });
    }

    fn search_bar(ui: &mut egui::Ui, text: &mut String, hint: &str) {
        egui::Frame::new().fill(Color32::from_white_alpha(46)).corner_radius(24).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(RichText::new(hint).color(Color32::from_white_alpha(204)))
                    .text_color(Color32::WHITE)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .font(FontId::proportional(17.0)),
            );
        });
    }

    fn history(&mut self, ui: &mut egui::Ui, c: &Colours) {
        let mut back = false;
        let mut search = std::mem::take(&mut self.search);
        self.top_bar(ui, |ui| {
            ui.horizontal(|ui| {
                back = icon_button(ui, "back", "Back");
                ui.label(RichText::new("History").color(Color32::WHITE).size(22.0).strong());
            });
            Self::search_bar(ui, &mut search, "Search history");
        });
        self.search = search;
        if back {
            self.screen = Screen::Calculator;
            return;
        }
        let t = self.search.to_lowercase();
        let rows: Vec<usize> = (0..self.history.len())
            .filter(|i| t.is_empty() || self.history.get(*i).is_some_and(|(s, a)| s.to_lowercase().contains(&t) || a.contains(&t)))
            .collect();
        let mut chosen = None;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 72.0, rows.len(), |ui, range| {
            for i in range {
                let Some((sum, answer)) = rows.get(i).and_then(|r| self.history.get(*r)) else { continue };
                let response = egui::Frame::new()
                    .fill(c.card)
                    .corner_radius(16)
                    .inner_margin(10)
                    .outer_margin(egui::Margin::symmetric(12, 4))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(sum).color(c.text).size(18.0));
                        ui.label(RichText::new(answer).color(c.quiet).size(16.0));
                    })
                    .response
                    .interact(Sense::click());
                let label = format!("{sum} {answer}");
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if response.clicked() {
                    chosen = Some(answer.trim_start_matches("= ").to_string());
                }
            }
        });
        if let Some(a) = chosen {
            self.calc.set(&a);
            self.screen = Screen::Calculator;
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui, c: &Colours) {
        let mut back = false;
        let mut search = std::mem::take(&mut self.settings_search);
        self.top_bar(ui, |ui| {
            ui.horizontal(|ui| {
                back = icon_button(ui, "back", "Back");
                ui.label(RichText::new("Settings").color(Color32::WHITE).size(22.0).strong());
            });
            Self::search_bar(ui, &mut search, "Search settings");
        });
        self.settings_search = search;
        if back {
            self.screen = Screen::Calculator;
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::new().inner_margin(12).show(ui, |ui| {
                egui::Frame::new().fill(c.card).corner_radius(20).inner_margin(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Calculator").color(c.text).size(20.0).strong());
                        ui.label(RichText::new("How it looks and works").color(c.quiet).size(15.0));
                    });
                });
                ui.add_space(12.0);
                egui::Frame::new().fill(c.card).corner_radius(20).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if self.row(ui, c, "◐", "Theme", self.mode.name(), true) {
                        self.dialog = Dialog::Theme(self.mode);
                    }
                    let places = self.calc.places.to_string();
                    if self.row(ui, c, "#", "Decimal places", &places, true) {
                        self.dialog = Dialog::Places(places, None);
                    }
                    let sounds = self.sounds;
                    if self.row(ui, c, "♪", "Sounds", if sounds { "On" } else { "Off" }, false) {
                        self.sounds = !self.sounds;
                    }
                    let _ = self.row(ui, c, "ⓘ", "About", "", false);
                });
            });
        });
    }

    /// A settings row: icon, label, value, and › when it opens something. Spoken as a button with its value.
    fn row(&self, ui: &mut egui::Ui, c: &Colours, icon_text: &str, label: &str, value: &str, opens: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::click());
        let p = ui.painter();
        let y = rect.center().y;
        p.text(egui::pos2(rect.left() + 16.0, y), egui::Align2::LEFT_CENTER, icon_text, FontId::proportional(20.0), c.op_text);
        p.text(egui::pos2(rect.left() + 48.0, y), egui::Align2::LEFT_CENTER, label, FontId::proportional(17.0), c.text);
        let right = rect.right() - if opens { 44.0 } else { 16.0 };
        p.text(egui::pos2(right, y), egui::Align2::RIGHT_CENTER, value, FontId::proportional(16.0), c.op_text);
        if opens {
            egui::Image::new(icon("chevron")).tint(c.quiet).paint_at(ui, egui::Rect::from_center_size(egui::pos2(rect.right() - 26.0, y), Vec2::splat(20.0)));
        }
        let spoken = if value.is_empty() { label.to_string() } else { format!("{label}, {value}") };
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &spoken));
        response.clicked()
    }

    fn dialog(&mut self, ctx: &egui::Context, c: &Colours) {
        if self.dialog == Dialog::None {
            return;
        }
        let mut close = false;
        let mut apply_theme = None;
        let mut save = None;
        egui::Modal::new(egui::Id::new("dialog"))
            .frame(egui::Frame::new().fill(c.card).corner_radius(24).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(ctx.content_rect().width() - 88.0);
                match &mut self.dialog {
                    Dialog::Theme(choice) => {
                        ui.label(RichText::new("Theme").color(c.text).size(22.0).strong());
                        ui.add_space(8.0);
                        for (mode, name) in Mode::ALL {
                            let r = ui.add(egui::RadioButton::new(*choice == mode, RichText::new(name).color(c.text).size(17.0)));
                            if r.clicked() {
                                *choice = mode;
                            }
                        }
                    }
                    Dialog::Places(text, problem) => {
                        ui.label(RichText::new("Decimal places").color(c.text).size(22.0).strong());
                        ui.label(RichText::new("How many to show, from 0 to 10.").color(c.quiet).size(15.0));
                        ui.add(egui::TextEdit::singleline(text).font(FontId::proportional(18.0)).desired_width(f32::INFINITY));
                        if let Some(words) = problem {
                            ui.label(RichText::new(*words).color(c.red).size(15.0));
                        }
                    }
                    Dialog::None => {}
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let main = if matches!(self.dialog, Dialog::Theme(_)) { "Use" } else { "Save" };
                    let main_button = egui::Button::new(RichText::new(main).color(ON_ACCENT).size(16.0).strong()).fill(ACCENT).corner_radius(24).min_size(Vec2::new(96.0, TOUCH));
                    if ui.add(main_button).clicked() {
                        match &self.dialog {
                            Dialog::Theme(choice) => apply_theme = Some(*choice),
                            Dialog::Places(text, _) => save = Some(text.clone()),
                            Dialog::None => {}
                        }
                    }
                    let cancel = egui::Button::new(RichText::new("Cancel").color(c.text).size(16.0).strong())
                        .fill(Color32::TRANSPARENT)
                        .stroke(egui::Stroke::new(1.5, c.op_text))
                        .corner_radius(24)
                        .min_size(Vec2::new(96.0, TOUCH));
                    if ui.add(cancel).clicked() {
                        close = true;
                    }
                });
            });
        if let Some(m) = apply_theme {
            self.mode = m;
            close = true;
        }
        if let Some(text) = save {
            match calc::check_places(&text) {
                Ok(n) => {
                    self.calc.places = n;
                    close = true;
                }
                Err(words) => self.dialog = Dialog::Places(text, Some(words)),
            }
        }
        if close {
            self.dialog = Dialog::None;
        }
    }
}

impl eframe::App for Trial {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let c = colours(self.mode);
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c.background)).show(ui, |ui| match self.screen {
            Screen::Calculator => self.calculator(ui, &c),
            Screen::History => self.history(ui, &c),
            Screen::Settings => self.settings(ui, &c),
        });
        self.dialog(&ctx, &c);
    }
}

#[no_mangle]
fn android_main(app: AndroidApp) {
    let options = eframe::NativeOptions { android_app: Some(app.clone()), ..Default::default() };
    let _ = eframe::run_native(
        "Trial: egui",
        options,
        Box::new(move |cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(Trial {
                android: app,
                screen: Screen::Calculator,
                mode: Mode::Black,
                calc: calc::Calc::new(10),
                history: calc::history(5000),
                search: String::new(),
                settings_search: String::new(),
                sounds: true,
                dialog: Dialog::None,
            }))
        }),
    );
}
