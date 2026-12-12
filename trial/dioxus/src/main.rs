//! Phase 0 screen toolkit trial, Dioxus: the same small app as the Slint and egui trials (a top bar in the Plenty
//! colours, a text box, a button and a 5,000-row list), to measure what a Dioxus build costs. Trial code only.
//! Dioxus has no built-in list that draws only the rows on screen, so all 5,000 rows are on the page.

use dioxus::prelude::*;

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut typed = use_signal(String::new);
    rsx! {
        div { style: "background:#0F1F3A;color:white;min-height:100vh;font-family:sans-serif;margin:0",
            header { role: "banner", style: "background:#0B6E4F;padding:16px;font-size:20px;font-weight:700", "Plenty trial" }
            div { style: "display:flex;gap:8px;padding:12px",
                input {
                    "aria-label": "Type something",
                    placeholder: "Type something",
                    value: "{typed}",
                    oninput: move |e| typed.set(e.value()),
                    style: "flex:1;padding:10px;font-size:16px"
                }
                button { style: "padding:10px 16px;font-size:16px", "Add" }
            }
            ul { style: "list-style:none;margin:0;padding:0",
                for i in 1..=5000 {
                    li { key: "{i}", style: "height:48px;line-height:48px;padding-left:16px", "Row {i}" }
                }
            }
        }
    }
}
