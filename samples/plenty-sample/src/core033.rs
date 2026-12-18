//! The sample's "Core 0.33.0 pieces" screen (Settings › Sample checks): each piece Plenty Core 0.33.0 added for the
//! apps' 0.22.0, tried once. What happened shows at the top of the screen and in the phone's log (ids and counts only,
//! never what was picked).

use std::sync::atomic::{AtomicBool, Ordering};

use plenty_shell::files::{pick, Pick};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};

use crate::{HelpItem, SampleWindow};

static LOCK_WORDS: AtomicBool = AtomicBool::new(false);

fn say(w: &Weak<SampleWindow>, text: String) {
    let w = w.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(w) = w.upgrade() {
            w.set_c3_said(text.into());
        }
    });
}

fn app() -> plenty_ui::settings::App {
    plenty_ui::settings::App {
        name: "Plenty sample".into(),
        help_page: Some("https://github.com/plentysoftware/plenty-core#help".into()),
        version: "0.33.0".into(),
        ..plenty_ui::actions::test_app()
    }
}

/// Opens the screen and wires its rows.
pub fn open(w: &SampleWindow) {
    w.set_c3_said("Tap a row to try it.".into());
    let help: Vec<HelpItem> = plenty_ui::help::items(&[(
        "What is this sample?".into(),
        "Plenty Core's own app: every shared piece, with made-up things, for the screens check."
            .into(),
    )])
    .into_iter()
    .map(|(q, a)| HelpItem {
        question: q.into(),
        answer: a.into(),
    })
    .collect();
    w.set_c3_help(ModelRc::new(VecModel::from(help)));
    w.set_c3_details(
        plenty_ui::feedback::details(
            "Plenty sample",
            Some("0.33.0"),
            None,
            "16",
            36,
            "Google",
            "Pixel 9a",
        )
        .into(),
    );
    w.set_screen(30);
    let weak = w.as_weak();
    w.on_c3_tapped(move |id| tapped(&weak, id.as_str()));
    let weak = w.as_weak();
    w.on_c3_feedback(move |email, message, details| {
        let form = plenty_ui::feedback::Form::new(
            &app(),
            &plenty_ui::feedback::details(
                "Plenty sample",
                Some("0.33.0"),
                None,
                "16",
                36,
                "Google",
                "Pixel 9a",
            ),
        );
        let link = if email {
            form.email(&message, details)
        } else {
            form.github(&message, details)
        };
        match (link, crate::system::phone()) {
            (None, _) => say(
                &weak,
                plenty_ui::words::word("plenty_core_feedback_empty").to_string(),
            ),
            (Some(l), Some(p)) => {
                let _ = plenty_shell::files::open_link(p, &l);
            }
            _ => {}
        }
    });
}

fn tapped(weak: &Weak<SampleWindow>, id: &str) {
    let Some(phone) = crate::system::phone() else {
        say(weak, "Not on a phone".into());
        return;
    };
    let w = weak.clone();
    match id {
        "photos" => {
            let r = pick(phone, &Pick::Images(5), move |a| {
                let n = plenty_shell::files::many(a.as_deref()).len();
                say(&w, format!("Photos picked: {n}"));
            });
            if let Err(e) = r {
                say(weak, e);
            }
        }
        "music" => {
            let pkg = plenty_shell::alarm::MUSIC_PACKAGE;
            if !plenty_shell::apps::can_answer(phone, pkg, plenty_shell::alarm::MUSIC_PICK) {
                say(
                    weak,
                    "Plenty Music isn't on this phone, so an alarm rings its own sound.".into(),
                );
                return;
            }
            let what = Pick::Family {
                package: pkg.into(),
                action: plenty_shell::alarm::MUSIC_PICK.into(),
                extras: vec![],
            };
            let _ = pick(phone, &what, move |a| {
                let got = plenty_shell::apps::answer(a.as_deref());
                say(
                    &w,
                    format!(
                        "Plenty Music answered: {}",
                        got.map_or("no", |m| if m.contains_key("play") {
                            "a choice"
                        } else {
                            "nothing"
                        })
                    ),
                );
            });
        }
        "ring" => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let ring = plenty_shell::alarm::Ring {
                title: "Sample alarm".into(),
                text: "Wake-up music, or the alarm sound after 15 seconds".into(),
                stop: "Stop".into(),
                snooze: "Snooze".into(),
                hand_over: plenty_shell::alarm::HandOver::from_sound("plentymusic:liked", 30),
                ..plenty_shell::alarm::Ring::new("sample-music", now + 20_000)
            };
            let r = plenty_shell::alarm::set(phone, &ring);
            say(
                weak,
                format!(
                    "Ringing in 20 seconds: {}",
                    if r.is_ok() { "set" } else { "couldn't be set" }
                ),
            );
        }
        "maps" => {
            let r = plenty_shell::apps::open(phone, "org.plentysoftware.maps", None);
            say(weak, format!("Open Plenty Maps: {r:?}"));
        }
        "tile" => {
            let r = plenty_shell::widget::request_tile(phone, "", move |a| {
                say(&w, format!("The tile: {a:?}"));
            });
            if let Err(e) = r {
                say(weak, e);
            }
        }
        "barcode" => {
            // a made-up Code 128 picture: bars of black and white, then the number under it
            let (bw, bh) = (600usize, 160usize);
            let px: Vec<u32> = (0..bw * bh)
                .map(|i| {
                    if (i % bw / 6) % 3 == 0 {
                        0xFF00_0000
                    } else {
                        0xFFFF_FFFF
                    }
                })
                .collect();
            match plenty_codes::draw::words_under(&px, bw, "4006 3810 0123", 40) {
                Some((out, ow, oh)) => {
                    let mut buf =
                        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(ow as u32, oh as u32);
                    for (d, s) in buf.make_mut_slice().iter_mut().zip(out) {
                        *d = slint::Rgba8Pixel {
                            r: (s >> 16) as u8,
                            g: (s >> 8) as u8,
                            b: s as u8,
                            a: 0xFF,
                        };
                    }
                    if let Some(win) = weak.upgrade() {
                        win.set_c3_barcode(slint::Image::from_rgba8(buf));
                        win.set_c3_has_barcode(true);
                    }
                    say(weak, format!("The barcode with its number: {ow} × {oh}"));
                }
                None => say(weak, "The barcode couldn't be drawn".into()),
            }
        }
        "nearby" => {
            let sent = plenty_shell::nearby::send_text(
                phone,
                "org.plentysoftware.sample",
                "A link",
                "https://plentysoftware.org",
            );
            say(
                weak,
                format!(
                    "Send once: in the code {}, over Wi-Fi {}",
                    sent.plan.qr.is_some(),
                    sent.over_wifi()
                ),
            );
        }
        "lockscreen" => {
            let on = !LOCK_WORDS.fetch_xor(true, Ordering::Relaxed);
            plenty_shell::lockscreen::set_lock_screen(if on {
                plenty_shell::lockscreen::LockScreen::Words(
                    "Plenty sample".into(),
                    "Something's ready".into(),
                )
            } else {
                plenty_shell::lockscreen::LockScreen::Everything
            });
            let _ = plenty_shell::notify::show(
                phone,
                &plenty_shell::notify::Note {
                    id: 33,
                    channel: "sample".into(),
                    title: "Bins".into(),
                    text: "Put the bins out tonight".into(),
                    actions: vec![],
                },
            );
            say(
                weak,
                format!(
                    "Lock-screen words: {}",
                    if on {
                        "on (lock the phone to see them)"
                    } else {
                        "off"
                    }
                ),
            );
        }
        "mics" => {
            let kinds: Vec<&str> = plenty_shell::audio::mics(phone)
                .iter()
                .map(|m| m.kind.id())
                .collect();
            let offered = plenty_shell::camera::Mic::offered(&kinds);
            say(
                weak,
                format!(
                    "The camera's microphones: {}",
                    offered
                        .iter()
                        .map(|m| m.id())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
        "help_web" => {
            let _ = plenty_shell::files::open_link(phone, &plenty_ui::help::web_page(&app()));
        }
        "help" | "feedback" => {}
        _ => say(weak, SharedString::from("Not in the sample").to_string()),
    }
}
