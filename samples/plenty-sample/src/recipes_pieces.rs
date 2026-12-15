//! The sample's "Recipes pieces" screen (Settings › Sample checks): Plenty Recipes' Plenty Core pieces: reading a
//! made-up recipe page with `plenty-web` (JSON-LD, the photo, and the safe-hop rule), the volume keys handed to a
//! screen, a long job with its progress notification and Stop, the new icons, and the + that opens a menu above it.

use std::time::Duration;

use slint::ComponentHandle;

use crate::SampleWindow;

const PAGE: &str = r#"<html><head><meta property="og:image" content="/img/pav.jpg">
<script type="application/ld+json">{"@graph":[{"@type":"WebSite"},{"@type":"Recipe","name":"Pavlova",
"recipeIngredient":["4 egg whites","1 cup caster sugar","300 ml cream"],
"recipeInstructions":[{"@type":"HowToStep","text":"Beat the whites&#44; then the sugar."},{"@type":"HowToStep","text":"Bake for 1½ hours."}]}]}</script>
</head><body></body></html>"#;

fn read_page() -> String {
    let page = plenty_web::Page::parse(PAGE);
    let blocks = page.json_ld();
    let found = plenty_web::things_of_type(&blocks, "Recipe");
    let Some(r) = found.first() else {
        return "No recipe found".to_string();
    };
    let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let n = r
        .get("recipeIngredient")
        .and_then(|v| v.as_array())
        .map_or(0, Vec::len);
    let photo = page
        .meta("og:image")
        .map(|i| plenty_web::resolve("https://dishes.example.com/pav", &i))
        .unwrap_or_default();
    let public = |_: &str| Some(vec![std::net::IpAddr::from([93, 184, 216, 34])]);
    let home = |_: &str| Some(vec![std::net::IpAddr::from([192, 168, 1, 1])]);
    let hop = plenty_web::next_hop("http://dishes.example.com/pav", None, &public)
        .unwrap_or_else(|_| "refused".to_string());
    let router = match plenty_web::next_hop("https://router.example.com/", None, &home) {
        Ok(_) => "taken (wrong!)",
        Err(_) => "refused",
    };
    format!("{name}: {n} ingredients. Photo {photo}. Next hop {hop}. A redirect into the home network: {router}.")
}

/// Opens the Recipes pieces screen.
pub fn open(w: &SampleWindow) {
    w.set_rp_web("".into());
    w.set_rp_key("".into());
    w.set_rp_job("".into());
    w.set_rp_picked("".into());
    let weak = w.as_weak();
    w.on_rp_read_page(move || {
        if let Some(w) = weak.upgrade() {
            w.set_rp_web(read_page().into());
        }
    });
    let weak = w.as_weak();
    w.on_rp_menu_picked(move |i| {
        if let Some(w) = weak.upgrade() {
            let what = ["New book", "Scan a cookbook", "Import a PDF book"]
                .get(i.max(0) as usize)
                .copied()
                .unwrap_or("");
            w.set_rp_picked(format!("Picked: {what}").into());
        }
    });
    let weak = w.as_weak();
    w.on_rp_keys(move |on| {
        if let Some(w) = weak.upgrade() {
            keys(&w, on);
        }
    });
    let weak = w.as_weak();
    w.on_rp_start_job(move || {
        if let Some(w) = weak.upgrade() {
            job(&w);
        }
    });
    w.set_screen(24);
}

#[cfg(target_os = "android")]
fn keys(w: &SampleWindow, on: bool) {
    use std::rc::Rc;
    let Some(phone) = crate::system::phone() else {
        w.set_rp_key("No phone".into());
        return;
    };
    if let Err(e) = plenty_shell::screen::volume_keys(phone, on) {
        w.set_rp_key(e.into());
        return;
    }
    if !on {
        w.set_rp_key("The volume keys are Android's again".into());
        return;
    }
    w.set_rp_key("Press volume up or down".into());
    let timer = Rc::new(slint::Timer::default());
    let (weak, t2) = (w.as_weak(), timer.clone());
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(150),
        move || {
            let Some(w) = weak.upgrade() else {
                t2.stop();
                return;
            };
            if !w.get_rp_keys_on() || w.get_screen() != 24 {
                let _ = plenty_shell::screen::volume_keys(phone, false);
                t2.stop();
                return;
            }
            while let Some(k) = plenty_shell::screen::take_volume_key(phone) {
                let said = match k {
                    plenty_shell::screen::VolumeKey::Down => "Volume down: next step",
                    plenty_shell::screen::VolumeKey::Up => "Volume up: back a step",
                };
                w.set_rp_key(said.into());
            }
        },
    );
}

#[cfg(not(target_os = "android"))]
fn keys(w: &SampleWindow, _on: bool) {
    w.set_rp_key("Only on a phone".into());
}

#[cfg(target_os = "android")]
fn job(w: &SampleWindow) {
    use plenty_shell::job::{self, Progress};
    let Some(phone) = crate::system::phone() else {
        w.set_rp_job("No phone".into());
        return;
    };
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let of = 5;
        let mut said = "Done: 5 of 5".to_string();
        for done in 0..of {
            let p = Progress {
                job: "sample".into(),
                channel: "sample-job".into(),
                channel_name: "Sample job".into(),
                title: "Reading your scanned pages".into(),
                text: format!("Reading page {} of {of}", done + 1),
                done,
                of,
                stop: "Stop".into(),
                open: String::new(),
            };
            if let Err(e) = job::show(phone, &p) {
                said = e;
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
            if job::stop_asked(phone) {
                said = format!("Stopped after {} of {of}", done + 1);
                break;
            }
        }
        let _ = job::finish(phone);
        let _ = weak.upgrade_in_event_loop(move |w| w.set_rp_job(said.into()));
    });
    w.set_rp_job("Running: see the notification".into());
}

#[cfg(not(target_os = "android"))]
fn job(w: &SampleWindow) {
    w.set_rp_job("Only on a phone".into());
}
