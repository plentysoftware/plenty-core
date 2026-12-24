//! Choose what to export or import (Plenty Core 0.34.6; Declan, 24 Dec 2026, now the spec): the page lists the kinds
//! (Contacts, Messages, Calls, and Settings and Plenty Connect details where the app has them), each with a tick.
//! Tapping a kind opens it to leave out single items: one contact, one conversation, some of the calls. Ticking or
//! opening a kind ticks all of its items, and the person unticks what they don't want. Choose what to import works the
//! same way, over what the file holds.
//!
//! The app gives a [`Source`]: its kinds, and each kind's items a page at a time ([`PAGE`] rows), so a phone with
//! twenty thousand calls makes only the rows on screen. [`Lists`] is a ready-made one over lists already in memory.
//! A [`Choice`] keeps, for each kind, all of it, none of it, all but some ids, or only some ids, so the default (all)
//! costs nothing however many items there are. [`Chooser`] is the page's state; [`crate::choose_glue!`] draws it
//! with the app's window (`PlentyChooseHost`, which the app's `.slint` exports beside `PlentyAskHost`).
//!
//! ```
//! use plenty_ui::choose::{Choice, Item, Kind, Lists, Ticked};
//! let source = Lists::new()
//!     .kind(Kind::new("contacts", "Contacts", "people"), vec![Item::new("a", "Alice"), Item::new("b", "Bob")])
//!     .kind(Kind::settings(), vec![]);
//! let mut choice = Choice::new(&plenty_ui::choose::Source::kinds(&source));
//! assert!(choice.is_everything());
//! choice.tick_item("contacts", "b");
//! assert!(choice.includes("contacts", "a") && !choice.includes("contacts", "b"));
//! assert_eq!(choice.ticked("contacts", 2), Ticked::Part);
//! assert_eq!(Choice::from_json(&choice.to_json()), choice);
//! ```

use std::collections::{BTreeMap, BTreeSet};

use crate::words::{fill, word};

/// The settings' kind id (colours, layout and every option), as Your data's export has always offered.
pub const SETTINGS: &str = "settings";
/// The Plenty Connect details' kind id (which server, what syncs).
pub const CONNECT: &str = "connect";
/// How many items the page asks the app for at once.
pub const PAGE: usize = 100;
/// How many pages of items the page keeps; older ones are asked for again if scrolled back to.
pub const PAGES_KEPT: usize = 10;

/// One kind on the page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kind {
    /// Its id, the key in the [`Choice`].
    pub id: String,
    /// Its name ("Contacts").
    pub title: String,
    /// The line under the name for a kind without items ("Colours, layout and every option"); a kind with items
    /// shows how many are ticked instead.
    pub line: String,
    /// Its icon's name (one of Core's icons; "" for none).
    pub icon: String,
    /// How many items it has (0 for a kind without items).
    pub count: usize,
    /// It opens into its single items.
    pub items: bool,
    /// Ticked when the page opens (true unless the app says otherwise).
    pub ticked: bool,
}

impl Kind {
    /// A kind with items; its count comes from the [`Source`] (or [`Kind::count`]).
    pub fn new(id: &str, title: &str, icon: &str) -> Kind {
        Kind {
            id: id.into(),
            title: title.into(),
            line: String::new(),
            icon: icon.into(),
            count: 0,
            items: true,
            ticked: true,
        }
    }

    /// How many items it has.
    pub fn count(mut self, count: usize) -> Kind {
        self.count = count;
        self
    }

    /// The line under its name.
    pub fn line(mut self, line: &str) -> Kind {
        self.line = line.into();
        self
    }

    /// A kind that goes in whole: it has no items to open.
    pub fn whole(mut self) -> Kind {
        self.items = false;
        self
    }

    /// A kind with single items and none of them: shown as "None to choose", never ticked or opened.
    pub fn is_empty(&self) -> bool {
        self.items && self.count == 0
    }

    /// Not ticked when the page opens.
    pub fn unticked(mut self) -> Kind {
        self.ticked = false;
        self
    }

    /// The settings, whole, in Core's words.
    pub fn settings() -> Kind {
        Kind::new(SETTINGS, word("plenty_core_choose_settings"), "gear")
            .line(word("plenty_core_choose_settings_line"))
            .whole()
    }

    /// The Plenty Connect details, whole, in Core's words.
    pub fn connect() -> Kind {
        Kind::new(
            CONNECT,
            word("plenty_core_choose_connect"),
            "plenty-connect",
        )
        .line(word("plenty_core_choose_connect_line"))
        .whole()
    }
}

/// One item inside a kind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    /// Its id, the same every time the app lists it (a contact's lookup key, a conversation's thread, a call's id).
    pub id: String,
    /// Its name ("Alice Example", "Mum and Dad").
    pub title: String,
    /// The line under it ("" for none).
    pub line: String,
    /// Its group's label ("December", "A"): a new group gets a label above its first item. "" for none.
    pub group: String,
}

impl Item {
    /// An item with its id and name.
    pub fn new(id: &str, title: &str) -> Item {
        Item {
            id: id.into(),
            title: title.into(),
            ..Item::default()
        }
    }

    /// The line under it.
    pub fn line(mut self, line: &str) -> Item {
        self.line = line.into();
        self
    }

    /// Its group's label.
    pub fn group(mut self, group: &str) -> Item {
        self.group = group.into();
        self
    }

    /// Whether a search finds it: every word of the search in its name or line, case left aside.
    pub fn matches(&self, search: &str) -> bool {
        let both = format!("{} {}", self.title, self.line).to_lowercase();
        search
            .to_lowercase()
            .split_whitespace()
            .all(|w| both.contains(w))
    }
}

/// What the page shows: the app's kinds and their items, for an export from its stores or an import from a file.
pub trait Source {
    /// The kinds, in the order shown.
    fn kinds(&self) -> Vec<Kind>;
    /// How many items of a kind a search finds ("" for all of them).
    fn count(&self, kind: &str, search: &str) -> usize;
    /// Up to `n` of those items, from the `from`th, in the order shown.
    fn items(&self, kind: &str, search: &str, from: usize, n: usize) -> Vec<Item>;
}

/// A [`Source`] over lists already in memory (an opened file's, or a few hundred rows read at once).
#[derive(Debug, Clone, Default)]
pub struct Lists {
    kinds: Vec<Kind>,
    items: BTreeMap<String, Vec<Item>>,
}

impl Lists {
    /// No kinds yet.
    pub fn new() -> Lists {
        Lists::default()
    }

    /// Adds a kind with its items (its count is theirs, unless it goes in whole).
    pub fn kind(mut self, mut kind: Kind, items: Vec<Item>) -> Lists {
        if kind.items {
            kind.count = items.len();
        }
        self.items.insert(kind.id.clone(), items);
        self.kinds.push(kind);
        self
    }
}

impl Source for Lists {
    fn kinds(&self) -> Vec<Kind> {
        self.kinds.clone()
    }

    fn count(&self, kind: &str, search: &str) -> usize {
        self.items
            .get(kind)
            .map_or(0, |all| all.iter().filter(|i| i.matches(search)).count())
    }

    fn items(&self, kind: &str, search: &str, from: usize, n: usize) -> Vec<Item> {
        self.items.get(kind).map_or_else(Vec::new, |all| {
            all.iter()
                .filter(|i| i.matches(search))
                .skip(from)
                .take(n)
                .cloned()
                .collect()
        })
    }
}

/// What is chosen of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// All of it (the default), new items included.
    All,
    /// None of it.
    Nothing,
    /// All but these ids.
    AllBut(BTreeSet<String>),
    /// Only these ids.
    Only(BTreeSet<String>),
}

/// How a kind's tick shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticked {
    /// Nothing of it.
    Nothing,
    /// Some of it.
    Part,
    /// All of it.
    All,
}

impl Ticked {
    /// As `PlentyChooseKind.ticked` takes it: 0, 1 or 2.
    pub fn number(self) -> i32 {
        match self {
            Ticked::Nothing => 0,
            Ticked::Part => 1,
            Ticked::All => 2,
        }
    }
}

/// What the person chose, kind by kind. A kind not in it is all of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choice {
    picks: BTreeMap<String, Pick>,
}

impl Choice {
    /// Every kind as it opens: all of it, or nothing of a kind the app gave as [`Kind::unticked`].
    pub fn new(kinds: &[Kind]) -> Choice {
        Choice {
            picks: kinds
                .iter()
                .filter(|k| !k.ticked)
                .map(|k| (k.id.clone(), Pick::Nothing))
                .collect(),
        }
    }

    /// What is chosen of a kind.
    pub fn pick(&self, kind: &str) -> &Pick {
        self.picks.get(kind).unwrap_or(&Pick::All)
    }

    /// Whether one item goes in (or comes back).
    pub fn includes(&self, kind: &str, id: &str) -> bool {
        match self.pick(kind) {
            Pick::All => true,
            Pick::Nothing => false,
            Pick::AllBut(left) => !left.contains(id),
            Pick::Only(only) => only.contains(id),
        }
    }

    /// Whether anything of a kind goes in: for a kind without items, whether it's ticked.
    pub fn has(&self, kind: &str) -> bool {
        match self.pick(kind) {
            Pick::Nothing => false,
            Pick::Only(only) => !only.is_empty(),
            Pick::All | Pick::AllBut(_) => true,
        }
    }

    /// How many of a kind's `count` items go in.
    pub fn chosen(&self, kind: &str, count: usize) -> usize {
        match self.pick(kind) {
            Pick::All => count,
            Pick::Nothing => 0,
            Pick::AllBut(left) => count.saturating_sub(left.len()),
            Pick::Only(only) => only.len().min(count),
        }
    }

    /// How a kind's tick shows, with its `count` items (a kind without items: all or nothing).
    pub fn ticked(&self, kind: &str, count: usize) -> Ticked {
        match self.pick(kind) {
            Pick::All => Ticked::All,
            Pick::Nothing => Ticked::Nothing,
            Pick::AllBut(left) if left.is_empty() => Ticked::All,
            Pick::Only(only) if only.is_empty() => Ticked::Nothing,
            _ => match self.chosen(kind, count) {
                0 => Ticked::Nothing,
                n if n >= count => Ticked::All,
                _ => Ticked::Part,
            },
        }
    }

    /// The kind's tick tapped: all of it, unless all of it was ticked (then nothing). Some of it becomes all of it.
    pub fn tick_kind(&mut self, kind: &str, count: usize) {
        let next = if self.ticked(kind, count) == Ticked::All {
            Pick::Nothing
        } else {
            Pick::All
        };
        self.picks.insert(kind.into(), next);
    }

    /// The kind opened: a kind with nothing ticked becomes all of it (Declan's default); what was unticked in a kind
    /// that had some stays unticked.
    pub fn open_kind(&mut self, kind: &str, count: usize) {
        if self.ticked(kind, count) == Ticked::Nothing {
            self.picks.insert(kind.into(), Pick::All);
        }
    }

    /// One item's tick tapped.
    pub fn tick_item(&mut self, kind: &str, id: &str) {
        let next = match self.pick(kind).clone() {
            Pick::All => Pick::AllBut(BTreeSet::from([id.to_string()])),
            Pick::Nothing => Pick::Only(BTreeSet::from([id.to_string()])),
            Pick::AllBut(mut left) => {
                if !left.remove(id) {
                    left.insert(id.into());
                }
                Pick::AllBut(left)
            }
            Pick::Only(mut only) => {
                if !only.remove(id) {
                    only.insert(id.into());
                }
                Pick::Only(only)
            }
        };
        self.picks.insert(kind.into(), next);
    }

    /// All of a kind (Select all).
    pub fn all(&mut self, kind: &str) {
        self.picks.insert(kind.into(), Pick::All);
    }

    /// None of a kind (Select none).
    pub fn none(&mut self, kind: &str) {
        self.picks.insert(kind.into(), Pick::Nothing);
    }

    /// Whether every kind goes in whole (the same file as Export everything).
    pub fn is_everything(&self) -> bool {
        self.picks.values().all(|p| match p {
            Pick::All => true,
            Pick::AllBut(left) => left.is_empty(),
            _ => false,
        })
    }

    /// Whether nothing at all of these kinds is ticked (the page's main button can't be pressed).
    pub fn is_nothing(&self, kinds: &[Kind]) -> bool {
        kinds
            .iter()
            .all(|k| self.ticked(&k.id, k.count) == Ticked::Nothing)
    }

    /// As words, for a job in the background or a password asked for first:
    /// `{"contacts":"all","calls":"none","texts":{"but":["12"]},"settings":{"only":[]}}`.
    pub fn to_json(&self) -> String {
        let picks: serde_json::Map<String, serde_json::Value> = self
            .picks
            .iter()
            .map(|(k, p)| {
                let v = match p {
                    Pick::All => serde_json::json!("all"),
                    Pick::Nothing => serde_json::json!("none"),
                    Pick::AllBut(left) => serde_json::json!({ "but": left }),
                    Pick::Only(only) => serde_json::json!({ "only": only }),
                };
                (k.clone(), v)
            })
            .collect();
        serde_json::Value::Object(picks).to_string()
    }

    /// Back from [`Choice::to_json`]'s words; anything it can't read is all of that kind.
    pub fn from_json(text: &str) -> Choice {
        let ids = |v: &serde_json::Value| -> BTreeSet<String> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let picks = serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| {
                let p = match (&v, v.get("but"), v.get("only")) {
                    (serde_json::Value::String(s), _, _) if s == "none" => Pick::Nothing,
                    (_, Some(left), _) => Pick::AllBut(ids(left)),
                    (_, _, Some(only)) => Pick::Only(ids(only)),
                    _ => Pick::All,
                };
                (k, p)
            })
            .collect();
        Choice { picks }
    }
}

/// A kind's items as the page scrolls: a page of [`PAGE`] asked for when a row on it first shows, [`PAGES_KEPT`]
/// kept, the oldest let go.
#[derive(Debug, Clone, Default)]
pub struct Pages {
    kind: String,
    search: String,
    count: usize,
    pages: BTreeMap<usize, Vec<Item>>,
    order: Vec<usize>,
}

impl Pages {
    /// The items of a kind a search finds ("" for all).
    pub fn new(source: &dyn Source, kind: &str, search: &str) -> Pages {
        Pages {
            kind: kind.into(),
            search: search.into(),
            count: source.count(kind, search),
            ..Pages::default()
        }
    }

    /// How many rows there are.
    pub fn count(&self) -> usize {
        self.count
    }

    /// How many pages are kept now.
    pub fn kept(&self) -> usize {
        self.pages.len()
    }

    /// One row's item, asking the app for its page if it isn't kept.
    pub fn get(&mut self, source: &dyn Source, row: usize) -> Option<Item> {
        if row >= self.count {
            return None;
        }
        let page = row / PAGE;
        if !self.pages.contains_key(&page) {
            let items = source.items(&self.kind, &self.search, page * PAGE, PAGE);
            self.pages.insert(page, items);
            self.order.push(page);
            while self.order.len() > PAGES_KEPT {
                let old = self.order.remove(0);
                self.pages.remove(&old);
            }
        }
        self.pages.get(&page)?.get(row % PAGE).cloned()
    }
}

/// What the page is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// Choose what to export.
    Export,
    /// Choose what to import (over what the file holds).
    Import,
}

/// One item's row as the page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    /// Its name.
    pub title: String,
    /// The line under it.
    pub line: String,
    /// Its group's label when it starts a group, else "".
    pub group: String,
    /// It's ticked.
    pub ticked: bool,
}

/// The page's state: the kinds, the choice, the kind open, its search and its rows.
pub struct Chooser {
    /// What the page is for.
    pub what: For,
    source: Box<dyn Source>,
    kinds: Vec<Kind>,
    choice: Choice,
    open: Option<usize>,
    search: String,
    pages: Pages,
}

impl Chooser {
    /// The page as it opens: every kind the app gave, ticked as it said.
    pub fn new(what: For, source: Box<dyn Source>) -> Chooser {
        let kinds: Vec<Kind> = source
            .kinds()
            .into_iter()
            .map(|mut k| {
                if k.items && k.count == 0 {
                    k.count = source.count(&k.id, "");
                }
                // a kind with nothing in it: unticked, can't be ticked or opened, "None to choose"
                if k.is_empty() {
                    k.ticked = false;
                }
                k
            })
            .collect();
        let choice = Choice::new(&kinds);
        Chooser {
            what,
            source,
            kinds,
            choice,
            open: None,
            search: String::new(),
            pages: Pages::default(),
        }
    }

    /// The page's title.
    pub fn title(&self) -> String {
        word(match self.what {
            For::Export => "plenty_data_choose_export",
            For::Import => "plenty_data_choose_import",
        })
        .to_string()
    }

    /// The page's main button.
    pub fn main_label(&self) -> String {
        word(match self.what {
            For::Export => "plenty_core_choose_export_button",
            For::Import => "plenty_core_choose_import_button",
        })
        .to_string()
    }

    /// The words at the top of the kinds.
    pub fn info(&self) -> String {
        word("plenty_core_choose_info").to_string()
    }

    /// The kinds, in order.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// The choice so far.
    pub fn choice(&self) -> &Choice {
        &self.choice
    }

    /// How a kind's tick shows.
    pub fn ticked(&self, i: usize) -> Ticked {
        self.kinds
            .get(i)
            .map_or(Ticked::Nothing, |k| self.choice.ticked(&k.id, k.count))
    }

    /// The line under a kind: how many of its items are ticked, or its own line.
    pub fn kind_line(&self, i: usize) -> String {
        let Some(k) = self.kinds.get(i) else {
            return String::new();
        };
        if !k.items {
            return k.line.clone();
        }
        if k.is_empty() {
            return word("plenty_core_choose_nothing").to_string();
        }
        let n = self.choice.chosen(&k.id, k.count);
        match self.ticked(i) {
            Ticked::All => fill("plenty_core_choose_all", &[&k.count.to_string()]),
            Ticked::Part => fill(
                "plenty_core_choose_some",
                &[&n.to_string(), &k.count.to_string()],
            ),
            Ticked::Nothing => word("plenty_core_choose_none").to_string(),
        }
    }

    /// A kind's tick tapped.
    pub fn tick_kind(&mut self, i: usize) {
        if let Some(k) = self.kinds.get(i).filter(|k| !k.is_empty()) {
            self.choice.tick_kind(&k.id, k.count);
        }
    }

    /// A kind opened (false for one that goes in whole: its tick is tapped instead).
    pub fn open_kind(&mut self, i: usize) -> bool {
        let Some(k) = self.kinds.get(i) else {
            return false;
        };
        if k.is_empty() {
            return false;
        }
        if !k.items {
            self.tick_kind(i);
            return false;
        }
        self.choice.open_kind(&k.id, k.count);
        self.open = Some(i);
        self.search.clear();
        self.pages = Pages::new(self.source.as_ref(), &k.id, "");
        true
    }

    /// Back from a kind to the kinds.
    pub fn close_kind(&mut self) {
        self.open = None;
        self.search.clear();
        self.pages = Pages::default();
    }

    /// The kind open, if one is.
    pub fn opened(&self) -> Option<&Kind> {
        self.open.and_then(|i| self.kinds.get(i))
    }

    /// The open kind's line ("340 of 342").
    pub fn opened_line(&self) -> String {
        self.open.map(|i| self.kind_line(i)).unwrap_or_default()
    }

    /// The search in the open kind changed.
    pub fn search(&mut self, text: &str) {
        if let Some(k) = self.opened() {
            let id = k.id.clone();
            self.search = text.trim().to_string();
            self.pages = Pages::new(self.source.as_ref(), &id, &self.search);
        }
    }

    /// How many rows the open kind shows.
    pub fn row_count(&self) -> usize {
        if self.open.is_some() {
            self.pages.count()
        } else {
            0
        }
    }

    /// One row of the open kind.
    pub fn row(&mut self, row: usize) -> Option<Row> {
        let kind = self.opened()?.id.clone();
        let item = self.pages.get(self.source.as_ref(), row)?;
        let starts = row == 0
            || self
                .pages
                .get(self.source.as_ref(), row - 1)
                .is_none_or(|before| before.group != item.group);
        Some(Row {
            ticked: self.choice.includes(&kind, &item.id),
            group: if starts { item.group } else { String::new() },
            title: item.title,
            line: item.line,
        })
    }

    /// One row's tick tapped.
    pub fn tick_row(&mut self, row: usize) {
        let Some(kind) = self.opened().map(|k| k.id.clone()) else {
            return;
        };
        if let Some(item) = self.pages.get(self.source.as_ref(), row) {
            self.choice.tick_item(&kind, &item.id);
        }
    }

    /// Select all in the open kind (the whole kind, whatever the search).
    pub fn all(&mut self) {
        if let Some(k) = self.opened().map(|k| k.id.clone()) {
            self.choice.all(&k);
        }
    }

    /// Select none in the open kind.
    pub fn none(&mut self) {
        if let Some(k) = self.opened().map(|k| k.id.clone()) {
            self.choice.none(&k);
        }
    }

    /// Whether the open kind's Select all can be pressed: not while all of it is ticked.
    pub fn all_enabled(&self) -> bool {
        self.open.is_some_and(|i| self.ticked(i) != Ticked::All)
    }

    /// Whether the open kind's Select none can be pressed: not while none of it is ticked.
    pub fn none_enabled(&self) -> bool {
        self.open.is_some_and(|i| self.ticked(i) != Ticked::Nothing)
    }

    /// Whether the main button can be pressed: something is ticked.
    pub fn can_finish(&self) -> bool {
        !self.choice.is_nothing(&self.kinds)
    }

    /// The choice, for the app's export or import.
    pub fn into_choice(self) -> Choice {
        self.choice
    }
}

/// Makes Choose what to export or import for the app's window type (see [`crate::choose`]):
/// - `open_choose(&window, For::Export, source, then)`: `then(Some(choice))` for the main button, `then(None)` for
///   Back on the kinds;
/// - `close_choose(&window)`: closes it as Back.
///
/// The app's `.slint` exports `PlentyChooseHost` beside `PlentyAskHost`.
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::choose_glue!(TalkWindow);
/// open_choose(&win, plenty_ui::choose::For::Export, my_source, move |choice| if let Some(c) = choice { export(c) });
/// ```
#[macro_export]
macro_rules! choose_glue {
    ($window:ty) => {
        thread_local! {
            static PLENTY_CHOOSER: std::cell::RefCell<Option<$crate::choose::Chooser>> =
                const { std::cell::RefCell::new(None) };
            static PLENTY_CHOOSE_THEN: std::cell::RefCell<
                Option<Box<dyn FnOnce(Option<$crate::choose::Choice>)>>,
            > = const { std::cell::RefCell::new(None) };
            static PLENTY_CHOOSE_ROWS: std::rc::Rc<PlentyChooseRows> =
                std::rc::Rc::new(PlentyChooseRows::default());
        }

        /// The open kind's rows, made only as the list shows them.
        #[derive(Default)]
        struct PlentyChooseRows {
            notify: slint::ModelNotify,
        }

        impl slint::Model for PlentyChooseRows {
            type Data = PlentyChooseRow;

            fn row_count(&self) -> usize {
                PLENTY_CHOOSER.with(|c| c.borrow().as_ref().map_or(0, |ch| ch.row_count()))
            }

            fn row_data(&self, row: usize) -> Option<PlentyChooseRow> {
                let shown =
                    PLENTY_CHOOSER.with(|c| c.borrow_mut().as_mut().and_then(|ch| ch.row(row)))?;
                Some(PlentyChooseRow {
                    title: shown.title.into(),
                    line: shown.line.into(),
                    group: shown.group.into(),
                    ticked: shown.ticked,
                })
            }

            fn model_tracker(&self) -> &dyn slint::ModelTracker {
                &self.notify
            }
        }

        /// Puts the chooser's state on the page; `rows` says the open kind's rows changed as a whole.
        #[allow(dead_code)]
        fn plenty_choose_show(w: &$window, rows: bool) {
            use slint::ComponentHandle;
            let g = w.global::<PlentyChooseHost>();
            let shown = PLENTY_CHOOSER.with(|c| {
                c.borrow().as_ref().map(|ch| {
                    let kinds: Vec<PlentyChooseKind> = ch
                        .kinds()
                        .iter()
                        .enumerate()
                        .map(|(i, k)| {
                            let icon = $crate::icons::svg(&k.icon)
                                .and_then(|b| slint::Image::load_from_svg_data(b).ok());
                            PlentyChooseKind {
                                title: k.title.clone().into(),
                                line: ch.kind_line(i).into(),
                                has_icon: icon.is_some(),
                                icon: icon.unwrap_or_default(),
                                ticked: ch.ticked(i).number(),
                                opens: k.items && !k.is_empty(),
                                empty: k.is_empty(),
                            }
                        })
                        .collect();
                    (
                        kinds,
                        ch.opened().map(|k| k.title.clone()),
                        ch.opened_line(),
                        ch.row_count(),
                        ch.can_finish(),
                        (ch.all_enabled(), ch.none_enabled()),
                    )
                })
            });
            let Some((kinds, open, line, count, can, (all, none))) = shown else {
                return;
            };
            g.set_kinds(slint::ModelRc::new(slint::VecModel::from(kinds)));
            g.set_kind_open(open.is_some());
            g.set_kind_title(open.unwrap_or_default().into());
            g.set_kind_line(line.into());
            g.set_row_count(i32::try_from(count).unwrap_or(i32::MAX));
            g.set_main_enabled(can);
            g.set_all_enabled(all);
            g.set_none_enabled(none);
            if rows {
                PLENTY_CHOOSE_ROWS.with(|r| r.notify.reset());
            }
        }

        /// Closes the page and answers the app: the choice, or `None`.
        #[allow(dead_code)]
        fn plenty_choose_end(w: &$window, chosen: bool) {
            use slint::ComponentHandle;
            let ch = PLENTY_CHOOSER.with(|c| c.borrow_mut().take());
            w.global::<PlentyChooseHost>().set_open(false);
            w.global::<PlentyChooseHost>().set_kind_open(false);
            PLENTY_CHOOSE_ROWS.with(|r| r.notify.reset());
            let then = PLENTY_CHOOSE_THEN.with(|t| t.borrow_mut().take());
            if let Some(then) = then {
                then(
                    ch.filter(|_| chosen)
                        .map($crate::choose::Chooser::into_choice),
                );
            }
        }

        /// A callback that changes the chooser for a kind or row (Slint's number, never below 0), then shows it.
        #[allow(dead_code)]
        fn plenty_choose_change(
            w: &$window,
            change: fn(&mut $crate::choose::Chooser, usize),
            rows: bool,
        ) -> impl Fn(i32) + 'static {
            use slint::ComponentHandle;
            let weak = w.as_weak();
            move |i: i32| {
                let Some(w) = weak.upgrade() else { return };
                PLENTY_CHOOSER.with(|c| {
                    if let Some(ch) = c.borrow_mut().as_mut() {
                        change(ch, usize::try_from(i).unwrap_or(0));
                    }
                });
                plenty_choose_show(&w, rows);
            }
        }

        /// Opens Choose what to export or import over every screen; `then` hears the choice, or `None` for Back.
        #[allow(dead_code)]
        pub(crate) fn open_choose(
            w: &$window,
            what: $crate::choose::For,
            source: impl $crate::choose::Source + 'static,
            then: impl FnOnce(Option<$crate::choose::Choice>) + 'static,
        ) {
            use slint::ComponentHandle;
            // one open already is answered as Back first
            if PLENTY_CHOOSER.with(|c| c.borrow().is_some()) {
                plenty_choose_end(w, false);
            }
            let chooser = $crate::choose::Chooser::new(what, Box::new(source));
            let g = w.global::<PlentyChooseHost>();
            g.set_title(chooser.title().into());
            g.set_info(chooser.info().into());
            g.set_main_label(chooser.main_label().into());
            g.set_search_hint($crate::words::word("plenty_core_choose_search").into());
            g.set_all_label($crate::words::word("plenty_core_choose_select_all").into());
            g.set_none_label($crate::words::word("plenty_core_choose_select_none").into());
            g.set_empty_label($crate::words::word("plenty_core_choose_empty").into());
            g.set_open_label($crate::words::word("plenty_core_choose_open").into());
            g.set_search(slint::SharedString::new());
            PLENTY_CHOOSER.with(|c| *c.borrow_mut() = Some(chooser));
            PLENTY_CHOOSE_THEN.with(|t| *t.borrow_mut() = Some(Box::new(then)));
            let rows: std::rc::Rc<dyn slint::Model<Data = PlentyChooseRow>> =
                PLENTY_CHOOSE_ROWS.with(|r| r.clone());
            g.set_rows(slint::ModelRc::from(rows));
            g.on_kind_ticked(plenty_choose_change(w, |ch, i| ch.tick_kind(i), false));
            g.on_kind_opened(plenty_choose_change(
                w,
                |ch, i| {
                    ch.open_kind(i);
                },
                true,
            ));
            let back = plenty_choose_change(w, |ch, _| ch.close_kind(), true);
            g.on_back(move || back(0));
            let all = plenty_choose_change(w, |ch, _| ch.all(), true);
            g.on_all(move || all(0));
            let none = plenty_choose_change(w, |ch, _| ch.none(), true);
            g.on_none(move || none(0));
            let weak = w.as_weak();
            g.on_row_ticked(move |i| {
                let Some(w) = weak.upgrade() else { return };
                PLENTY_CHOOSER.with(|c| {
                    if let Some(ch) = c.borrow_mut().as_mut() {
                        ch.tick_row(usize::try_from(i).unwrap_or(0));
                    }
                });
                plenty_choose_show(&w, false);
                PLENTY_CHOOSE_ROWS.with(|r| r.notify.row_changed(usize::try_from(i).unwrap_or(0)));
            });
            let weak = w.as_weak();
            g.on_searched(move |text| {
                let Some(w) = weak.upgrade() else { return };
                PLENTY_CHOOSER.with(|c| {
                    if let Some(ch) = c.borrow_mut().as_mut() {
                        ch.search(&text);
                    }
                });
                plenty_choose_show(&w, true);
            });
            let weak = w.as_weak();
            g.on_done(move |chosen| {
                if let Some(w) = weak.upgrade() {
                    plenty_choose_end(&w, chosen);
                }
            });
            plenty_choose_show(w, true);
            g.set_open(true);
        }

        /// Closes Choose what to export or import as Back, if it's open.
        #[allow(dead_code)]
        pub(crate) fn close_choose(w: &$window) {
            if PLENTY_CHOOSER.with(|c| c.borrow().is_some()) {
                plenty_choose_end(w, false);
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn calls(n: usize) -> Vec<Item> {
        (0..n)
            .map(|i| {
                Item::new(&format!("c{i}"), &format!("Call {i}")).group(if i < 3 {
                    "December"
                } else {
                    "November"
                })
            })
            .collect()
    }

    fn source() -> Lists {
        Lists::new()
            .kind(
                Kind::new("contacts", "Contacts", "people"),
                vec![
                    Item::new("a", "Alice Example").line("0400 000 000"),
                    Item::new("b", "Bob Example"),
                    Item::new("c", "Carol Sample"),
                ],
            )
            .kind(Kind::new("calls", "Calls", "call"), calls(250))
            .kind(Kind::settings(), vec![])
            .kind(Kind::connect().unticked(), vec![])
    }

    /// Counts how often the app is asked for a page.
    struct Counting {
        inner: Lists,
        asked: Rc<Cell<usize>>,
    }

    impl Source for Counting {
        fn kinds(&self) -> Vec<Kind> {
            self.inner.kinds()
        }
        fn count(&self, kind: &str, search: &str) -> usize {
            self.inner.count(kind, search)
        }
        fn items(&self, kind: &str, search: &str, from: usize, n: usize) -> Vec<Item> {
            self.asked.set(self.asked.get() + 1);
            self.inner.items(kind, search, from, n)
        }
    }

    #[test]
    fn every_kind_starts_ticked_but_the_ones_the_app_left_off() {
        let ch = Chooser::new(For::Export, Box::new(source()));
        assert_eq!(ch.ticked(0), Ticked::All);
        assert_eq!(ch.ticked(1), Ticked::All);
        assert_eq!(ch.ticked(2), Ticked::All);
        assert_eq!(ch.ticked(3), Ticked::Nothing);
        assert_eq!(ch.kinds().get(1).map(|k| k.count), Some(250));
        assert!(ch.can_finish());
        assert!(!ch.choice().is_everything());
    }

    #[test]
    fn select_all_and_none_only_when_they_would_change_something() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        assert!(!ch.all_enabled() && !ch.none_enabled());
        ch.open_kind(0);
        assert!(
            !ch.all_enabled(),
            "everything is ticked: Select all would do nothing"
        );
        assert!(ch.none_enabled());
        ch.none();
        assert!(ch.all_enabled() && !ch.none_enabled());
        ch.tick_row(0);
        assert!(ch.all_enabled() && ch.none_enabled());
    }

    #[test]
    fn an_empty_kind_says_so_and_cant_be_ticked_or_opened() {
        let src = Lists::new()
            .kind(
                Kind::new("notes", "Notes", "note"),
                vec![Item::new("n1", "Shopping")],
            )
            .kind(Kind::new("texts", "Texts", "message"), vec![]);
        let mut ch = Chooser::new(For::Export, Box::new(src));
        assert!(ch.kinds().get(1).is_some_and(Kind::is_empty));
        assert_eq!(ch.ticked(1), Ticked::Nothing);
        assert_eq!(ch.kind_line(1), word("plenty_core_choose_nothing"));
        ch.tick_kind(1);
        assert_eq!(ch.ticked(1), Ticked::Nothing);
        assert!(!ch.open_kind(1));
        assert!(ch.opened().is_none());
        assert!(ch.can_finish());
        ch.tick_kind(0);
        assert!(
            !ch.can_finish(),
            "only the empty kind is left, and it holds nothing"
        );
    }

    #[test]
    fn opening_a_kind_with_nothing_ticked_ticks_it_all() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        ch.tick_kind(0);
        assert_eq!(ch.ticked(0), Ticked::Nothing);
        assert!(ch.open_kind(0));
        assert_eq!(ch.ticked(0), Ticked::All);
        assert!((0..3).all(|r| ch.row(r).is_some_and(|row| row.ticked)));
    }

    #[test]
    fn an_untick_inside_a_kind_stays_when_it_opens_again() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        ch.open_kind(0);
        ch.tick_row(1);
        assert_eq!(ch.row(1).map(|r| r.ticked), Some(false));
        ch.close_kind();
        assert_eq!(ch.ticked(0), Ticked::Part);
        ch.open_kind(0);
        assert_eq!(ch.row(1).map(|r| r.ticked), Some(false));
        assert!(!ch.choice().includes("contacts", "b"));
        assert!(ch.choice().includes("contacts", "a"));
    }

    #[test]
    fn some_ticked_becomes_all_then_nothing() {
        let mut c = Choice::default();
        c.tick_item("calls", "c1");
        assert_eq!(c.ticked("calls", 250), Ticked::Part);
        c.tick_kind("calls", 250);
        assert_eq!(c.ticked("calls", 250), Ticked::All);
        c.tick_kind("calls", 250);
        assert_eq!(c.ticked("calls", 250), Ticked::Nothing);
        c.tick_item("calls", "c7");
        assert_eq!(
            c.pick("calls"),
            &Pick::Only(BTreeSet::from(["c7".to_string()]))
        );
        assert_eq!(c.chosen("calls", 250), 1);
        c.tick_item("calls", "c7");
        assert_eq!(c.ticked("calls", 250), Ticked::Nothing);
    }

    #[test]
    fn unticking_every_item_shows_the_kind_empty() {
        let mut c = Choice::default();
        for id in ["a", "b", "c"] {
            c.tick_item("contacts", id);
        }
        assert_eq!(c.ticked("contacts", 3), Ticked::Nothing);
        assert!(c.is_nothing(&[Kind::new("contacts", "Contacts", "people").count(3)]));
    }

    #[test]
    fn the_kind_line_says_how_many() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        assert_eq!(ch.kind_line(1), fill("plenty_core_choose_all", &["250"]));
        ch.open_kind(1);
        ch.tick_row(0);
        assert_eq!(
            ch.opened_line(),
            fill("plenty_core_choose_some", &["249", "250"])
        );
        assert_eq!(ch.kind_line(2), word("plenty_core_choose_settings_line"));
    }

    #[test]
    fn select_all_and_none_are_the_whole_kind() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        ch.open_kind(1);
        ch.search("Call 1");
        ch.none();
        assert_eq!(ch.ticked(1), Ticked::Nothing);
        ch.all();
        assert_eq!(ch.ticked(1), Ticked::All);
    }

    #[test]
    fn a_search_finds_by_name_and_line_and_ticks_the_right_item() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        ch.open_kind(0);
        ch.search("example 0400");
        assert_eq!(ch.row_count(), 1);
        ch.tick_row(0);
        ch.search("");
        assert_eq!(ch.row_count(), 3);
        assert!(!ch.choice().includes("contacts", "a"));
        assert!(ch.choice().includes("contacts", "b"));
    }

    #[test]
    fn a_whole_kind_ticks_in_place_of_opening() {
        let mut ch = Chooser::new(For::Import, Box::new(source()));
        assert!(!ch.open_kind(3));
        assert_eq!(ch.ticked(3), Ticked::All);
        assert!(ch.opened().is_none());
        assert_eq!(ch.row_count(), 0);
    }

    #[test]
    fn nothing_ticked_and_the_button_waits() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        for i in 0..3 {
            ch.tick_kind(i);
        }
        assert!(!ch.can_finish());
        ch.tick_kind(2);
        assert!(ch.can_finish());
    }

    #[test]
    fn groups_label_only_their_first_row() {
        let mut ch = Chooser::new(For::Export, Box::new(source()));
        ch.open_kind(1);
        assert_eq!(ch.row(0).map(|r| r.group), Some("December".into()));
        assert_eq!(ch.row(1).map(|r| r.group), Some(String::new()));
        assert_eq!(ch.row(3).map(|r| r.group), Some("November".into()));
        assert_eq!(ch.row(4).map(|r| r.group), Some(String::new()));
        assert_eq!(ch.row(250), None);
    }

    #[test]
    fn the_rows_come_a_page_at_a_time() {
        let asked = Rc::new(Cell::new(0));
        let big = Lists::new().kind(Kind::new("calls", "Calls", "call"), calls(20_000));
        let source = Counting {
            inner: big,
            asked: asked.clone(),
        };
        let mut pages = Pages::new(&source, "calls", "");
        assert_eq!(pages.count(), 20_000);
        assert_eq!(asked.get(), 0);
        for row in 0..PAGE {
            assert!(pages.get(&source, row).is_some());
        }
        assert_eq!(asked.get(), 1);
        assert_eq!(
            pages.get(&source, 19_999).map(|i| i.id),
            Some("c19999".into())
        );
        assert_eq!(asked.get(), 2);
        for page in 0..(PAGES_KEPT * 2) {
            pages.get(&source, page * PAGE);
        }
        assert_eq!(pages.kept(), PAGES_KEPT);
    }

    #[test]
    fn the_choice_survives_its_words() {
        let mut c = Choice::new(&[Kind::connect().unticked()]);
        c.tick_item("calls", "c1");
        c.tick_kind("settings", 0);
        c.tick_item("texts", "t9");
        c.none("texts");
        c.tick_item("texts", "t9");
        let back = Choice::from_json(&c.to_json());
        assert_eq!(back, c);
        assert!(!back.has(CONNECT) && !back.has(SETTINGS));
        assert!(back.includes("texts", "t9") && !back.includes("texts", "t1"));
        assert!(back.includes("contacts", "anyone"));
        assert_eq!(Choice::from_json("not words"), Choice::default());
    }

    #[test]
    fn everything_ticked_is_the_whole_file() {
        let mut c = Choice::default();
        assert!(c.is_everything());
        c.tick_item("calls", "c1");
        assert!(!c.is_everything());
        c.tick_item("calls", "c1");
        assert!(c.is_everything());
    }

    #[test]
    fn the_page_has_its_words() {
        for k in [
            "plenty_core_choose_settings",
            "plenty_core_choose_settings_line",
            "plenty_core_choose_connect",
            "plenty_core_choose_connect_line",
            "plenty_core_choose_export_button",
            "plenty_core_choose_import_button",
            "plenty_core_choose_info",
            "plenty_core_choose_all",
            "plenty_core_choose_some",
            "plenty_core_choose_none",
            "plenty_core_choose_search",
            "plenty_core_choose_select_all",
            "plenty_core_choose_select_none",
            "plenty_core_choose_empty",
            "plenty_core_choose_open",
        ] {
            assert!(crate::words::has(k), "{k}");
        }
    }
}
