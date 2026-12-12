//! Phase 0 screen toolkit trial, egui: the same small app as the Slint trial (a top bar in the Plenty colours, a text
//! box, a button and a 5,000-row list), to measure what an egui build costs. Trial code only: it never ships.
//!
//! GameActivity, not NativeActivity: egui's screen-reader support (AccessKit) only works with GameActivity on Android.
//! `#[no_mangle]` on the entry point is how Android finds a native app; in Plenty Core it will live in `plenty-shell`.

use eframe::egui;

struct Trial {
    typed: String,
    rows: Vec<String>,
}

impl eframe::App for Trial {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("bar")
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(0x0B, 0x6E, 0x4F)).inner_margin(16.0))
            .show_inside(ui, |ui| {
                ui.heading(egui::RichText::new("Plenty trial").color(egui::Color32::WHITE).strong());
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(0x0F, 0x1F, 0x3A)).inner_margin(12.0))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.typed).hint_text("Type something"));
                    let _ = ui.button("Add");
                });
                let row_height = 48.0;
                egui::ScrollArea::vertical().show_rows(ui, row_height, self.rows.len(), |ui, range| {
                    for row in &self.rows[range] {
                        ui.add_sized([ui.available_width(), row_height], egui::Label::new(egui::RichText::new(row).color(egui::Color32::WHITE)));
                    }
                });
            });
    }
}

#[no_mangle]
fn android_main(app: egui_winit::winit::platform::android::activity::AndroidApp) {
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let rows = (1..=5000).map(|i| format!("Row {i}")).collect();
    let _ = eframe::run_native("Plenty trial: egui", options, Box::new(|_cc| Ok(Box::new(Trial { typed: String::new(), rows }))));
}
