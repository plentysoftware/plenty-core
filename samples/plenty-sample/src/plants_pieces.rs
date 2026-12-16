//! The sample's "Plants pieces" screen (Settings › Sample checks): Plenty Plants' Plenty Core pieces with made-up
//! plants: Switch to with a second line on each tile and a row under them (homes), a chart of readings over time that
//! fits its width and speaks every reading, the light sensor (start, readings, the average over 20 seconds, stop),
//! and pages laid out by hand (15 pot labels with QR codes on A4, a report page with two photo boxes, a chart and a
//! table), each shared as a PDF. The plant identifier (`plenty-ml`) needs its model, so it's checked in Plants' own
//! model workflow, not here.

use std::cell::RefCell;
use std::rc::Rc;

use plenty_pdf::sheet::{self, Mark, Sheet};
use plenty_ui::chart::{over_time, Reading};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{ChartMark, PickerLine, PickerTile, SampleWindow};

fn marks(v: &[plenty_ui::chart::Mark]) -> ModelRc<ChartMark> {
    ModelRc::new(VecModel::from(
        v.iter()
            .map(|m| ChartMark {
                x: m.x,
                y: m.y,
                text: m.text.clone().into(),
            })
            .collect::<Vec<_>>(),
    ))
}

const HEIGHTS: [(f64, f64, &str); 6] = [
    (0.0, 58.0, "1 June"),
    (30.0, 61.0, "1 July"),
    (62.0, 66.5, "2 August"),
    (93.0, 70.0, "2 September"),
    (154.0, 77.0, "2 November"),
    (184.0, 82.0, "2 December"),
];

fn show_chart(w: &SampleWindow) {
    let readings: Vec<Reading> = HEIGHTS
        .iter()
        .map(|(at, v, when)| Reading {
            at: *at,
            value: *v,
            text: format!("{v} cm"),
            when: (*when).into(),
        })
        .collect();
    let ticks: Vec<(f64, String)> = [(0.0, "Jun"), (61.0, "Aug"), (122.0, "Oct"), (183.0, "Dec")]
        .iter()
        .map(|(t, s)| (*t, (*s).to_string()))
        .collect();
    let c = over_time("Height", &readings, &ticks);
    w.set_pp_line(c.line.into());
    w.set_pp_dots(marks(&c.dots));
    w.set_pp_ticks(marks(&c.ticks));
    w.set_pp_high(c.high.into());
    w.set_pp_low(c.low.into());
    w.set_pp_spoken(c.spoken.into());
}

fn show_homes(w: &SampleWindow) {
    let icon = slint::Image::load_from_svg_data(include_bytes!(
        "../../../crates/plenty-ui/ui/icons/home.svg"
    ))
    .unwrap_or_default();
    let tile = |id: &str, name: &str, detail: &str, on: bool| PickerTile {
        id: id.into(),
        name: name.into(),
        icon: icon.clone(),
        on,
        detail: detail.into(),
    };
    let lines = vec![
        PickerLine {
            label: "Homes".into(),
            left: tile("", "", "", false),
            right: tile("", "", "", false),
            two: false,
        },
        PickerLine {
            label: "".into(),
            left: tile("all", "All homes", "8 plants", false),
            right: tile("home", "Home", "Bohle Plains · 5 plants", true),
            two: true,
        },
        PickerLine {
            label: "".into(),
            left: tile("mum", "Mum's place", "Sarah's · 3 plants", false),
            right: tile("", "", "", false),
            two: false,
        },
    ];
    w.set_pp_lines(ModelRc::new(VecModel::from(lines)));
}

fn share_pdf(name: &str, pages: &[Sheet]) -> String {
    let bytes = match sheet::write(pages) {
        Ok(b) => b,
        Err(e) => return e.words().into(),
    };
    let Some(phone) = crate::system::phone() else {
        return format!(
            "A {} KB PDF made (the phone's system isn't reachable here to share it)",
            bytes.len() / 1024
        );
    };
    match plenty_shell::files::shared_file(phone, name) {
        Some(path) => match std::fs::write(&path, &bytes) {
            Ok(()) => plenty_shell::files::share_file(phone, &path, "application/pdf", "Share")
                .err()
                .unwrap_or_else(|| format!("A {} KB PDF, shared", bytes.len() / 1024)),
            Err(_) => "The PDF couldn't be written".into(),
        },
        None => "The PDF couldn't be written".into(),
    }
}

fn labels() -> Vec<Sheet> {
    let names = ["Monstera", "Basil", "Peace lily", "Fiddle-leaf fig", "Aloe"];
    let mut marks = Vec::new();
    for (i, (x, y, w, h)) in sheet::grid(plenty_pdf::A4, 3, 5, 24.0, 8.0)
        .into_iter()
        .enumerate()
    {
        let name = names.get(i % names.len()).copied().unwrap_or("Plant");
        marks.push(Mark::Line {
            points: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
            width: 0.5,
            grey: 0.75,
        });
        if let Some((size, dark)) =
            plenty_ui::qr::squares(&format!("plentyplants:plant?id=sample-{i}"))
        {
            let cell = (h - 24.0) / size as f32;
            marks.push(Mark::Squares {
                x: x + 8.0,
                y: y + 12.0,
                cell,
                size,
                dark,
            });
        }
        marks.push(Mark::Text {
            x: x + h - 8.0,
            y: y + 40.0,
            size: 13.0,
            bold: true,
            grey: 0.0,
            text: name.into(),
        });
        marks.push(Mark::Text {
            x: x + h - 8.0,
            y: y + 56.0,
            size: 8.0,
            bold: false,
            grey: 0.35,
            text: "Scan to open in Plenty Plants".into(),
        });
    }
    vec![Sheet {
        size: plenty_pdf::A4,
        marks,
    }]
}

fn report_page() -> Vec<Sheet> {
    let mut m = vec![
        Mark::Text {
            x: 40.0,
            y: 60.0,
            size: 22.0,
            bold: true,
            grey: 0.0,
            text: "Monstera".into(),
        },
        Mark::Text {
            x: 40.0,
            y: 78.0,
            size: 10.0,
            bold: false,
            grey: 0.35,
            text: "Monstera deliciosa · Home › Lounge".into(),
        },
        Mark::Text {
            x: 40.0,
            y: 100.0,
            size: 14.0,
            bold: true,
            grey: 0.0,
            text: "Progress report · 1 June to 14 December 2026".into(),
        },
        Mark::Fill {
            x: 40.0,
            y: 115.0,
            w: 250.0,
            h: 190.0,
            grey: 0.9,
        },
        Mark::Fill {
            x: 305.0,
            y: 115.0,
            w: 250.0,
            h: 190.0,
            grey: 0.9,
        },
        Mark::Text {
            x: 40.0,
            y: 340.0,
            size: 13.0,
            bold: true,
            grey: 0.0,
            text: "Growth".into(),
        },
    ];
    let rows = [
        ("Height", "58 cm", "82 cm", "+24 cm"),
        ("Leaves", "9", "14", "+5"),
    ];
    for (i, (a, b, c, d)) in rows.iter().enumerate() {
        let y = 362.0 + i as f32 * 18.0;
        for (j, t) in [a, b, c, d].iter().enumerate() {
            m.push(Mark::Text {
                x: 40.0 + j as f32 * 55.0,
                y,
                size: 10.0,
                bold: j == 0,
                grey: 0.0,
                text: (*t).to_string(),
            });
        }
    }
    let (cx, cy, cw, ch) = (300.0, 330.0, 255.0, 100.0);
    let pts: Vec<(f32, f32)> = HEIGHTS
        .iter()
        .map(|(at, v, _)| {
            (
                cx + (*at as f32 / 184.0) * cw,
                cy + ch - ((*v as f32 - 58.0) / 24.0) * ch,
            )
        })
        .collect();
    m.push(Mark::Line {
        points: vec![(cx, cy + ch), (cx + cw, cy + ch)],
        width: 0.5,
        grey: 0.6,
    });
    m.push(Mark::Line {
        points: pts,
        width: 1.5,
        grey: 0.0,
    });
    m.push(Mark::Text {
        x: 40.0,
        y: 800.0,
        size: 8.0,
        bold: false,
        grey: 0.4,
        text: "Made with Plenty Plants on 14 December 2026 · 1 of 1".into(),
    });
    vec![Sheet {
        size: plenty_pdf::A4,
        marks: m,
    }]
}

/// Opens the Plants pieces screen.
pub fn open(w: &SampleWindow) {
    show_chart(w);
    show_homes(w);
    w.set_pp_message("".into());
    w.set_pp_lux("The light sensor is off".into());
    let weak = w.as_weak();
    w.on_pp_homes(move || {
        if let Some(w) = weak.upgrade() {
            w.set_screen(26);
        }
    });
    let weak = w.as_weak();
    w.on_pp_picked(move |id| {
        if let Some(w) = weak.upgrade() {
            w.set_screen(25);
            w.set_pp_message(format!("Showing {id}").into());
        }
    });
    let weak = w.as_weak();
    w.on_pp_footer(move || {
        if let Some(w) = weak.upgrade() {
            w.set_screen(25);
            w.set_pp_message("Homes and spots would open here".into());
        }
    });
    let weak = w.as_weak();
    w.on_pp_pdf(move |which| {
        let words = if which == 0 {
            share_pdf("Plenty sample pot labels.pdf", &labels())
        } else {
            share_pdf("Plenty sample progress report.pdf", &report_page())
        };
        if let Some(w) = weak.upgrade() {
            w.set_pp_message(words.into());
        }
    });
    let timer: Rc<RefCell<Option<slint::Timer>>> = Rc::new(RefCell::new(None));
    let weak = w.as_weak();
    w.on_pp_light(move |on| {
        let Some(w) = weak.upgrade() else { return };
        if !on {
            timer.borrow_mut().take();
            #[cfg(target_os = "android")]
            if let Some(phone) = crate::system::phone() {
                plenty_shell::sensor::stop_light(phone);
            }
            w.set_pp_lux("The light sensor is off".into());
            return;
        }
        #[cfg(target_os = "android")]
        {
            let Some(phone) = crate::system::phone() else {
                return;
            };
            if !plenty_shell::sensor::start_light(phone) {
                w.set_pp_lux("This phone has no light sensor".into());
                return;
            }
            let readings = Rc::new(RefCell::new(plenty_shell::sensor::Readings::new(60_000)));
            let started = std::time::Instant::now();
            let t = slint::Timer::default();
            let weak = w.as_weak();
            t.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_millis(500),
                move || {
                    let now = started.elapsed().as_millis() as i64;
                    if let Some((lux, _)) = plenty_shell::sensor::light(phone) {
                        readings.borrow_mut().add(now, lux);
                    }
                    let r = readings.borrow();
                    let avg = r.average_since(now - 20_000).unwrap_or(0.0);
                    if let Some(w) = weak.upgrade() {
                        w.set_pp_lux(
                            format!(
                                "{} readings · average over 20 seconds {avg:.0} lux",
                                r.all().len()
                            )
                            .into(),
                        );
                    }
                },
            );
            *timer.borrow_mut() = Some(t);
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = &timer;
            w.set_pp_lux("The light sensor is on the phone only".into());
        }
    });
    w.set_screen(25);
}
