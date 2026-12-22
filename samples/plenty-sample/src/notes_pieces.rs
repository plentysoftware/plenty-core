//! The sample's "Notes pieces" screen (Settings › Sample checks): Plenty Notes' Plenty Core pieces with a made-up
//! note: the note's top bar with no title (Find, Show formatted or Edit, ⋮), the text box that keeps its selection,
//! the formatting row's 13 tools acting on it, the formatted view (headings, lists, ticks, a table, a quote, code, a
//! link, a web picture that's never loaded), find with "3 of 7", and the grouped ⋮ menu with Print (the note as a
//! PDF through Android's print service) and Lock with a password (sealed and opened again with 0.20.4's format).

use std::sync::Mutex;

use plenty_ui::markdown::{self, Block, Marker, Tool};
use slint::{ComponentHandle, ModelRc, SharedString, StyledText, VecModel};

use crate::{GroupedItem, MdBlock, SampleWindow};

const NOTE: &str = "# Weekend\n\nPick up **bread** and _milk_, then ~~fuel~~ `code` and [the market](https://example.org).\n\n- [ ] Ring Sam\n- [x] Book the car\n- Shopping\n  1. eggs\n  2. tea\n\n> Leave by nine\n\n```\nnot *formatted*\n```\n\n---\n\n| Day | Plan |\n|---|---|\n| Sat | **Beach** |\n| Sun | Rest |\n\n![a picture from the web](https://example.org/tracker.png)\n";

static FOUND: Mutex<(Vec<(usize, usize)>, usize)> = Mutex::new((Vec::new(), 0));

fn styled(inline: &str) -> StyledText {
    StyledText::from_markdown(inline)
        .unwrap_or_else(|_| StyledText::from_plain_text(&markdown::unmark(inline)))
}

fn block(b: &Block) -> MdBlock {
    let mut m = MdBlock::default();
    match b {
        Block::Heading { level, inline } => {
            m.kind = 0;
            m.level = i32::from(*level);
            m.text = styled(inline);
            m.plain = markdown::unmark(inline).into();
        }
        Block::Paragraph { inline } => {
            m.kind = 1;
            m.text = styled(inline);
            m.plain = markdown::unmark(inline).into();
        }
        Block::Item {
            depth,
            marker,
            inline,
        } => {
            m.kind = 2;
            m.depth = i32::from(*depth);
            let ticked = matches!(marker, Marker::Check(true));
            m.marker = match marker {
                Marker::Bullet => "•".into(),
                Marker::Number(n) => format!("{n}.").into(),
                Marker::Check(_) => SharedString::new(),
            };
            m.checked = ticked;
            // a ticked item's words crossed out
            m.text = styled(&if ticked {
                format!("~~{inline}~~")
            } else {
                inline.clone()
            });
            m.plain = markdown::unmark(inline).into();
        }
        Block::Quote { inline } => {
            m.kind = 3;
            m.text = styled(inline);
            m.plain = markdown::unmark(inline).into();
        }
        Block::Code { text } => {
            m.kind = 4;
            m.plain = text.as_str().into();
        }
        Block::Rule => m.kind = 5,
        Block::Row { head, cells } => {
            m.kind = 6;
            m.head = *head;
            m.cells = ModelRc::new(VecModel::from(
                cells
                    .iter()
                    .map(|c| {
                        if *head {
                            styled(&format!("**{c}**"))
                        } else {
                            styled(c)
                        }
                    })
                    .collect::<Vec<_>>(),
            ));
        }
        Block::Picture { alt, .. } => {
            // no picture is in the sample's note folder, and a web one is never loaded
            m.kind = 7;
            m.alt = alt.as_str().into();
        }
    }
    m
}

fn menu() -> Vec<GroupedItem> {
    let item = |first: bool, title: &str, danger: bool| GroupedItem {
        group: SharedString::new(),
        first,
        title: title.into(),
        line: SharedString::new(),
        ticked: false,
        danger,
    };
    vec![
        item(true, "Details and word count", false),
        item(false, "Old versions", false),
        item(true, "Lock with a password", false),
        item(true, "Move to folder", false),
        item(false, "Share and where it's kept", false),
        item(false, "Save as template", false),
        item(true, "Send once", false),
        item(false, "Export", false),
        item(false, "Print", false),
        item(true, "Delete", true),
    ]
}

fn show_found(w: &SampleWindow) {
    let (spans, at) = FOUND.lock().map(|g| g.clone()).unwrap_or_default();
    w.set_nt_count(markdown::find_words(at, spans.len()).into());
    if let Some((s, e)) = spans.get(at) {
        w.set_nt_sel_start(*s as i32);
        w.set_nt_sel_end(*e as i32);
        w.set_nt_sel_serial(w.get_nt_sel_serial() + 1);
    }
}

fn print(w: &SampleWindow) {
    let text = w.get_nt_text().to_string();
    let doc = plenty_pdf::document::Doc {
        title: "Weekend".into(),
        blocks: markdown::pdf_blocks(&markdown::blocks(&text), &|_| None),
    };
    let message = match plenty_pdf::document::write(&doc) {
        Err(e) => e.words().to_string(),
        Ok(pdf) => match crate::system::phone() {
            None => format!(
                "Made a {}-page PDF ({} bytes); the phone's system isn't reachable here",
                plenty_pdf::page_count(&pdf).unwrap_or(0),
                pdf.len()
            ),
            Some(phone) => match plenty_shell::files::shared_file(phone, "Weekend.pdf") {
                None => "The PDF couldn't be kept for printing".into(),
                Some(path) => match std::fs::write(&path, &pdf) {
                    Err(_) => "The PDF couldn't be kept for printing".into(),
                    Ok(()) => match plenty_shell::print::print(phone, &path, "Weekend") {
                        Ok(()) => String::new(),
                        Err(e) => e,
                    },
                },
            },
        },
    };
    w.set_nt_message(message.into());
}

fn lock(w: &SampleWindow) {
    // the 600,000 rounds new locks take, sealed and opened again as 0.20.4 does
    let text = w.get_nt_text().to_string();
    let key = plenty_crypto::notelock::new_key("sample password");
    let notice = "🔒 This note is locked with a password in Plenty Notes. Open it in Plenty Notes to read it.";
    let message = match plenty_crypto::notelock::seal(&text, &key, notice) {
        Err(e) => e.to_string(),
        Ok(sealed) => match plenty_crypto::notelock::key_for(&sealed, "sample password")
            .and_then(|k| plenty_crypto::notelock::open(&sealed, &k))
        {
            Ok(back) if back == text => format!(
                "Locked ({} characters sealed) and opened again with its password",
                sealed.len()
            ),
            Ok(_) => "Opened, but it said something else".into(),
            Err(e) => e.to_string(),
        },
    };
    w.set_nt_message(message.into());
}

/// Opens the Notes pieces screen.
/// A tick box (`markdown::tick` counts only these).
fn is_box(b: &Block) -> bool {
    matches!(
        b,
        Block::Item {
            marker: Marker::Check(_),
            ..
        }
    )
}

fn show_blocks(w: &SampleWindow) {
    let blocks: Vec<MdBlock> = markdown::blocks(&w.get_nt_text())
        .iter()
        .map(block)
        .collect();
    w.set_nt_blocks(ModelRc::new(VecModel::from(blocks)));
}

/// A note shared to look at, shown read only under the formatted view: its boxes can't be ticked.
const SHARED: &str = "- [x] Tent\n- [ ] Torch\n";

pub fn open(w: &SampleWindow) {
    w.set_nt_text(NOTE.into());
    w.set_nt_tools(ModelRc::new(VecModel::from(
        Tool::ALL
            .iter()
            .map(|t| SharedString::from(t.words()))
            .collect::<Vec<_>>(),
    )));
    w.set_nt_items(ModelRc::new(VecModel::from(menu())));
    w.set_nt_formatted(false);
    w.set_nt_finding(false);
    w.set_nt_menu(false);
    w.set_nt_message(Default::default());
    w.set_nt_count(Default::default());
    w.set_screen(23);

    let weak = w.as_weak();
    w.on_nt_tool(move |i, anchor, cursor| {
        let Some(w) = weak.upgrade() else { return };
        let Some(tool) = usize::try_from(i).ok().and_then(|i| Tool::ALL.get(i)).copied() else { return };
        let text = w.get_nt_text().to_string();
        let (a, c) = (usize::try_from(anchor).unwrap_or(0), usize::try_from(cursor).unwrap_or(0));
        let e = match tool {
            Tool::Attach => {
                w.set_nt_message("Add a photo or file: the app's menu (Take a photo, Choose photos, Choose a file)".into());
                return;
            }
            Tool::Table => markdown::insert_block(&text, a.max(c), &markdown::table(3, 3, "Heading")),
            t => markdown::apply(t, &text, a, c, "link text"),
        };
        w.set_nt_text(e.text.into());
        w.set_nt_sel_start(e.start as i32);
        w.set_nt_sel_end(e.end as i32);
        w.set_nt_sel_serial(w.get_nt_sel_serial() + 1);
        w.set_nt_message(Default::default());
    });
    let weak = w.as_weak();
    w.on_nt_show(move |on| {
        let Some(w) = weak.upgrade() else { return };
        if on {
            show_blocks(&w);
            let shared: Vec<MdBlock> = markdown::blocks(SHARED).iter().map(block).collect();
            w.set_nt_read_blocks(ModelRc::new(VecModel::from(shared)));
        }
        w.set_nt_formatted(on);
    });
    // a box in the formatted view ticked or unticked, as Plenty Notes does: the note's own text changes
    // (`markdown::tick` counts boxes; the view counts blocks)
    let weak = w.as_weak();
    w.on_nt_tick(move |i| {
        let Some(w) = weak.upgrade() else { return };
        let text = w.get_nt_text().to_string();
        let Ok(i) = usize::try_from(i) else { return };
        let nth = markdown::blocks(&text)
            .iter()
            .take(i)
            .filter(|b| is_box(b))
            .count();
        w.set_nt_text(markdown::tick(&text, nth).into());
        show_blocks(&w);
    });
    let weak = w.as_weak();
    w.on_nt_find(move |q| {
        let Some(w) = weak.upgrade() else { return };
        let spans = markdown::find(&w.get_nt_text(), &q);
        if let Ok(mut g) = FOUND.lock() {
            *g = (spans, 0);
        }
        show_found(&w);
    });
    let weak = w.as_weak();
    w.on_nt_step(move |forward| {
        let Some(w) = weak.upgrade() else { return };
        if let Ok(mut g) = FOUND.lock() {
            g.1 = markdown::step(g.1, g.0.len(), forward);
        }
        show_found(&w);
    });
    let weak = w.as_weak();
    w.on_nt_picked(move |i| {
        let Some(w) = weak.upgrade() else { return };
        match i {
            0 => {
                let n = plenty_ui::markdown::blocks(&w.get_nt_text()).len();
                w.set_nt_message(format!("Details: {n} blocks").into());
            }
            2 => lock(&w),
            8 => print(&w),
            _ => w.set_nt_message(format!("Picked menu row {}", i + 1).into()),
        }
    });
    let weak = w.as_weak();
    w.on_nt_link(move |url| {
        let Some(w) = weak.upgrade() else { return };
        let r = match crate::system::phone() {
            Some(phone) => plenty_shell::files::open_link(phone, &url),
            None => Err("The phone's system isn't reachable here".into()),
        };
        w.set_nt_message(r.err().unwrap_or_default().into());
    });
}
