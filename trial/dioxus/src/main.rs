//! Phase 0 screen toolkit trial, Dioxus: the three screens of `trial/SPEC.md` (Calculator, History, Settings), with
//! the shared maths (`trial/calc-core`). Dioxus draws in Android's web view, so the screens are HTML and CSS made from
//! Rust: text sizes are in rem (the phone's text size), the status bar comes from CSS's safe-area insets, and
//! screen-reader support comes from the browser engine. Trial code only: it never ships.

use dioxus::prelude::*;
use plenty_trial_calc_core as calc;

const GEAR: &str = include_str!("../../icons/gear.svg");
const CLOCK: &str = include_str!("../../icons/clock.svg");
const BACK: &str = include_str!("../../icons/back.svg");
const BACKSPACE: &str = include_str!("../../icons/backspace.svg");
const CHEVRON: &str = include_str!("../../icons/chevron.svg");

const STYLE: &str = r#"
:root { --app:#B3471D; --accent:#FF8A4C; --on-accent:#1A1A1A; --touch:48px; }
[data-theme=black] { --bg:#000000; --card:#1C1C1E; --text:#FFFFFF; --quiet:#A8B0BD; --op-text:#FF8A4C; --op-key:#3A2A22; --red:#FF6B6B; }
[data-theme=dark]  { --bg:#121212; --card:#1E1E1E; --text:#FFFFFF; --quiet:#A8B0BD; --op-text:#FF8A4C; --op-key:#3A2A22; --red:#FF6B6B; }
[data-theme=light] { --bg:#F3F4F8; --card:#FFFFFF; --text:#14213D; --quiet:#5B6678; --op-text:#B3471D; --op-key:#FFE3D5; --red:#D93A3A; }
html, body { margin:0; padding:0; background:var(--bg); }
* { box-sizing:border-box; -webkit-tap-highlight-color:transparent; }
.app { background:var(--bg); color:var(--text); min-height:100vh; font-family:sans-serif; font-size:1rem; display:flex; flex-direction:column; }
.bar { background:var(--app); color:#fff; border-radius:0 0 24px 24px; padding:env(safe-area-inset-top, 0) 8px 8px 8px; }
.bar-row { display:flex; align-items:center; min-height:var(--touch); }
.bar h1 { font-size:1.4rem; margin:0 8px; flex:1; }
.icon { width:var(--touch); height:var(--touch); border:0; border-radius:50%; background:transparent; display:grid; place-items:center; padding:0; }
.icon:active { background:#ffffff30; }
.icon svg, .key svg, .chev svg { width:24px; height:24px; }
.search { width:100%; min-height:var(--touch); border:0; border-radius:24px; background:#ffffff2e; color:#fff; padding:0 16px; font-size:1.05rem; }
.search::placeholder { color:#ffffffcc; }
.calc { flex:1; display:flex; flex-direction:column; padding:12px; gap:10px; }
.display { flex:1; min-height:160px; background:var(--card); border-radius:24px; padding:20px; display:flex; flex-direction:column; justify-content:flex-end; text-align:right; overflow-wrap:anywhere; }
.sum { color:var(--quiet); font-size:1.4rem; } .answer { font-size:2.8rem; }
.keys { display:grid; grid-template-columns:repeat(4, 1fr); gap:10px; }
.key { min-height:max(64px, 4.2rem); border:0; border-radius:18px; background:var(--card); color:var(--text); font-size:1.65rem; display:grid; place-items:center; }
.key.op { background:var(--op-key); color:var(--op-text); font-weight:700; } .key.clear { color:var(--red); font-weight:700; }
.key.eq { background:var(--accent); color:var(--on-accent); font-weight:700; }
.key svg path { stroke:var(--text); }
.list { list-style:none; margin:0; padding:4px 0; }
.row { display:block; width:calc(100% - 24px); margin:4px 12px; min-height:64px; border:0; border-radius:16px; background:var(--card); color:var(--text); text-align:left; padding:10px; font-size:1.15rem; }
.row small { display:block; color:var(--quiet); font-size:1rem; }
.page { padding:12px; display:flex; flex-direction:column; gap:12px; }
.card { background:var(--card); border-radius:20px; }
.head { text-align:center; padding:16px; } .head b { font-size:1.25rem; display:block; } .head span { color:var(--quiet); }
.set { display:flex; align-items:center; gap:12px; width:100%; min-height:max(56px, 3.4rem); padding:0 16px; border:0; background:transparent; color:var(--text); font-size:1.05rem; text-align:left; }
.set .ic { color:var(--op-text); width:24px; } .set .lab { flex:1; } .set .val { color:var(--op-text); }
.chev svg path { stroke:var(--quiet); }
.switch { width:52px; height:30px; border-radius:15px; border:2px solid var(--quiet); background:transparent; position:relative; }
.switch[aria-checked=true] { background:var(--accent); border-color:var(--accent); }
.switch::after { content:""; position:absolute; top:5px; left:6px; width:16px; height:16px; border-radius:50%; background:var(--quiet); transition:left .12s; }
.switch[aria-checked=true]::after { left:24px; top:2px; width:22px; height:22px; background:var(--on-accent); }
.scrim { position:fixed; inset:0; background:#00000099; display:grid; place-items:center; padding:24px; }
.dialog { background:var(--card); color:var(--text); border-radius:24px; padding:20px; width:100%; }
.dialog h2 { margin:0 0 8px; font-size:1.4rem; } .dialog p { color:var(--quiet); margin:0 0 8px; }
.dialog label { display:flex; align-items:center; gap:12px; min-height:var(--touch); font-size:1.05rem; }
.dialog input[type=radio] { accent-color:var(--op-text); width:22px; height:22px; }
.dialog input[type=text] { width:100%; min-height:var(--touch); font-size:1.1rem; border-radius:12px; border:1.5px solid var(--quiet); background:transparent; color:var(--text); padding:0 12px; }
.problem { color:var(--red); }
.buttons { display:flex; justify-content:flex-end; gap:12px; margin-top:12px; }
.btn { min-height:var(--touch); min-width:96px; border-radius:24px; font-size:1rem; font-weight:700; padding:0 20px; }
.btn.main { background:var(--accent); color:var(--on-accent); border:0; } .btn.cancel { background:transparent; color:var(--text); border:1.5px solid var(--op-text); }
"#;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Calculator,
    History,
    Settings,
}

const THEMES: [(&str, &str); 3] = [("black", "True black"), ("dark", "Dark"), ("light", "Light")];

fn main() {
    dioxus::launch(App);
}

#[component]
fn Icon(svg: &'static str) -> Element {
    rsx! { span { "aria-hidden": "true", dangerous_inner_html: svg } }
}

#[component]
fn App() -> Element {
    let screen = use_signal(|| Screen::Calculator);
    let theme = use_signal(|| 0usize);
    let calc = use_signal(|| calc::Calc::new(10));
    let theme_key = THEMES.get(theme()).map(|t| t.0).unwrap_or("black");
    rsx! {
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1, viewport-fit=cover" }
        style { {STYLE} }
        div { class: "app", "data-theme": theme_key,
            match screen() {
                Screen::Calculator => rsx! { Calculator { screen, calc } },
                Screen::History => rsx! { History { screen, calc } },
                Screen::Settings => rsx! { Settings { screen, theme, calc } },
            }
        }
    }
}

#[component]
fn Calculator(screen: Signal<Screen>, calc: Signal<calc::Calc>) -> Element {
    rsx! {
        header { class: "bar",
            div { class: "bar-row",
                h1 { "Basic" }
                button { class: "icon", "aria-label": "History", onclick: move |_| screen.set(Screen::History), Icon { svg: CLOCK } }
                button { class: "icon", "aria-label": "Settings", onclick: move |_| screen.set(Screen::Settings), Icon { svg: GEAR } }
            }
        }
        main { class: "calc",
            div { class: "display",
                div { class: "sum", "aria-label": "Sum {calc.read().sum()}", "{calc.read().sum()}" }
                div { class: "answer", "aria-live": "polite", "{calc.read().answer()}" }
            }
            div { class: "keys",
                for row in calc::KEYPAD.iter() {
                    for (shown, spoken, key) in row.iter() {
                        {
                            let key = *key;
                            let kind = match key {
                                calc::Key::Equals => "key eq",
                                calc::Key::Op(_) | calc::Key::Percent | calc::Key::Brackets => "key op",
                                calc::Key::Clear => "key clear",
                                _ => "key",
                            };
                            rsx! {
                                button { class: kind, "aria-label": *spoken, onclick: move |_| calc.write().press(key),
                                    if key == calc::Key::Delete { Icon { svg: BACKSPACE } } else { "{shown}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn History(screen: Signal<Screen>, calc: Signal<calc::Calc>) -> Element {
    let all = use_hook(|| calc::history(5000));
    let mut search = use_signal(String::new);
    let t = search().to_lowercase();
    rsx! {
        header { class: "bar",
            div { class: "bar-row",
                button { class: "icon", "aria-label": "Back", onclick: move |_| screen.set(Screen::Calculator), Icon { svg: BACK } }
                h1 { "History" }
            }
            input { class: "search", r#type: "search", placeholder: "Search history", "aria-label": "Search history", value: "{search}", oninput: move |e| search.set(e.value()) }
        }
        ul { class: "list",
            for (sum, answer) in all.iter().filter(|(s, a)| t.is_empty() || s.to_lowercase().contains(&t) || a.contains(&t)) {
                {
                    let back = answer.trim_start_matches("= ").to_string();
                    rsx! {
                        li { key: "{sum}{answer}",
                            button { class: "row", onclick: move |_| { calc.write().set(&back); screen.set(Screen::Calculator); },
                                "{sum}"
                                small { "{answer}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Settings(screen: Signal<Screen>, theme: Signal<usize>, calc: Signal<calc::Calc>) -> Element {
    let mut sounds = use_signal(|| true);
    let mut dialog = use_signal(|| 0u8); // 0 none, 1 theme, 2 decimal places
    let mut choice = use_signal(|| theme());
    let mut places_text = use_signal(String::new);
    let mut problem = use_signal(|| None::<&'static str>);
    let theme_name = THEMES.get(theme()).map(|t| t.1).unwrap_or("True black");
    let places = calc.read().places;
    rsx! {
        header { class: "bar",
            div { class: "bar-row",
                button { class: "icon", "aria-label": "Back", onclick: move |_| screen.set(Screen::Calculator), Icon { svg: BACK } }
                h1 { "Settings" }
            }
            input { class: "search", r#type: "search", placeholder: "Search settings", "aria-label": "Search settings" }
        }
        div { class: "page",
            div { class: "card head", b { "Calculator" } span { "How it looks and works" } }
            div { class: "card",
                button { class: "set", onclick: move |_| { choice.set(theme()); dialog.set(1); },
                    span { class: "ic", "aria-hidden": "true", "◐" } span { class: "lab", "Theme" } span { class: "val", "{theme_name}" } span { class: "chev", Icon { svg: CHEVRON } }
                }
                button { class: "set", onclick: move |_| { places_text.set(calc.read().places.to_string()); problem.set(None); dialog.set(2); },
                    span { class: "ic", "aria-hidden": "true", "#" } span { class: "lab", "Decimal places" } span { class: "val", "{places}" } span { class: "chev", Icon { svg: CHEVRON } }
                }
                div { class: "set",
                    span { class: "ic", "aria-hidden": "true", "♪" } span { class: "lab", id: "sounds", "Sounds" }
                    button { class: "switch", role: "switch", "aria-checked": "{sounds}", "aria-labelledby": "sounds", onclick: move |_| sounds.set(!sounds()) }
                }
                div { class: "set", span { class: "ic", "aria-hidden": "true", "ⓘ" } span { class: "lab", "About" } }
            }
        }
        if dialog() != 0 {
            div { class: "scrim",
                div { class: "dialog", role: "dialog", "aria-modal": "true", "aria-labelledby": "dialog-title",
                    if dialog() == 1 {
                        h2 { id: "dialog-title", "Theme" }
                        for (i, (_, name)) in THEMES.iter().enumerate() {
                            label { input { r#type: "radio", name: "theme", checked: choice() == i, onchange: move |_| choice.set(i) } "{name}" }
                        }
                    } else {
                        h2 { id: "dialog-title", "Decimal places" }
                        p { "How many to show, from 0 to 10." }
                        input { r#type: "text", inputmode: "numeric", "aria-label": "Decimal places", value: "{places_text}", oninput: move |e| places_text.set(e.value()) }
                        if let Some(words) = problem() { p { class: "problem", role: "alert", "{words}" } }
                    }
                    div { class: "buttons",
                        button { class: "btn cancel", onclick: move |_| dialog.set(0), "Cancel" }
                        button { class: "btn main",
                            onclick: move |_| {
                                if dialog() == 1 {
                                    theme.set(choice());
                                    dialog.set(0);
                                } else {
                                    match calc::check_places(&places_text()) {
                                        Ok(n) => { calc.write().places = n; dialog.set(0); }
                                        Err(words) => problem.set(Some(words)),
                                    }
                                }
                            },
                            if dialog() == 1 { "Use" } else { "Save" }
                        }
                    }
                }
            }
        }
    }
}
