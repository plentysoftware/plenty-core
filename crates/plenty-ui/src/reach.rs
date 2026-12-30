//! Widgets, tiles and shortcuts (Plenty Core 0.35.2; C6 and N2, the redesign's pages 22 and 66): the page in
//! Settings › Make it yours that lists every way to reach the app without opening it. Each widget opens its own
//! settings page (`WidgetSettings`, [`crate::widget_look`]); each Quick Settings tile says whether it's added and how
//! to add it; the long-press shortcuts are listed with the app's own switches for them.
//!
//! On Android 13 and later a tap on a tile that isn't added asks Android to add it, after the app's own plain
//! question ([`add_question`]); before that, the row says how to add it from Quick Settings' edit button.
//!
//! ```
//! use plenty_ui::reach::{page, Tile, Widget, ADD_TILE};
//! use plenty_ui::settings::Row;
//! let tiles = [Tile { id: "tile_dial_pad", name: "Dial pad".into(), what: "Opens the dial pad".into(), added: true }];
//! let widgets = [Widget { id: "widget_favourites", name: "Favourites".into(), size: "4 × 1".into() }];
//! let p = page("Talk", &widgets, &tiles, &["Dial pad".into(), "New text".into()], Vec::new(), true);
//! assert_eq!(p.title, "Widgets, tiles and shortcuts");
//! assert_eq!(p.description, "Ways to reach Talk without opening it");
//! assert_eq!(p.sections.len(), 3);
//! assert!(ADD_TILE < 34);
//! ```

use crate::settings::{Page, Row, Section};
use crate::words::{fill, word};

/// The page's id.
pub const PAGE: &str = "plenty_reach";

/// The first Android (API level) that lets an app ask to add its tile: Android 13.
pub const ADD_TILE: i32 = 33;

/// One Quick Settings tile the app offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    /// What a tap on its row does (the app's id; tiles' ids start `tile_`).
    pub id: &'static str,
    /// Its name ("Dial pad").
    pub name: String,
    /// What it does, for the question before adding it ("You can open the dial pad from anywhere").
    pub what: String,
    /// Whether it's in Quick Settings now.
    pub added: bool,
}

/// One home-screen widget the app offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    /// What a tap on its row does: open its settings page (the app's id; widgets' ids start `widget_`).
    pub id: &'static str,
    /// Its name ("Favourites").
    pub name: String,
    /// Its size ("4 × 1").
    pub size: String,
}

/// Whether this phone lets the app ask to add a tile (Android 13 and later).
pub fn can_ask(sdk: i32) -> bool {
    sdk >= ADD_TILE
}

/// Make it yours' row that opens the page.
pub fn row(app: &str) -> Row {
    Row::Page {
        title: word("plenty_core_reach").to_string(),
        icon: "tile",
        page: PAGE.into(),
        summary: Some(fill("plenty_core_reach_desc", &[app])),
    }
}

/// The page: widgets, Quick Settings tiles, then the long-press shortcuts (`shortcuts`, their names in the order
/// Android shows them) and the app's own rows for them (`shortcut_rows`: Talk's "Show people I text most"). `asks`
/// is [`can_ask`] for this phone. A kind the app has none of is left out.
pub fn page(
    app: &str,
    widgets: &[Widget],
    tiles: &[Tile],
    shortcuts: &[String],
    shortcut_rows: Vec<Row>,
    asks: bool,
) -> Page {
    let mut sections = Vec::new();
    if !widgets.is_empty() {
        sections.push(Section {
            label: Some(word("plenty_core_widgets").to_string()),
            rows: widgets
                .iter()
                .map(|w| {
                    Row::Action {
                        title: w.name.clone(),
                        info: None,
                        id: w.id,
                        value: Some(w.size.clone()),
                        danger: false,
                        icon: None,
                    }
                    .lined(word("plenty_core_reach_widget_line"))
                })
                .collect(),
        });
    }
    if !tiles.is_empty() {
        sections.push(Section {
            label: Some(word("plenty_core_reach_tiles").to_string()),
            rows: tiles.iter().map(|t| tile_row(t, asks)).collect(),
        });
    }
    if !shortcuts.is_empty() || !shortcut_rows.is_empty() {
        let mut rows = Vec::new();
        if !shortcuts.is_empty() {
            rows.push(Row::Note {
                text: fill(
                    "plenty_core_reach_shortcuts_note",
                    &[app, &crate::days::and_list(shortcuts)],
                ),
            });
        }
        rows.extend(shortcut_rows);
        sections.push(Section {
            label: Some(word("plenty_core_reach_shortcuts").to_string()),
            rows,
        });
    }
    Page {
        id: PAGE.into(),
        title: word("plenty_core_reach").to_string(),
        description: fill("plenty_core_reach_desc", &[app]),
        sections,
    }
}

/// One tile's row: its name, how to add it (or that a tap adds it), and Added or Not added.
pub fn tile_row(t: &Tile, asks: bool) -> Row {
    let line = if t.added {
        word("plenty_core_reach_tile_added_line")
    } else if asks {
        word("plenty_core_reach_tile_tap")
    } else {
        word("plenty_core_reach_tile_how")
    };
    Row::Action {
        title: t.name.clone(),
        info: Some(word("plenty_core_reach_tile_how").to_string()),
        id: t.id,
        value: Some(
            word(if t.added {
                "plenty_core_reach_added"
            } else {
                "plenty_core_reach_not_added"
            })
            .to_string(),
        ),
        danger: false,
        icon: None,
    }
    .lined(line)
}

/// What a tap on a tile's row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tapped {
    /// Ask first with [`add_question`], then ask Android to add it.
    Ask,
    /// Say how to add it (older Android, or Android said no): the words.
    Explain(String),
    /// It's added already: say so.
    Added(String),
}

/// What tapping tile `t` does on a phone where [`can_ask`] is `asks`.
pub fn tapped(t: &Tile, asks: bool) -> Tapped {
    if t.added {
        Tapped::Added(fill("plenty_core_reach_already", &[&t.name]))
    } else if asks {
        Tapped::Ask
    } else {
        Tapped::Explain(fill("plenty_core_reach_explain", &[&t.name]))
    }
}

/// The plain question before Android's own add-tile prompt (page 22: "Add the New text tile?"): the title, the
/// words and the button. Cancel is the other button.
pub fn add_question(t: &Tile) -> (String, String, String) {
    (
        fill("plenty_core_reach_add_title", &[&t.name]),
        fill("plenty_core_reach_add_body", &[&t.what]),
        word("plenty_core_reach_add_ok").to_string(),
    )
}

/// What the page says after Android answered: added, or not (with how to add it later).
pub fn after_asking(t: &Tile, added: bool) -> String {
    if added {
        fill("plenty_core_reach_now_added", &[&t.name])
    } else {
        fill("plenty_core_reach_explain", &[&t.name])
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    fn tile(added: bool) -> Tile {
        Tile {
            id: "tile_new_text",
            name: "New text".into(),
            what: "You can start a text from anywhere.".into(),
            added,
        }
    }

    #[test]
    fn the_page_lists_each_kind() {
        let widgets = [Widget {
            id: "widget_favourites",
            name: "Favourites".into(),
            size: "4 × 1".into(),
        }];
        let toggle = Row::Toggle {
            title: "Show people I text most".into(),
            info: None,
            key: "talk_shortcut_people",
            on: true,
            summary: Some("On by default".into()),
        };
        let p = page(
            "Talk",
            &widgets,
            &[tile(true), tile(false)],
            &["Dial pad".into(), "New text".into(), "My card".into()],
            vec![toggle],
            true,
        );
        assert_eq!(p.id, PAGE);
        let labels: Vec<String> = p
            .sections
            .iter()
            .map(|s| s.label.clone().unwrap())
            .collect();
        assert_eq!(
            labels,
            ["Widgets", "Quick Settings tiles", "Long-press shortcuts"]
        );
        match &p.sections[2].rows[0] {
            Row::Note { text } => assert_eq!(
                text,
                "Hold Talk's icon on the home screen for Dial pad, New text and My card. Each can be dragged onto the home screen."
            ),
            r => panic!("a note, not {r:?}"),
        }
        assert_eq!(p.sections[2].rows.len(), 2);
        // only what the app has
        let none = page("Clock", &[], &[tile(false)], &[], Vec::new(), false);
        assert_eq!(none.sections.len(), 1);
        assert_eq!(none.description, "Ways to reach Clock without opening it");
    }

    #[test]
    fn a_tile_says_how_to_add_it() {
        let line = |r: &Row| match r {
            Row::Lined { line, .. } => line.clone(),
            r => panic!("a lined row, not {r:?}"),
        };
        let value = |r: &Row| match r.base() {
            Row::Action { value, .. } => value.clone().unwrap(),
            r => panic!("an action, not {r:?}"),
        };
        assert_eq!(value(&tile_row(&tile(true), true)), "Added");
        assert_eq!(value(&tile_row(&tile(false), true)), "Not added");
        assert_eq!(line(&tile_row(&tile(false), true)), "Tap to add it");
        assert_eq!(
            line(&tile_row(&tile(false), false)),
            "Add it from Quick Settings' edit button"
        );
        assert_eq!(tapped(&tile(false), true), Tapped::Ask);
        assert!(matches!(tapped(&tile(false), false), Tapped::Explain(_)));
        assert_eq!(
            tapped(&tile(true), true),
            Tapped::Added("New text is in your Quick Settings.".into())
        );
        let (title, body, ok) = add_question(&tile(false));
        assert_eq!(title, "Add the New text tile?");
        assert_eq!(
            body,
            "It goes in your Quick Settings. You can start a text from anywhere."
        );
        assert_eq!(ok, "Add tile");
        assert_eq!(
            after_asking(&tile(false), true),
            "Added New text to your Quick Settings."
        );
        assert!(can_ask(33) && !can_ask(32));
    }

    #[test]
    fn the_row_in_make_it_yours() {
        match row("Talk") {
            Row::Page {
                title,
                page,
                summary,
                ..
            } => {
                assert_eq!(title, "Widgets, tiles and shortcuts");
                assert_eq!(page, PAGE);
                assert_eq!(summary.unwrap(), "Ways to reach Talk without opening it");
            }
            r => panic!("a page row, not {r:?}"),
        }
    }
}
