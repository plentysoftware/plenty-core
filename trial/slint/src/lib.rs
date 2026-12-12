//! Phase 0 screen toolkit trial, Slint: a first, small app to measure what a Slint build costs (download, disk,
//! build time, app size) before the trial's real screens are built. Trial code only: it never ships.
//!
//! `#[no_mangle]` on the entry point is how Android finds a native app. In Plenty Core that entry point will live in
//! `plenty-shell`, the one crate allowed reviewed system code (guide §2, rule 7).

slint::slint! {
    import { ListView, LineEdit, Button } from "std-widgets.slint";

    export component TrialWindow inherits Window {
        in property <[string]> rows;
        in-out property <string> typed;
        title: "Plenty trial: Slint";
        background: #0F1F3A;

        VerticalLayout {
            // the top bar, in the Plenty colours
            Rectangle {
                height: 56px;
                background: #0B6E4F;
                accessible-role: text;
                accessible-label: "Plenty trial";
                Text { text: "Plenty trial"; color: white; font-size: 20px; font-weight: 700; x: 16px; vertical-alignment: center; }
            }
            HorizontalLayout {
                padding: 12px;
                spacing: 8px;
                LineEdit { placeholder-text: "Type something"; text <=> root.typed; accessible-label: "Type something"; }
                Button { text: "Add"; accessible-label: "Add"; }
            }
            ListView {
                for row in root.rows: Rectangle {
                    height: 48px;
                    accessible-role: list-item;
                    accessible-label: row;
                    Text { text: row; color: white; x: 16px; vertical-alignment: center; }
                }
            }
        }
    }
}

#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    if slint::android::init(app).is_err() {
        return;
    }
    let Ok(window) = TrialWindow::new() else {
        return;
    };
    let rows: Vec<slint::SharedString> = (1..=5000).map(|i| slint::format!("Row {i}")).collect();
    window.set_rows(std::rc::Rc::new(slint::VecModel::from(rows)).into());
    let _ = window.run();
}
