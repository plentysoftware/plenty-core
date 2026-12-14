//! The sample's "Warranty pieces" screen (Settings › Sample checks): Plenty Warranty's Plenty Core pieces, shared
//! with Plenty Budget, on a chooser screen: the receipt scanner from the camera or from a photo already on the phone
//! (edges, dragging a corner, Turn, Whole photo, Add a page, Take again, Keep this receipt into a PDF), the viewer
//! with a photo, a PDF's pages and a file it can't show, receipt tiles, a list on paper, and a file kept by hash with
//! its thumbnail. What was made shows on the screen only (sizes and counts in the log).

use std::sync::Mutex;

use plenty_shell::files::{self, Pick};
use plenty_shell::pdf;
use plenty_ui::picture::{self, Picture, Read};
use plenty_ui::receipts;
use plenty_ui::scan::{self, Quad, Settings};
use plenty_ui::settings::{make, Page, Row};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel, Weak};

use crate::{ReceiptTileData, SampleWindow};

/// The scan in hand: the photo being fitted, its corners, whether edges were found, and the pages kept so far.
struct Scanning {
    photo: Picture,
    quad: Quad,
    found: bool,
    pages: Vec<Picture>,
}

static SCAN: Mutex<Option<Scanning>> = Mutex::new(None);

fn page() -> Page {
    make::page(
        "sample_warranty",
        "Warranty pieces",
        "",
        vec![
            make::section(
                Some("The scanner"),
                vec![
                    make::chooser_row(
                        "Scan a receipt",
                        "The phone's camera app, then the edges found in Rust",
                        "scan",
                        "wr_scan",
                    ),
                    make::chooser_row(
                        "Scan a photo on the phone",
                        "Choose a photo, then the same steps",
                        "camera",
                        "wr_scan_photo",
                    ),
                ],
            ),
            make::section(
                Some("Seeing receipts"),
                vec![
                    make::chooser_row(
                        "View a photo",
                        "Pinch, double-tap and drag",
                        "camera",
                        "wr_view_photo",
                    ),
                    make::chooser_row(
                        "View a PDF",
                        "Its pages one under another",
                        "file",
                        "wr_view_pdf",
                    ),
                    make::chooser_row(
                        "View a file it can't show",
                        "A card with Open in another app",
                        "file",
                        "wr_view_other",
                    ),
                    make::chooser_row(
                        "Receipt tiles",
                        "Shop, date and price, two across",
                        "data",
                        "wr_tiles",
                    ),
                ],
            ),
            make::section(
                Some("Files"),
                vec![
                    make::chooser_row(
                        "A list on paper",
                        "An A4 PDF made in Rust, shared",
                        "import",
                        "wr_paper",
                    ),
                    make::chooser_row(
                        "Keep a file by its hash",
                        "Choose any file: kept once, with a thumbnail",
                        "backup",
                        "wr_keep",
                    ),
                ],
            ),
        ],
    )
}

fn image_of(p: &Picture) -> Image {
    let px = p.to_rgba();
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &px, p.width, p.height,
    ))
}

fn say(weak: Weak<SampleWindow>, words: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(w) = weak.upgrade() {
            w.set_wr_message(words.into());
        }
    });
}

/// Shows the scan in hand on the scanner screen.
fn show_scan(w: &SampleWindow) {
    let guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = guard.as_ref() else { return };
    w.set_wr_photo(image_of(&s.photo));
    w.set_wr_photo_width(s.photo.width as f32);
    w.set_wr_photo_height(s.photo.height as f32);
    let c: Vec<f32> = s.quad.corners.iter().flat_map(|(x, y)| [*x, *y]).collect();
    w.set_wr_corners(ModelRc::new(VecModel::from(c)));
    let n = s.pages.len() + 1;
    w.set_wr_scan_line(scan::title_line(n, n, s.found).into());
    w.set_wr_busy(false);
    w.set_screen(17);
}

/// A photo in hand: made a phone-screen size to fit the corners on, edges looked for.
fn start(weak: Weak<SampleWindow>, bytes: Vec<u8>, keep_pages: bool) {
    std::thread::spawn(move || {
        let photo = match picture::decode(
            &bytes,
            &Read {
                max_side: 2400,
                upright: true,
            },
        ) {
            Ok(p) => p,
            Err(e) => {
                say(weak, e.words().into());
                return;
            }
        };
        let found = scan::find_edges(&photo);
        let quad = found.unwrap_or_else(|| Quad::whole(photo.width, photo.height));
        {
            let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
            let pages = if keep_pages {
                guard.take().map(|s| s.pages).unwrap_or_default()
            } else {
                Vec::new()
            };
            *guard = Some(Scanning {
                photo,
                quad,
                found: found.is_some(),
                pages,
            });
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = weak.upgrade() {
                show_scan(&w);
            }
        });
    });
}

fn take_photo(w: &SampleWindow, keep_pages: bool) {
    let Some(phone) = crate::system::phone() else {
        w.set_wr_message("The phone's system isn't reachable here".into());
        return;
    };
    let weak = w.as_weak();
    let r = files::pick(phone, &Pick::Photo, move |a| {
        let Some(path) = a else { return };
        let bytes = std::fs::read(&path);
        let _ = std::fs::remove_file(&path);
        match bytes {
            Ok(b) => start(weak, b, keep_pages),
            Err(_) => say(weak, "That photo couldn't be read".into()),
        }
    });
    if let Err(e) = r {
        w.set_wr_message(e.into());
    }
}

/// Opens the screen.
pub fn open(w: &SampleWindow) {
    w.set_wr_sections(crate::settings_sections(&page()));
    w.set_wr_message(Default::default());
    w.set_screen(16);
    let weak = w.as_weak();
    w.on_wr_tapped(move |s, r| {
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
    w.on_wr_back(move || {
        if let Some(w) = weak.upgrade() {
            w.set_screen(1);
        }
    });
    let weak = w.as_weak();
    w.on_wr_corner(move |i, x, y| {
        let Some(w) = weak.upgrade() else { return };
        {
            let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = guard.as_mut() else { return };
            s.quad = s
                .quad
                .moved(i.max(0) as usize, (x, y), s.photo.width, s.photo.height);
            let c: Vec<f32> = s.quad.corners.iter().flat_map(|(x, y)| [*x, *y]).collect();
            w.set_wr_corners(ModelRc::new(VecModel::from(c)));
        }
    });
    let weak = w.as_weak();
    w.on_wr_turn(move || {
        let Some(w) = weak.upgrade() else { return };
        {
            let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = guard.as_mut() else { return };
            s.quad = s.quad.turned(s.photo.height);
            s.photo = scan::turn(&s.photo);
        }
        show_scan(&w);
    });
    let weak = w.as_weak();
    w.on_wr_whole(move || {
        let Some(w) = weak.upgrade() else { return };
        {
            let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = guard.as_mut() else { return };
            s.quad = Quad::whole(s.photo.width, s.photo.height);
        }
        show_scan(&w);
    });
    let weak = w.as_weak();
    w.on_wr_again(move || {
        if let Some(w) = weak.upgrade() {
            take_photo(&w, true);
        }
    });
    let weak = w.as_weak();
    w.on_wr_add_page(move || {
        let Some(w) = weak.upgrade() else { return };
        {
            let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = guard.as_mut() {
                let page = scan::clean(&scan::straighten(&s.photo, &s.quad, 0), false);
                s.pages.push(page);
            }
        }
        take_photo(&w, true);
    });
    let weak = w.as_weak();
    w.on_wr_keep(move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_wr_busy(true);
        let weak = w.as_weak();
        std::thread::spawn(move || {
            let taken = SCAN.lock().unwrap_or_else(|e| e.into_inner()).take();
            let Some(s) = taken else { return };
            let mut pages = s.pages;
            pages.push(scan::clean(&scan::straighten(&s.photo, &s.quad, 0), false));
            let words =
                match scan::finish(&pages, &Settings::warranty(true, true), "Receipt sample") {
                    Ok(made) => made
                        .iter()
                        .map(|m| format!("{} ({}, {} KB)", m.name, m.mime, m.bytes.len() / 1024))
                        .collect::<Vec<_>>()
                        .join("; "),
                    Err(e) => e,
                };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = weak.upgrade() {
                    w.set_wr_busy(false);
                    w.set_screen(16);
                    w.set_wr_message(words.into());
                }
            });
        });
    });
    let weak = w.as_weak();
    w.on_wr_width(move |width| {
        if let Some(w) = weak.upgrade() {
            w.set_wr_across(receipts::across(width) as i32);
        }
    });
    let weak = w.as_weak();
    w.on_wr_tile(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_wr_message(format!("Tile {} tapped", i + 1).into());
            w.set_screen(16);
        }
    });
}

/// A store of the sample's own for trying files by hash, in the app's cache (beside the shared folder).
fn store_here(phone: &plenty_shell::phone::Phone) -> Option<plenty_store::Store> {
    let shared = files::shared_file(phone, "probe")?;
    let dir = shared.parent()?.parent()?.join("warranty-pieces");
    plenty_store::Store::open(&dir).ok()
}

fn sample_tiles() -> Vec<ReceiptTileData> {
    let file = Image::load_from_svg_data(plenty_ui::icons::svg("file").unwrap_or_default())
        .unwrap_or_default();
    [
        (
            "Washing machine",
            "The Good Guys · 24 Dec 2025 · $1,149.00",
            "Receipt",
        ),
        (
            "Cordless drill kit",
            "Claim · RY-55821 · 19 Nov 2026",
            "Document",
        ),
        ("Bunnings", "1 Dec 2026 · $89.00", "Receipt"),
        ("Laptop", "JB Hi-Fi · 3 Feb 2026 · $1,999.00", "Manual"),
    ]
    .into_iter()
    .map(|(t, l, b)| {
        let tile = receipts::Tile::new(t, l, b, &format!("{b}, {t}, {l}"), "application/pdf");
        ReceiptTileData {
            title: tile.title.into(),
            line: tile.line.into(),
            badge: tile.badge.into(),
            spoken: tile.spoken.into(),
            thumb: Image::default(),
            has_thumb: false,
            icon: file.clone(),
            selected: false,
        }
    })
    .collect()
}

fn tried(w: &SampleWindow, id: &str) {
    let Some(phone) = crate::system::phone() else {
        w.set_wr_message("The phone's system isn't reachable here".into());
        return;
    };
    let weak = w.as_weak();
    match id {
        "wr_scan" => take_photo(w, false),
        "wr_scan_photo" => {
            let r = files::pick(phone, &Pick::Open("image/*".into()), move |a| {
                let Some(address) = a else { return };
                match files::read(phone, &address) {
                    Ok(b) => start(weak, b, false),
                    Err(e) => say(weak, e),
                }
            });
            if let Err(e) = r {
                w.set_wr_message(e.into());
            }
        }
        "wr_view_photo" => {
            let r = files::pick(phone, &Pick::Open("image/*".into()), move |a| {
                let Some(address) = a else { return };
                std::thread::spawn(move || {
                    let read = files::read(phone, &address).and_then(|b| {
                        picture::decode(
                            &b,
                            &Read {
                                max_side: 2400,
                                upright: true,
                            },
                        )
                        .map_err(|e| e.words().to_string())
                    });
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(w) = weak.upgrade() else { return };
                        match read {
                            Ok(p) => {
                                w.set_wr_photo(image_of(&p));
                                w.set_wr_aspect(p.height as f32 / p.width.max(1) as f32);
                                w.set_wr_shows(0);
                                w.set_screen(18);
                            }
                            Err(e) => w.set_wr_message(e.into()),
                        }
                    });
                });
            });
            if let Err(e) = r {
                w.set_wr_message(e.into());
            }
        }
        "wr_view_pdf" => {
            let r = files::pick(phone, &Pick::Open("application/pdf".into()), move |a| {
                let Some(address) = a else { return };
                std::thread::spawn(move || {
                    let drawn: Result<Vec<pdf::Picture>, String> = pdf::sizes(phone, &address)
                        .map_err(|e| e.words().to_string())
                        .and_then(|sizes| {
                            (0..sizes.len().min(10))
                                .map(|i| {
                                    pdf::page(phone, &address, i, 1000)
                                        .map_err(|e| e.words().to_string())
                                })
                                .collect()
                        });
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(w) = weak.upgrade() else { return };
                        match drawn {
                            Ok(pages) => {
                                let pics: Vec<Picture> = pages
                                    .into_iter()
                                    .filter_map(|p| Picture::from_argb(p.width, p.height, p.pixels))
                                    .collect();
                                let aspects: Vec<f32> = pics
                                    .iter()
                                    .map(|p| p.height as f32 / p.width.max(1) as f32)
                                    .collect();
                                let images: Vec<Image> = pics.iter().map(image_of).collect();
                                w.set_wr_page_line(receipts::pdf_line(1, images.len()).into());
                                w.set_wr_pages(ModelRc::new(VecModel::from(images)));
                                w.set_wr_page_aspects(ModelRc::new(VecModel::from(aspects)));
                                w.set_wr_shows(1);
                                w.set_screen(18);
                            }
                            Err(e) => w.set_wr_message(e.into()),
                        }
                    });
                });
            });
            if let Err(e) = r {
                w.set_wr_message(e.into());
            }
        }
        "wr_view_other" => {
            w.set_wr_shows(2);
            w.set_screen(18);
        }
        "wr_tiles" => {
            w.set_wr_tiles(ModelRc::new(VecModel::from(sample_tiles())));
            w.set_screen(19);
        }
        "wr_paper" => {
            let table = plenty_pdf::Table {
                title: "Warranties".into(),
                subtitle: "Made by the Plenty sample · 2 warranties".into(),
                columns: vec![40.0, 230.0, 305.0, 405.0, 485.0],
                heads: ["What", "Bought", "From", "Ends", "Price"]
                    .map(String::from)
                    .to_vec(),
                rows: vec![
                    plenty_pdf::Row {
                        cells: [
                            "Washing machine",
                            "24 Dec 2025",
                            "The Good Guys",
                            "24 Dec 2026",
                            "$1,149.00",
                        ]
                        .map(String::from)
                        .to_vec(),
                        extra: "LG WV9 · Serial SN-1".into(),
                    },
                    plenty_pdf::Row {
                        cells: ["Cast iron pan", "1 Jun 2024", "", "For life", "$89.50"]
                            .map(String::from)
                            .to_vec(),
                        extra: String::new(),
                    },
                ],
            };
            let bytes = plenty_pdf::table(&table);
            let words = match files::shared_file(phone, "Plenty sample list.pdf") {
                Some(path) => match std::fs::write(&path, &bytes) {
                    Ok(()) => files::share_file(phone, &path, "application/pdf", "Share")
                        .err()
                        .unwrap_or_else(|| format!("A {} KB PDF, shared", bytes.len() / 1024)),
                    Err(_) => "The PDF couldn't be written".into(),
                },
                None => "The PDF couldn't be written".into(),
            };
            w.set_wr_message(words.into());
        }
        "wr_keep" => {
            let r = files::pick(phone, &Pick::Open("*/*".into()), move |a| {
                let Some(address) = a else { return };
                std::thread::spawn(move || {
                    let words = match (store_here(phone), files::read(phone, &address)) {
                        (Some(store), Ok(bytes)) => match store
                            .keep_file(&mut &bytes[..], 50 * 1024 * 1024)
                        {
                            Ok((hash, size)) => {
                                let thumb = receipts::photo_thumbnail(&bytes, receipts::THUMB_SIDE);
                                if let Some(t) = &thumb {
                                    let _ = store.keep_thumb(&hash, receipts::THUMB_SIDE, t);
                                }
                                phone.log(&format!(
                                    "warranty pieces: kept {size} bytes, thumbnail {}",
                                    thumb.is_some()
                                ));
                                format!(
                                    "Kept {} bytes as {}…; thumbnail {}",
                                    size,
                                    hash.as_str().chars().take(10).collect::<String>(),
                                    if thumb.is_some() {
                                        "made"
                                    } else {
                                        "not made (not a photo)"
                                    }
                                )
                            }
                            Err(e) => e.to_string(),
                        },
                        (None, _) => "The sample's store isn't open".into(),
                        (_, Err(e)) => e,
                    };
                    say(weak, words);
                });
            });
            if let Err(e) = r {
                w.set_wr_message(e.into());
            }
        }
        _ => {}
    }
}
