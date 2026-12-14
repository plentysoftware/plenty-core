//! The sample's "Weather pieces" screens (Settings › Sample checks): the top bar's own lines and dots, a warning at a
//! level, the charts that speak, the zoomable layered picture with its timeline, the list picker (Your places), the
//! map point picker on OpenStreetMap's tiles, and the shell's Weather pieces (rough location, Do Not Disturb, placing
//! the widget, what was shared in, a notification button that opens a place). Positions show on the screen only,
//! never in the log.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use plenty_sync::tiles::{TileCache, OSM};
use plenty_ui::chart::{self, Chart, Point};
use plenty_ui::frames::{self, Playback};
use plenty_ui::list_pick::{self, Item};
use plenty_ui::map::{self, MapView};
use plenty_ui::warning::Level;
use slint::{
    Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
    Weak,
};

use crate::{ChartBar, ChartMark, ListPickAction, ListPickItem, MapTile, SampleWindow};

const SIZE: u32 = 256;

struct Pieces {
    playback: Playback,
    frames: Vec<Image>,
    // bumped on every Play and Pause, so an older timer stops
    run: u32,
    map: MapView,
    tiles: HashMap<(u8, u32, u32), Image>,
    places: Vec<Item>,
}

thread_local! {
    static PIECES: RefCell<Option<Pieces>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Pieces) -> R) -> Option<R> {
    PIECES.with(|p| p.borrow_mut().as_mut().map(f))
}

fn picture(f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(SIZE, SIZE);
    for (i, px) in buf.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % SIZE, i as u32 / SIZE);
        let [r, g, b, a] = f(x, y);
        *px = Rgba8Pixel { r, g, b, a };
    }
    Image::from_rgba8(buf)
}

// a made-up radar: sea and land below, rain moving across in frames, range rings above
fn layers() -> (Vec<Image>, Vec<Image>, Vec<Image>) {
    let ground = picture(|x, y| {
        if (y as f32) > 120.0 + 30.0 * ((x as f32) / 40.0).sin() {
            [0x2E, 0x34, 0x2A, 0xFF]
        } else {
            [0x10, 0x1F, 0x33, 0xFF]
        }
    });
    let frames = (0..8)
        .map(|n| {
            let cx = 40.0 + n as f32 * 22.0;
            picture(move |x, y| {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - 90.0).powi(2)).sqrt();
                match d {
                    d if d < 10.0 => [0xE5, 0x39, 0x35, 0xE0],
                    d if d < 22.0 => [0xF5, 0xD0, 0x3B, 0xC0],
                    d if d < 40.0 => [0x2E, 0x9E, 0x4F, 0xA0],
                    _ => [0, 0, 0, 0],
                }
            })
        })
        .collect();
    let rings = picture(|x, y| {
        let d = ((x as f32 - 128.0).powi(2) + (y as f32 - 128.0).powi(2)).sqrt();
        if (d % 40.0) < 1.0 && (x + y) % 6 < 3 {
            [0xFF, 0xFF, 0xFF, 0x80]
        } else {
            [0, 0, 0, 0]
        }
    });
    (vec![ground], frames, vec![rings])
}

fn hourly() -> Chart {
    let points = (0..48)
        .map(|i| {
            let hour = (13 + i) % 24;
            let label = match hour {
                0 => "12 am".to_string(),
                12 => "12 pm".to_string(),
                h if h < 12 => format!("{h} am"),
                h => format!("{} pm", h - 12),
            };
            let label = if i == 0 { "Now".to_string() } else { label };
            let day = if i < 11 {
                "today"
            } else if i < 35 {
                "Tuesday"
            } else {
                "Wednesday"
            };
            let t = 29.0 + 5.0 * ((i as f64 - 2.0) / 24.0 * std::f64::consts::TAU).cos();
            let rain = if (2..6).contains(&i) {
                60.0 - (i as f64 - 3.5).abs() * 20.0
            } else {
                0.0
            };
            let mut p = Point::new(
                &label,
                &format!("{label} {day}"),
                Some(t.round()),
                &format!("{}°", t.round()),
            )
            .with_bar(rain, &format!("{rain}%"));
            if i == 11 {
                p = p.with_day("Tue 15");
            } else if i == 35 {
                p = p.with_day("Wed 16");
            }
            p
        })
        .collect();
    Chart::new("Temperature", "Chance of rain", points)
}

fn marks(m: &[chart::Mark]) -> ModelRc<ChartMark> {
    ModelRc::new(VecModel::from(
        m.iter()
            .map(|m| ChartMark {
                x: m.x,
                y: m.y,
                text: m.text.clone().into(),
            })
            .collect::<Vec<_>>(),
    ))
}

fn icon(name: &str) -> Image {
    plenty_ui::icons::svg(name)
        .and_then(|b| Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

fn show_places(w: &SampleWindow, p: &Pieces, query: &str) {
    let row = |i: &Item| ListPickItem {
        id: i.id.clone().into(),
        icon: icon("place"),
        has_icon: true,
        name: i.name.clone().into(),
        line: i.line.clone().into(),
        value: i.value.clone().into(),
        picture: Image::default(),
        has_picture: false,
        chosen: i.chosen,
        spoken: i.spoken().into(),
    };
    let mine: Vec<ListPickItem> = p.places.iter().map(row).collect();
    w.set_wx_items(ModelRc::new(VecModel::from(mine)));
    let world = [
        Item::new("Townsville", "Townsville", "QLD 4810"),
        Item::new("Toowoomba", "Toowoomba", "QLD 4350"),
        Item::new("Tokyo", "Tokyo", "Japan"),
    ];
    let found = list_pick::filter(&world, query);
    w.set_wx_status(if query.trim().is_empty() || !found.is_empty() {
        SharedString::new()
    } else {
        "Nothing found. Try a postcode or a nearby town.".into()
    });
    w.set_wx_results(ModelRc::new(VecModel::from(
        found.iter().map(row).collect::<Vec<_>>(),
    )));
}

fn show_frame(w: &SampleWindow, p: &Pieces) {
    let at = p.playback.at;
    if let Some(f) = p.frames.get(at) {
        w.set_wx_frame(f.clone());
    }
    let time = format!("2:{:02} pm", 10 + at * 5);
    w.set_wx_at(at as i32);
    w.set_wx_playing(p.playback.playing);
    w.set_wx_play_label(p.playback.button().into());
    w.set_wx_frame_spoken(frames::spoken(&p.playback, &time).into());
    w.set_wx_time(time.into());
}

fn tick(weak: Weak<SampleWindow>, run: u32) {
    let delay = with(|p| p.playback.delay()).unwrap_or(Duration::from_millis(500));
    slint::Timer::single_shot(delay, move || {
        let Some(w) = weak.upgrade() else { return };
        let go = with(|p| {
            if p.run != run || !p.playback.playing {
                return false;
            }
            p.playback.step();
            show_frame(&w, p);
            true
        });
        if go == Some(true) {
            tick(weak, run);
        }
    });
}

fn cache() -> TileCache {
    let dir = crate::system::phone()
        .and_then(|p| p.cache())
        .unwrap_or_else(std::env::temp_dir);
    TileCache::new(&dir, OSM, "PlentySample/0.1 (+https://plentysoftware.org)")
}

static FETCHING: Mutex<Option<HashSet<(u8, u32, u32)>>> = Mutex::new(None);

fn show_map(w: &SampleWindow) {
    let weak = w.as_weak();
    let Some((tiles, missing, pin)) = with(|p| {
        let cache = cache();
        let mut out = Vec::new();
        let mut missing = Vec::new();
        for t in p.map.tiles(OSM.max_zoom) {
            let key = (t.z, t.x, t.y);
            if !p.tiles.contains_key(&key) {
                if let Some(path) = cache.kept(t.z, t.x, t.y) {
                    if let Ok(img) = Image::load_from_path(&path) {
                        p.tiles.insert(key, img);
                    }
                }
            }
            match p.tiles.get(&key) {
                Some(img) => out.push(MapTile {
                    image: img.clone(),
                    left: t.left as f32,
                    top: t.top as f32,
                    size: t.size as f32,
                }),
                None => missing.push(key),
            }
        }
        // keep the memory small: only what's on screen stays
        if p.tiles.len() > 200 {
            p.tiles.clear();
        }
        (out, missing, p.map.pin_on_screen())
    }) else {
        return;
    };
    w.set_wx_tiles(ModelRc::new(VecModel::from(tiles)));
    w.set_wx_has_pin(pin.is_some());
    if let Some((x, y)) = pin {
        w.set_wx_pin_x(x as f32);
        w.set_wx_pin_y(y as f32);
    }
    if missing.is_empty() {
        return;
    }
    // one fetch at a time (OpenStreetMap's tile policy: no more than two connections)
    let todo: Vec<(u8, u32, u32)> = {
        let Ok(mut f) = FETCHING.lock() else { return };
        let set = f.get_or_insert_with(HashSet::new);
        if !set.is_empty() {
            return;
        }
        set.extend(missing.iter().copied());
        missing
    };
    std::thread::spawn(move || {
        let c = cache();
        let failed = Arc::new(Mutex::new(0usize));
        for (z, x, y) in &todo {
            if c.get(*z, *x, *y).is_err() {
                if let Ok(mut n) = failed.lock() {
                    *n += 1;
                }
            }
        }
        let _ = c.tidy(2000);
        if let Ok(mut f) = FETCHING.lock() {
            *f = None;
        }
        let failed = failed.lock().map(|n| *n).unwrap_or(0);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = weak.upgrade() {
                if failed > 0 {
                    w.set_wx_pin_problem(
                        format!(
                            "{failed} map pieces couldn't be fetched. Check the phone is online."
                        )
                        .into(),
                    );
                }
                show_map(&w);
            }
        });
    });
}

/// Opens the Weather pieces screen.
pub fn open(w: &SampleWindow) {
    let (below, run, above) = layers();
    let mut playback = Playback::new(run.len());
    playback.seek(run.len().saturating_sub(1));
    let pieces = Pieces {
        playback,
        frames: run,
        run: 0,
        map: MapView::new(-19.31, 146.73, 12.0, 400.0, 600.0),
        tiles: HashMap::new(),
        places: vec![
            Item::new("bohle", "Bohle Plains", "My location · follows the phone")
                .value("33°")
                .chosen(true),
            Item::new("cairns", "Cairns", "QLD 4870").value("31°"),
            Item::new("london", "London", "England, United Kingdom").value("6°"),
        ],
    };
    w.set_wx_below(ModelRc::new(VecModel::from(below)));
    w.set_wx_above(ModelRc::new(VecModel::from(above)));
    w.set_wx_count(pieces.frames.len() as i32);
    show_frame(w, &pieces);
    // the chart, the next hour, the week's range and a meter
    let d = chart::draw(&hourly());
    w.set_wx_units(d.width);
    w.set_wx_line(d.line.clone().into());
    w.set_wx_bars(ModelRc::new(VecModel::from(
        d.bars
            .iter()
            .map(|b| ChartBar {
                x: b.x,
                height: b.height,
            })
            .collect::<Vec<_>>(),
    )));
    w.set_wx_labels(marks(&d.labels));
    w.set_wx_tags(marks(&d.tags));
    w.set_wx_days(marks(&d.days));
    w.set_wx_spoken(d.spoken.into());
    let next = [0.0, 0.0, 0.3, 1.2, 2.0];
    w.set_wx_next_hour(ModelRc::new(VecModel::from(chart::columns(&next, 2.0))));
    w.set_wx_next_spoken(
        chart::columns_spoken(
            "Rain in the next hour, from about 3:40 pm",
            &["Now", "+15 min", "+30 min", "+45 min", "+60 min"],
            &["none", "none", "0.3 mm", "1.2 mm", "2 mm"],
        )
        .into(),
    );
    let (from, to) = chart::range(24.0, 34.0, 20.0, 36.0);
    w.set_wx_from(from);
    w.set_wx_to(to);
    w.set_wx_meter(chart::meter(68.0, 100.0));
    // the sample starts on true black, a dark theme
    let (tone, on) = Level::Severe.tone(true);
    let c = |v: u32| Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    w.set_wx_tone(c(tone));
    w.set_wx_on_tone(c(on));
    w.set_wx_level(Level::Severe.word().into());
    w.set_wx_attribution(OSM.attribution.into());
    w.set_wx_pin_line("Tap the map where you want it first".into());
    w.set_wx_adds(ModelRc::new(VecModel::from(vec![
        ListPickAction {
            id: "map".into(),
            icon: icon("place"),
            label: "Pick on a map".into(),
        },
        ListPickAction {
            id: "coords".into(),
            icon: icon("plus"),
            label: "Enter coordinates or paste a map link".into(),
        },
    ])));
    show_places(w, &pieces, "");
    PIECES.with(|p| *p.borrow_mut() = Some(pieces));
    w.set_wx_message(SharedString::new());
    w.set_screen(12);
    wire(w);
}

fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_wx_play(move || {
        let Some(w) = weak.upgrade() else { return };
        let run = with(|p| {
            p.playback.toggle();
            p.run = p.run.wrapping_add(1);
            show_frame(&w, p);
            p.playback.playing.then_some(p.run)
        })
        .flatten();
        if let Some(run) = run {
            tick(w.as_weak(), run);
        }
    });
    let weak = w.as_weak();
    w.on_wx_seek(move |i| {
        let Some(w) = weak.upgrade() else { return };
        with(|p| {
            p.playback.seek(i.max(0) as usize);
            p.run = p.run.wrapping_add(1);
            show_frame(&w, p);
        });
    });
    let weak = w.as_weak();
    w.on_wx_searched(move |q| {
        let Some(w) = weak.upgrade() else { return };
        with(|p| show_places(&w, p, &q));
    });
    let weak = w.as_weak();
    w.on_wx_picked(move |id| {
        let Some(w) = weak.upgrade() else { return };
        with(|p| {
            for i in p.places.iter_mut() {
                i.chosen = i.id == id.as_str();
            }
            if let Some(n) = p.places.iter().position(|i| i.chosen) {
                w.set_wx_dot(n as i32);
            }
            show_places(&w, p, "");
        });
    });
    let weak = w.as_weak();
    w.on_wx_add(move |id| {
        let Some(w) = weak.upgrade() else { return };
        if id.as_str() == "map" {
            w.set_screen(14);
            show_map(&w);
        } else {
            w.set_wx_message(format!("Add: {id}").into());
            w.set_screen(12);
        }
    });
    let weak = w.as_weak();
    w.on_wx_map_open(move || {
        if let Some(w) = weak.upgrade() {
            show_map(&w);
        }
    });
    let weak = w.as_weak();
    w.on_wx_map_size(move |width, height| {
        let Some(w) = weak.upgrade() else { return };
        with(|p| p.map.resize(f64::from(width), f64::from(height)));
        show_map(&w);
    });
    let weak = w.as_weak();
    w.on_wx_map_moved(move |dx, dy| {
        let Some(w) = weak.upgrade() else { return };
        with(|p| p.map.drag(f64::from(dx), f64::from(dy)));
        show_map(&w);
    });
    let weak = w.as_weak();
    w.on_wx_map_zoomed(move |f, x, y| {
        let Some(w) = weak.upgrade() else { return };
        with(|p| p.map.zoom_by(f64::from(f), f64::from(x), f64::from(y)));
        show_map(&w);
    });
    let weak = w.as_weak();
    w.on_wx_map_tapped(move |x, y| {
        let Some(w) = weak.upgrade() else { return };
        if let Some((lat, lon)) = with(|p| p.map.tap(f64::from(x), f64::from(y))) {
            w.set_wx_pin_name("Dropped pin".into());
            w.set_wx_pin_line(map::pin_line(lat, lon).into());
            w.set_wx_pin_problem(SharedString::new());
        }
        show_map(&w);
    });
    let weak = w.as_weak();
    w.on_wx_map_add(move || {
        let Some(w) = weak.upgrade() else { return };
        match with(|p| p.map.pin).flatten() {
            Some((lat, lon)) => {
                w.set_wx_message(format!("Added {}", map::coords(lat, lon)).into());
                w.set_screen(12);
            }
            None => w.set_wx_pin_problem("Tap the map where you want it first".into()),
        }
    });
    let weak = w.as_weak();
    w.on_wx_shell(move |what| {
        let Some(w) = weak.upgrade() else { return };
        shell(&w, what.as_str());
    });
}

fn say(weak: Weak<SampleWindow>, words: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(w) = weak.upgrade() {
            w.set_wx_message(words.into());
        }
    });
}

fn shell(w: &SampleWindow, what: &str) {
    use plenty_shell::{location, notify, widget};
    let Some(phone) = crate::system::phone() else {
        w.set_wx_message("The phone's system isn't reachable here".into());
        return;
    };
    match what {
        "location" => {
            if !location::allowed(phone) {
                let _ = plenty_shell::permission::ask(phone, &[location::PERMISSION]);
                w.set_wx_message("Allow rough location, then tap again".into());
                return;
            }
            w.set_wx_message("Step 1 of 2: Finding where you are…".into());
            let weak = w.as_weak();
            // off the screen's thread: asking every source waits for the first answer
            std::thread::spawn(move || {
                let words = match location::find(phone) {
                    Ok(p) => format!(
                        "Found {} (within {} m)",
                        map::coords(p.lat, p.lon),
                        p.accuracy_m.round()
                    ),
                    Err(e) => e.words().to_string(),
                };
                say(weak, words);
            });
        }
        "dnd" => {
            let ch = notify::through_dnd("sample_emergency", "Sample emergencies");
            let _ = notify::make_channel(phone, &ch);
            if notify::policy_access(phone) {
                let note = notify::Note {
                    id: 7201,
                    channel: "sample_emergency".into(),
                    title: "Sample emergency".into(),
                    text: "This one sounds through Do Not Disturb.".into(),
                    actions: Vec::new(),
                };
                let _ = notify::show_at(phone, &note, Some("radar"), &[("Open radar", "radar")]);
                w.set_wx_message("Shown on the channel that sounds through Do Not Disturb".into());
            } else {
                let _ = notify::open_policy_page(phone);
                w.set_wx_message(
                    "Turn on Do Not Disturb access for the sample, then tap again".into(),
                );
            }
        }
        "pin" => {
            let asked = widget::can_pin(phone)
                && widget::request_pin(phone, "org.plentysoftware.shell.PlentyWidget");
            w.set_wx_message(if asked {
                "The home screen asks where to put it".into()
            } else {
                "This home screen can't be asked: hold the home screen, then Widgets".into()
            });
        }
        "shared" => {
            let words = widget::opened_link(phone, "geo")
                .map(|l| format!("Opened with a geo: link ({} characters)", l.len()))
                .or_else(|| {
                    widget::opened_text(phone)
                        .map(|t| format!("Shared in: {}", t.chars().take(120).collect::<String>()))
                })
                .unwrap_or_else(|| {
                    "Nothing was shared in. Share a place from a map app to the sample.".into()
                });
            w.set_wx_message(words.into());
        }
        "notice" => {
            let note = notify::Note {
                id: 7202,
                channel: "sample".into(),
                title: "Rain soon at Bohle Plains".into(),
                text: "Rain is expected from about 3:40 pm.".into(),
                actions: Vec::new(),
            };
            let words =
                match notify::show_at(phone, &note, Some("radar"), &[("Open radar", "radar")]) {
                    Ok(()) => "Shown: Open radar opens the sample at \"radar\"".to_string(),
                    Err(e) => e,
                };
            w.set_wx_message(words.into());
        }
        _ => {}
    }
}
