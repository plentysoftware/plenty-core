//! The sample's "Wallet pieces" screen (Settings › Sample checks): Plenty Wallet's Plenty Core pieces on a chooser
//! screen, each row trying one: the camera scanner for any barcode, a PDF's pages as pictures, a picture read in Rust
//! (and its hash), the files shared in, unlocking one thing, keeping one screen out of screenshots, full brightness,
//! a reminder with a button that opens a place, pinning a shortcut with a badge, Add to calendar's chooser, and what a
//! screen reader hears while selecting. What was read shows on the screen only (sizes and formats in the log, never
//! the codes).

use std::sync::atomic::{AtomicBool, Ordering};

use plenty_shell::files::{self, Pick};
use plenty_shell::shortcut::{self, Shortcut, ShortcutIcon};
use plenty_shell::{biometric, calendar, inbound, pdf, remind, scan, screen};
use plenty_ui::arrange::Selection;
use plenty_ui::picture::{self, Read};
use plenty_ui::settings::{make, Page, Row};
use slint::{ComponentHandle, Weak};

use crate::SampleWindow;

static SECURE: AtomicBool = AtomicBool::new(false);
static BRIGHT: AtomicBool = AtomicBool::new(false);

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn page() -> Page {
    make::page(
        "sample_wallet",
        "Wallet pieces",
        "",
        vec![
            make::section(
                Some("From the card"),
                vec![
                    make::chooser_row(
                        "Scan any barcode",
                        "The camera, every format, with the format back",
                        "search",
                        "wl_scan",
                    ),
                    make::chooser_row(
                        "Read a picture",
                        "PNG, JPEG or WebP, upright and made smaller, with its hash",
                        "data",
                        "wl_picture",
                    ),
                    make::chooser_row(
                        "Read a PDF's pages",
                        "Each page drawn as a picture by Android",
                        "import",
                        "wl_pdf",
                    ),
                    make::chooser_row(
                        "Files shared in",
                        "Share a .pkpass, a PDF or pictures to the sample first",
                        "send",
                        "wl_handed",
                    ),
                ],
            ),
            make::section(
                Some("On the phone"),
                vec![
                    make::chooser_row(
                        "Unlock one thing",
                        "Fingerprint, face or the phone's PIN",
                        "lock",
                        "wl_unlock",
                    ),
                    make::chooser_row(
                        "Keep out of screenshots",
                        "On for this screen, whatever Hide from screenshots says",
                        "shield",
                        "wl_secure",
                    ),
                    make::chooser_row(
                        "Full brightness",
                        "Brightness up and the screen kept on, then back",
                        "about",
                        "wl_bright",
                    ),
                    make::chooser_row(
                        "Remind in a minute",
                        "With a Show button that opens the sample",
                        "bell",
                        "wl_remind",
                    ),
                    make::chooser_row(
                        "Pin a shortcut",
                        "A round badge with letters, on the home screen",
                        "pin",
                        "wl_pin",
                    ),
                    make::chooser_row(
                        "Add to calendar",
                        "Android's chooser, an all-day event tomorrow",
                        "clock",
                        "wl_calendar",
                    ),
                    make::chooser_row(
                        "Selecting",
                        "What a screen reader hears for a selected card",
                        "check",
                        "wl_select",
                    ),
                ],
            ),
        ],
    )
}

/// Opens the screen.
pub fn open(w: &SampleWindow) {
    w.set_wl_sections(crate::settings_sections(&page()));
    w.set_wl_message(Default::default());
    w.set_screen(15);
    let weak = w.as_weak();
    w.on_wl_tapped(move |s, r| {
        let Some(w) = weak.upgrade() else { return };
        let row = page()
            .sections
            .get(s.max(0) as usize)
            .and_then(|sec| sec.rows.get(r.max(0) as usize).cloned());
        if let Some(Row::Action { id, .. }) = row.as_ref().map(Row::base) {
            tried(&w, id);
        }
    });
    let weak = w.as_weak();
    w.on_wl_back(move || {
        let Some(w) = weak.upgrade() else { return };
        // leaving: the window back to the person's own settings
        if let Some(phone) = crate::system::phone() {
            if SECURE.swap(false, Ordering::SeqCst) {
                let _ = screen::secure_while(phone, false);
            }
            if BRIGHT.swap(false, Ordering::SeqCst) {
                let _ = screen::brightness(phone, None);
                let _ = screen::keep_on(phone, false);
            }
        }
        w.set_screen(1);
    });
}

fn say(weak: Weak<SampleWindow>, words: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(w) = weak.upgrade() {
            w.set_wl_message(words.into());
        }
    });
}

fn tried(w: &SampleWindow, id: &str) {
    let Some(phone) = crate::system::phone() else {
        w.set_wl_message("The phone's system isn't reachable here".into());
        return;
    };
    let weak = w.as_weak();
    let shown = match id {
        "wl_scan" => {
            let r = files::pick(
                phone,
                &Pick::Barcode("Fit the barcode in the box".into()),
                move |a| {
                    let words = match scan::Scanned::from_answer(a.as_deref()) {
                        Some(s) => format!(
                            "{}: {} ({} characters)",
                            s.format,
                            s.text.chars().take(40).collect::<String>(),
                            s.text.chars().count()
                        ),
                        None => "Nothing scanned".into(),
                    };
                    say(weak, words);
                },
            );
            r.err()
        }
        "wl_picture" => {
            let r = files::pick(phone, &Pick::Open("image/*".into()), move |a| {
                let Some(address) = a else { return };
                std::thread::spawn(move || {
                    let words = match files::read(phone, &address) {
                        Err(e) => e,
                        Ok(bytes) => {
                            let hash =
                                plenty_sync::files::sha256_of(&mut &bytes[..]).unwrap_or_default();
                            let size = picture::size_of(&bytes);
                            match picture::decode(
                                &bytes,
                                &Read {
                                    max_side: 1600,
                                    upright: true,
                                },
                            ) {
                                Ok(p) => {
                                    phone.log(&format!(
                                        "wallet pieces: picture {} × {}",
                                        p.width, p.height
                                    ));
                                    format!(
                                        "{:?} as stored {:?}; read upright at {} × {}; hash {}…",
                                        picture::format_of(&bytes),
                                        size.unwrap_or((0, 0)),
                                        p.width,
                                        p.height,
                                        hash.chars().take(10).collect::<String>()
                                    )
                                }
                                Err(e) => e.words().to_string(),
                            }
                        }
                    };
                    say(weak, words);
                });
            });
            r.err()
        }
        "wl_pdf" => {
            let r = files::pick(phone, &Pick::Open("application/pdf".into()), move |a| {
                let Some(address) = a else { return };
                std::thread::spawn(move || {
                    let words = match pdf::sizes(phone, &address) {
                        Err(e) => e.words().to_string(),
                        Ok(pages) => match pdf::page(phone, &address, 0, 1200) {
                            Ok(p) => {
                                let dark = p.pixels.iter().filter(|px| *px & 0xFF < 0x80).count();
                                phone.log(&format!(
                                    "wallet pieces: pdf {} pages, page 1 {} × {}",
                                    pages.len(),
                                    p.width,
                                    p.height
                                ));
                                format!(
                                    "{} pages; page 1 drawn {} × {} ({} dark pixels)",
                                    pages.len(),
                                    p.width,
                                    p.height,
                                    dark
                                )
                            }
                            Err(e) => e.words().to_string(),
                        },
                    };
                    say(weak, words);
                });
            });
            r.err()
        }
        "wl_handed" => {
            let all = inbound::handed(phone);
            let words = if all.is_empty() {
                "Nothing was shared in. Share a .pkpass, a PDF or pictures to the sample."
                    .to_string()
            } else {
                let sizes: Vec<String> = all
                    .iter()
                    .map(|h| match inbound::read_handed(phone, h, 30 * 1024 * 1024) {
                        Ok(b) => format!(
                            "{} ({}, .{}, {} bytes)",
                            h.name,
                            h.mime,
                            h.ending(),
                            b.len()
                        ),
                        Err(e) => format!("{}: {}", h.name, e.words()),
                    })
                    .collect();
                format!("{} shared in: {}", all.len(), sizes.join("; "))
            };
            w.set_wl_message(words.into());
            None
        }
        "wl_unlock" => {
            if !biometric::has_lock(phone) {
                w.set_wl_message("This phone has no screen lock, so ID cards can't be locked. Set one in your phone's settings.".into());
                return;
            }
            biometric::unlock(phone, "Unlock to show", "Driver licence", move |a| {
                say(weak, format!("Unlock: {a:?}"));
            })
            .err()
        }
        "wl_secure" => {
            let on = !SECURE.load(Ordering::SeqCst);
            SECURE.store(on, Ordering::SeqCst);
            let r = screen::secure_while(phone, on);
            w.set_wl_message(
                if on {
                    "Kept out of screenshots: try one"
                } else {
                    "Back to Hide from screenshots' own setting"
                }
                .into(),
            );
            r.err()
        }
        "wl_bright" => {
            let on = !BRIGHT.load(Ordering::SeqCst);
            BRIGHT.store(on, Ordering::SeqCst);
            let _ = screen::keep_on(phone, on);
            let r = screen::brightness(phone, on.then_some(1.0));
            w.set_wl_message(
                if on {
                    "☀ Screen turned up to full brightness"
                } else {
                    "Brightness back to the phone's"
                }
                .into(),
            );
            r.err()
        }
        "wl_remind" => {
            let _ =
                plenty_shell::notify::channel(phone, "sample_today", "On the day of a pass", true);
            let mut rem = remind::Reminder::new("wallet-sample", now() + 60_000, 7301);
            rem.title = "Sample flight".into();
            rem.text = "In 3 hours · 10:58 pm · Gate 4".into();
            rem.channel = "sample_today".into();
            rem.open = "card:sample".into();
            rem.buttons = vec![remind::Button::opens(
                "show:sample",
                "Show pass",
                "card:sample",
            )];
            let r = remind::set(phone, &rem);
            w.set_wl_message(
                "In about a minute (as close as Android allows): tap Show pass".into(),
            );
            r.err()
        }
        "wl_pin" => {
            let s = Shortcut::new("card-sample", "Sample rewards card", "card:sample").icon(
                ShortcutIcon::Badge {
                    colour: 0xFF1E5FB4,
                    on: 0xFFFFFFFF,
                    letters: "SR".into(),
                },
            );
            let asked = shortcut::can_pin(phone) && shortcut::pin(phone, &s);
            w.set_wl_message(
                if asked {
                    "The home screen asks where to put it"
                } else {
                    "Your home screen doesn't take shortcuts."
                }
                .into(),
            );
            None
        }
        "wl_calendar" => {
            let tomorrow = calendar::Day::local(now() + 86_400_000, 0);
            let mut e = calendar::NewEvent::on_day("Sample card runs out", tomorrow);
            e.notes = "Added by the Plenty sample".into();
            calendar::add_with_chooser(phone, &e, "Add to calendar").err()
        }
        "wl_select" => {
            let mut s = Selection::new();
            s.add("fr");
            w.set_wl_message(
                format!(
                    "{} · {} · {}",
                    s.count_words(),
                    s.spoken("fr", "FreshMart Rewards"),
                    s.spoken("hg", "Hardware gift card")
                )
                .into(),
            );
            None
        }
        _ => None,
    };
    if let Some(e) = shown {
        w.set_wl_message(e.into());
    }
}
