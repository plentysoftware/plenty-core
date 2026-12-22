//! The Markdown editor's pieces every app with written notes shares (Plenty Notes first, then Recipes and Plants;
//! branch `notes-core`): the formatting row's 13 tools acting on the text and its selection, the formatted view's
//! blocks (read with `pulldown-cmark`: headings, lists, ticks, tables, quotes, code, links, pictures in place), and
//! find in text. Notes stay Markdown as typed: the tools only add the ordinary marks (`**`, `_`, `~~`, `## `,
//! `- [ ] `…), so any other app can read the note.
//!
//! Offsets are UTF-8 byte offsets, as Slint's `TextInput` gives its cursor and anchor.
//!
//! ```
//! use plenty_ui::markdown::{apply, Tool};
//! let e = apply(Tool::Bold, "buy milk", 4, 8, "link text");
//! assert_eq!(e.text, "buy **milk**");
//! let e = apply(Tool::Checkbox, "milk\nbread", 7, 7, "link text");
//! assert_eq!(e.text, "milk\n- [ ] bread");
//! ```

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// One of the formatting row's tools, in the row's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Add a photo or file (the app opens its menu).
    Attach,
    /// Heading: `## ` at the line's start (again takes it off).
    Heading,
    /// Bold: `**` round the selection.
    Bold,
    /// Italic: `_` round the selection.
    Italic,
    /// Strikethrough: `~~` round the selection.
    Strike,
    /// Bullet list: `- ` at the line's start.
    Bullets,
    /// Checkbox: `- [ ] ` at the line's start.
    Checkbox,
    /// Numbered list: `1. ` at the line's start.
    Numbered,
    /// Table (the app asks Columns and Rows, then calls [`table`] and [`insert_block`]).
    Table,
    /// Quote: `> ` at the line's start.
    Quote,
    /// Code: backticks round the selection; three on their own lines when it has a line break.
    Code,
    /// Dividing line: `---` on its own line.
    Rule,
    /// Link: `[link text](https://)` with the address picked, to type over.
    Link,
}

impl Tool {
    /// Every tool, in the row's order.
    pub const ALL: [Tool; 13] = [
        Tool::Attach,
        Tool::Heading,
        Tool::Bold,
        Tool::Italic,
        Tool::Strike,
        Tool::Bullets,
        Tool::Checkbox,
        Tool::Numbered,
        Tool::Table,
        Tool::Quote,
        Tool::Code,
        Tool::Rule,
        Tool::Link,
    ];

    /// Its icon's name in [`crate::icons`].
    pub fn icon(self) -> &'static str {
        match self {
            Tool::Attach => "format-attach",
            Tool::Heading => "format-heading",
            Tool::Bold => "format-bold",
            Tool::Italic => "format-italic",
            Tool::Strike => "format-strikethrough",
            Tool::Bullets => "format-bullet-list",
            Tool::Checkbox => "format-checkbox",
            Tool::Numbered => "format-numbered-list",
            Tool::Table => "format-table",
            Tool::Quote => "format-quote",
            Tool::Code => "format-code",
            Tool::Rule => "format-dividing-line",
            Tool::Link => "format-link",
        }
    }

    /// What a screen reader says (Plenty Notes 0.20.4's names for the tools).
    pub fn words(self) -> &'static str {
        crate::words::word(match self {
            Tool::Attach => "plenty_core_md_attach",
            Tool::Heading => "plenty_core_md_heading",
            Tool::Bold => "plenty_core_md_bold",
            Tool::Italic => "plenty_core_md_italic",
            Tool::Strike => "plenty_core_md_strike",
            Tool::Bullets => "plenty_core_md_bullets",
            Tool::Checkbox => "plenty_core_md_checkbox",
            Tool::Numbered => "plenty_core_md_numbered",
            Tool::Table => "plenty_core_md_table",
            Tool::Quote => "plenty_core_md_quote",
            Tool::Code => "plenty_core_md_code",
            Tool::Rule => "plenty_core_md_rule",
            Tool::Link => "plenty_core_md_link",
        })
    }
}

/// The text after a tool, with the cursor and selection (byte offsets; equal when nothing is selected).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    /// The whole text.
    pub text: String,
    /// The selection's start.
    pub start: usize,
    /// The selection's end.
    pub end: usize,
}

/// The nearest character boundary at or before `i`.
fn floor(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn wrap(text: &str, start: usize, end: usize, open: &str, close: &str) -> Edited {
    let mut t = String::with_capacity(text.len() + open.len() + close.len());
    t.push_str(text.get(..start).unwrap_or(""));
    t.push_str(open);
    t.push_str(text.get(start..end).unwrap_or(""));
    t.push_str(close);
    t.push_str(text.get(end..).unwrap_or(""));
    // nothing picked: the cursor between the marks, to type; else after the closing mark
    let at = if start == end {
        start + open.len()
    } else {
        end + open.len() + close.len()
    };
    Edited {
        text: t,
        start: at,
        end: at,
    }
}

fn line_prefix(text: &str, start: usize, end: usize, prefix: &str) -> Edited {
    let line_start = if start == 0 {
        0
    } else {
        text.get(..start - 1)
            .and_then(|b| b.rfind('\n'))
            .map(|i| i + 1)
            .unwrap_or(0)
    };
    // 0.20.4: the line before a cursor right after a new line is the new line's own
    let line_start = if start > 0 && text.as_bytes().get(start - 1) == Some(&b'\n') {
        start
    } else {
        line_start
    };
    let rest = text.get(line_start..).unwrap_or("");
    let line = rest.split('\n').next().unwrap_or("");
    let mut t = String::with_capacity(text.len() + prefix.len());
    t.push_str(text.get(..line_start).unwrap_or(""));
    if let Some(after) = line.strip_prefix(prefix) {
        t.push_str(after);
        t.push_str(rest.get(line.len()..).unwrap_or(""));
        let back = |i: usize| {
            if i >= line_start + prefix.len() {
                i - prefix.len()
            } else {
                i.min(line_start)
            }
        };
        Edited {
            text: t,
            start: back(start),
            end: back(end),
        }
    } else {
        t.push_str(prefix);
        t.push_str(rest);
        Edited {
            text: t,
            start: start + prefix.len(),
            end: end + prefix.len(),
        }
    }
}

/// `block` on lines of its own at `at`, with an empty line before and after; the cursor after it.
pub fn insert_block(text: &str, at: usize, block: &str) -> Edited {
    let at = floor(text, at);
    let b = text.as_bytes();
    let before = if at == 0 {
        ""
    } else if b.get(at - 1) == Some(&b'\n') {
        if at > 1 && b.get(at - 2) == Some(&b'\n') {
            ""
        } else {
            "\n"
        }
    } else {
        "\n\n"
    };
    let after = if b.get(at) == Some(&b'\n') {
        "\n"
    } else {
        "\n\n"
    };
    let t = format!(
        "{}{before}{block}{after}{}",
        text.get(..at).unwrap_or(""),
        text.get(at..).unwrap_or("")
    );
    let cursor = (at + before.len() + block.len() + after.len()).min(t.len());
    Edited {
        text: t,
        start: cursor,
        end: cursor,
    }
}

/// The most columns and rows a new table has.
pub const MAX_COLUMNS: usize = 8;
/// See [`MAX_COLUMNS`].
pub const MAX_ROWS: usize = 30;

/// A Markdown table: a heading row ("Heading 1 | Heading 2…"), the line under it, and empty rows. Columns are kept
/// to 1–8 and rows to 1–30.
///
/// ```
/// assert_eq!(plenty_ui::markdown::table(2, 1, "Heading"), "| Heading 1 | Heading 2 |\n| --- | --- |\n|     |     |");
/// ```
pub fn table(columns: usize, rows: usize, heading: &str) -> String {
    let c = columns.clamp(1, MAX_COLUMNS);
    let r = rows.clamp(1, MAX_ROWS);
    let row = |cell: &dyn Fn(usize) -> String| {
        format!("| {} |", (1..=c).map(cell).collect::<Vec<_>>().join(" | "))
    };
    let mut lines = vec![row(&|i| format!("{heading} {i}")), row(&|_| "---".into())];
    for _ in 0..r {
        lines.push(row(&|_| "   ".into()));
    }
    lines.join("\n")
}

/// A tool on the text and selection. `link_words` is what a link says when nothing is picked ("link text").
/// [`Tool::Attach`] and [`Tool::Table`] change nothing here (the app asks first).
pub fn apply(tool: Tool, text: &str, start: usize, end: usize, link_words: &str) -> Edited {
    let (a, b) = (floor(text, start.min(end)), floor(text, start.max(end)));
    match tool {
        Tool::Bold => wrap(text, a, b, "**", "**"),
        Tool::Italic => wrap(text, a, b, "_", "_"),
        Tool::Strike => wrap(text, a, b, "~~", "~~"),
        Tool::Code => {
            if text.get(a..b).is_some_and(|s| s.contains('\n')) {
                wrap(text, a, b, "```\n", "\n```")
            } else {
                wrap(text, a, b, "`", "`")
            }
        }
        Tool::Heading => line_prefix(text, a, b, "## "),
        Tool::Bullets => line_prefix(text, a, b, "- "),
        Tool::Checkbox => line_prefix(text, a, b, "- [ ] "),
        Tool::Numbered => line_prefix(text, a, b, "1. "),
        Tool::Quote => line_prefix(text, a, b, "> "),
        Tool::Rule => insert_block(text, b, "---"),
        Tool::Link => {
            let label = if a != b {
                text.get(a..b).unwrap_or(link_words).to_string()
            } else {
                link_words.to_string()
            };
            let t = format!(
                "{}[{label}](https://){}",
                text.get(..a).unwrap_or(""),
                text.get(b..).unwrap_or("")
            );
            // the address picked, to type over
            Edited {
                text: t,
                start: a + label.len() + 3,
                end: a + label.len() + 11,
            }
        }
        Tool::Attach | Tool::Table => Edited {
            text: text.to_string(),
            start: a,
            end: b,
        },
    }
}

/// What a list item starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marker {
    /// A bullet.
    Bullet,
    /// A number.
    Number(u64),
    /// A checkbox, ticked or not.
    Check(bool),
}

/// One block of the formatted view. Inline styling (bold, italic, strikethrough, code, links) stays as Markdown in
/// `inline`, which Slint's `StyledText` draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading, level 1 to 6.
    Heading {
        /// Its level.
        level: u8,
        /// Its words.
        inline: String,
    },
    /// A paragraph.
    Paragraph {
        /// Its words.
        inline: String,
    },
    /// A list item, `depth` 0 for the outermost list.
    Item {
        /// How deep.
        depth: u8,
        /// Its bullet, number or box.
        marker: Marker,
        /// Its words.
        inline: String,
    },
    /// A quote's paragraph.
    Quote {
        /// Its words.
        inline: String,
    },
    /// Code, as typed.
    Code {
        /// The code.
        text: String,
    },
    /// A dividing line.
    Rule,
    /// A table row (`head` for the heading row).
    Row {
        /// The heading row.
        head: bool,
        /// Each cell's words.
        cells: Vec<String>,
    },
    /// A picture: one in the note (`src` a path like `.attachments/p.jpg`) is shown; one from the web never is
    /// (`web`: only its words show, so nothing is fetched).
    Picture {
        /// Its words.
        alt: String,
        /// Where it is.
        src: String,
        /// From the web (never loaded).
        web: bool,
    },
}

/// Characters Slint's Markdown would take as marks, escaped so words show as typed.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\`*_[]<>~#|".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

struct Builder {
    blocks: Vec<Block>,
    inline: String,
    depth: Vec<Option<u64>>,
    marker: Option<Marker>,
    quote: u8,
    heading: Option<u8>,
    code: Option<String>,
    row: Option<Vec<String>>,
    cell: Option<String>,
    head: bool,
    image: Option<(String, String)>,
    link: Vec<String>,
}

impl Builder {
    fn push_inline(&mut self, s: &str) {
        if let Some((_, alt)) = self.image.as_mut() {
            alt.push_str(s);
        } else if let Some(c) = self.cell.as_mut() {
            c.push_str(s);
        } else {
            self.inline.push_str(s);
        }
    }

    fn flush(&mut self) {
        let inline = self.inline.trim().to_string();
        self.inline.clear();
        if inline.is_empty() && self.marker.is_none() {
            return;
        }
        let b = if let Some(level) = self.heading {
            Block::Heading { level, inline }
        } else if let Some(m) = self.marker.take() {
            Block::Item {
                depth: u8::try_from(self.depth.len().saturating_sub(1)).unwrap_or(u8::MAX),
                marker: m,
                inline,
            }
        } else if self.quote > 0 {
            Block::Quote { inline }
        } else {
            Block::Paragraph { inline }
        };
        self.blocks.push(b);
    }
}

/// The formatted view's blocks for a note's Markdown (CommonMark with tables, task lists and strikethrough).
pub fn blocks(markdown: &str) -> Vec<Block> {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let mut b = Builder {
        blocks: Vec::new(),
        inline: String::new(),
        depth: Vec::new(),
        marker: None,
        quote: 0,
        heading: None,
        code: None,
        row: None,
        cell: None,
        head: false,
        image: None,
        link: Vec::new(),
    };
    for ev in Parser::new_ext(markdown, opts) {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                b.flush();
                b.heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                b.flush();
                b.heading = None;
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                if b.marker.is_none() || !b.inline.trim().is_empty() {
                    b.flush();
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                b.flush();
                b.quote += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                b.flush();
                b.quote = b.quote.saturating_sub(1);
            }
            Event::Start(Tag::List(first)) => {
                b.flush();
                b.depth.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                b.flush();
                b.depth.pop();
            }
            Event::Start(Tag::Item) => {
                b.flush();
                let m = match b.depth.last_mut() {
                    Some(Some(n)) => {
                        let m = Marker::Number(*n);
                        *n += 1;
                        m
                    }
                    _ => Marker::Bullet,
                };
                b.marker = Some(m);
            }
            Event::End(TagEnd::Item) => b.flush(),
            Event::TaskListMarker(done) => b.marker = Some(Marker::Check(done)),
            Event::Start(Tag::CodeBlock(_)) => {
                b.flush();
                b.code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                let text = b.code.take().unwrap_or_default();
                b.blocks.push(Block::Code {
                    text: text.strip_suffix('\n').unwrap_or(&text).to_string(),
                });
            }
            Event::Rule => {
                b.flush();
                b.blocks.push(Block::Rule);
            }
            Event::Start(Tag::Table(_)) => b.flush(),
            Event::Start(Tag::TableHead) => {
                b.head = true;
                b.row = Some(Vec::new());
            }
            Event::End(TagEnd::TableHead) => {
                let cells = b.row.take().unwrap_or_default();
                b.blocks.push(Block::Row { head: true, cells });
                b.head = false;
            }
            Event::Start(Tag::TableRow) => b.row = Some(Vec::new()),
            Event::End(TagEnd::TableRow) => {
                let cells = b.row.take().unwrap_or_default();
                b.blocks.push(Block::Row { head: false, cells });
            }
            Event::Start(Tag::TableCell) => b.cell = Some(String::new()),
            Event::End(TagEnd::TableCell) => {
                let c = b.cell.take().unwrap_or_default();
                if let Some(r) = b.row.as_mut() {
                    r.push(c.trim().to_string());
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                b.image = Some((dest_url.to_string(), String::new()));
            }
            Event::End(TagEnd::Image) => {
                if let Some((src, alt)) = b.image.take() {
                    // a picture takes its own block: what came before it is a paragraph of its own
                    b.flush();
                    let web =
                        src.contains("://") || src.starts_with("//") || src.starts_with("data:");
                    b.blocks.push(Block::Picture { alt, src, web });
                }
            }
            Event::Start(Tag::Strong) => b.push_inline("**"),
            Event::End(TagEnd::Strong) => b.push_inline("**"),
            Event::Start(Tag::Emphasis) => b.push_inline("*"),
            Event::End(TagEnd::Emphasis) => b.push_inline("*"),
            Event::Start(Tag::Strikethrough) => b.push_inline("~~"),
            Event::End(TagEnd::Strikethrough) => b.push_inline("~~"),
            Event::Start(Tag::Link { dest_url, .. }) => {
                b.link.push(dest_url.to_string());
                b.push_inline("[");
            }
            Event::End(TagEnd::Link) => {
                let url = b.link.pop().unwrap_or_default();
                b.push_inline(&format!("]({})", url.replace(['(', ')', ' '], "")));
            }
            Event::Code(c) => {
                let c = c.replace('`', "'");
                b.push_inline(&format!("`{c}`"));
            }
            Event::Text(t) => {
                if let Some(code) = b.code.as_mut() {
                    code.push_str(&t);
                } else {
                    b.push_inline(&escape(&t));
                }
            }
            Event::SoftBreak => b.push_inline(" "),
            Event::HardBreak => b.push_inline("\n"),
            // raw HTML shows as the words it is, never as markup
            Event::Html(h) | Event::InlineHtml(h) => b.push_inline(&escape(&h)),
            _ => {}
        }
    }
    b.flush();
    b.blocks
}

/// Where each match of `query` is in `text` (byte ranges, any case, never overlapping). Empty for an empty query.
///
/// ```
/// let m = plenty_ui::markdown::find("Milk, milk, MILK", "milk");
/// assert_eq!(m, [(0, 4), (6, 10), (12, 16)]);
/// ```
pub fn find(text: &str, query: &str) -> Vec<(usize, usize)> {
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let mut k = 0;
        let mut j = i;
        // compare lower-cased, a character at a time
        let mut ok = true;
        while k < q.len() {
            let Some((_, c)) = chars.get(j) else {
                ok = false;
                break;
            };
            for lc in c.to_lowercase() {
                if q.get(k) != Some(&lc) {
                    ok = false;
                    break;
                }
                k += 1;
            }
            if !ok {
                break;
            }
            j += 1;
        }
        if ok && k == q.len() {
            let start = chars.get(i).map(|c| c.0).unwrap_or(0);
            let end = chars.get(j).map(|c| c.0).unwrap_or(text.len());
            out.push((start, end));
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// Find's line: "3 of 7", or "None" when nothing matches (`at` counts from 0).
pub fn find_words(at: usize, total: usize) -> String {
    if total == 0 {
        crate::words::word("plenty_core_md_find_none").to_string()
    } else {
        crate::words::fill(
            "plenty_core_md_find_count",
            &[&(at + 1).to_string(), &total.to_string()],
        )
    }
}

/// The next match after moving `by` (wrapping round).
pub fn step(at: usize, total: usize, forward: bool) -> usize {
    match (total, forward) {
        (0, _) => 0,
        (_, true) => (at + 1) % total,
        (_, false) => (at + total - 1) % total,
    }
}

/// Ticks or unticks the `nth` checkbox (0 first, in the order the formatted view shows them: `- [ ]`, `* [x]`,
/// `+ [ ]` and `1. [ ]` items, at any depth, outside code), for a tap on a box in the formatted view. The text is
/// unchanged when there's no such box.
///
/// ```
/// use plenty_ui::markdown::tick;
/// let t = "- [ ] milk\n```\n- [ ] not a box\n```\n  * [x] eggs\n1. [ ] tea";
/// assert_eq!(tick(t, 1), "- [ ] milk\n```\n- [ ] not a box\n```\n  * [ ] eggs\n1. [ ] tea");
/// assert_eq!(tick(t, 0), "- [x] milk\n```\n- [ ] not a box\n```\n  * [x] eggs\n1. [ ] tea");
/// assert_eq!(tick(t, 2), "- [ ] milk\n```\n- [ ] not a box\n```\n  * [x] eggs\n1. [x] tea");
/// assert_eq!(tick(t, 5), t);
/// ```
pub fn tick(text: &str, nth: usize) -> String {
    // the same parser as the formatted view ([blocks]), so the nth box here is always the nth box shown (a line
    // scan of its own could count a note the formatting tools had been over differently: Book the car didn't tick
    // on small phones, Screens 50978736821)
    let opts = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let found = Parser::new_ext(text, opts)
        .into_offset_iter()
        .filter_map(|(ev, range)| match ev {
            Event::TaskListMarker(done) => Some((done, range)),
            _ => None,
        })
        .nth(nth);
    let Some((done, range)) = found else {
        return text.to_string();
    };
    let Some(open) = text.get(range.clone()).and_then(|m| m.find('[')) else {
        return text.to_string();
    };
    let at = range.start + open + 1;
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..at]);
    out.push(if done { ' ' } else { 'x' });
    out.push_str(text.get(at + 1..).unwrap_or(""));
    out
}

/// A block's inline Markdown as plain words: marks taken out, a link as "words (address)", escapes undone (screen
/// readers, the PDF).
///
/// ```
/// assert_eq!(plenty_ui::markdown::unmark("**a** *b* ~~c~~ `d` [e](https://x.org) f\\_g"), "a b c d e (https://x.org) f_g");
/// ```
pub fn unmark(inline: &str) -> String {
    let mut out = String::new();
    let mut chars = inline.chars().peekable();
    let mut link: Option<String> = None;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            '*' | '~' | '`' => {}
            '[' => link = Some(String::new()),
            ']' if link.is_some() && chars.peek() == Some(&'(') => {
                chars.next();
                let url: String = chars.by_ref().take_while(|c| *c != ')').collect();
                let words = link.take().unwrap_or_default();
                out.push_str(&words);
                if !url.is_empty() && url != words {
                    out.push_str(&format!(" ({url})"));
                }
            }
            _ => match link.as_mut() {
                Some(l) => l.push(c),
                None => out.push(c),
            },
        }
    }
    if let Some(l) = link {
        out.push('[');
        out.push_str(&l);
    }
    out
}

/// A picture for the PDF: its JPEG, wide and high in pixels.
pub type Jpeg = (Vec<u8>, u32, u32);

/// The formatted view's blocks as a PDF's (Export as PDF, Print). `picture` gives a picture in the note (by its
/// `src`) as a JPEG with its size; web pictures and ones it can't give show as their words in brackets.
pub fn pdf_blocks(
    blocks: &[Block],
    picture: &dyn Fn(&str) -> Option<Jpeg>,
) -> Vec<plenty_pdf::document::Block> {
    use plenty_pdf::document::Block as P;
    blocks
        .iter()
        .map(|b| match b {
            Block::Heading { level, inline } => P::Heading {
                level: *level,
                text: unmark(inline),
            },
            Block::Paragraph { inline } => P::Paragraph {
                text: unmark(inline),
            },
            Block::Item {
                depth,
                marker,
                inline,
            } => {
                let (m, done) = match marker {
                    Marker::Bullet => ("•".to_string(), false),
                    Marker::Number(n) => (format!("{n}."), false),
                    Marker::Check(t) => ((if *t { "[x]" } else { "[ ]" }).to_string(), *t),
                };
                P::Item {
                    depth: *depth,
                    marker: m,
                    text: unmark(inline),
                    done,
                }
            }
            Block::Quote { inline } => P::Quote {
                text: unmark(inline),
            },
            Block::Code { text } => P::Code { text: text.clone() },
            Block::Rule => P::Rule,
            Block::Row { head, cells } => P::Row {
                head: *head,
                cells: cells.iter().map(|c| unmark(c)).collect(),
            },
            Block::Picture { alt, src, web } => match (!web).then(|| picture(src)).flatten() {
                Some((jpeg, width, height)) => P::Picture {
                    jpeg,
                    width,
                    height,
                },
                None => P::Paragraph {
                    text: format!("[{}]", if alt.is_empty() { src } else { alt }),
                },
            },
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_tools() {
        let e = apply(Tool::Italic, "abc", 1, 1, "x");
        assert_eq!((e.text.as_str(), e.start, e.end), ("a__bc", 2, 2));
        let e = apply(Tool::Strike, "abc", 0, 3, "x");
        assert_eq!((e.text.as_str(), e.start), ("~~abc~~", 7));
        let e = apply(Tool::Code, "a\nb", 0, 3, "x");
        assert_eq!(e.text, "```\na\nb\n```");
        let e = apply(Tool::Code, "ab", 0, 2, "x");
        assert_eq!(e.text, "`ab`");
        // a backwards selection works the same
        assert_eq!(apply(Tool::Bold, "ab", 2, 0, "x").text, "**ab**");
    }

    #[test]
    fn line_tools_add_and_take_off() {
        let e = apply(Tool::Heading, "one\ntwo", 5, 6, "x");
        assert_eq!((e.text.as_str(), e.start, e.end), ("one\n## two", 8, 9));
        let e = apply(Tool::Heading, &e.text, e.start, e.end, "x");
        assert_eq!((e.text.as_str(), e.start, e.end), ("one\ntwo", 5, 6));
        assert_eq!(apply(Tool::Quote, "", 0, 0, "x").text, "> ");
        assert_eq!(apply(Tool::Numbered, "a\n", 2, 2, "x").text, "a\n1. ");
        assert_eq!(apply(Tool::Bullets, "x", 0, 0, "x").text, "- x");
        // the cursor at the start of a line takes that line
        assert_eq!(apply(Tool::Checkbox, "a\nb", 2, 2, "x").text, "a\n- [ ] b");
    }

    #[test]
    fn blocks_links_and_tables() {
        let e = apply(Tool::Link, "see this", 4, 8, "link text");
        assert_eq!(e.text, "see [this](https://)");
        assert_eq!(&e.text[e.start..e.end], "https://");
        let e = apply(Tool::Link, "", 0, 0, "link text");
        assert_eq!(&e.text[e.start..e.end], "https://");
        assert_eq!(apply(Tool::Rule, "abc", 3, 3, "x").text, "abc\n\n---\n\n");
        assert_eq!(insert_block("a\n\nb", 3, "---").text, "a\n\n---\n\nb");
        assert_eq!(insert_block("a\nb", 2, "---").text, "a\n\n---\n\nb");
        assert_eq!(insert_block("", 0, "---").text, "---\n\n");
        assert_eq!(table(0, 99, "H").lines().count(), 2 + MAX_ROWS);
        assert_eq!(table(9, 1, "H").matches("---").count(), MAX_COLUMNS);
        assert_eq!(apply(Tool::Attach, "ab", 0, 1, "x").text, "ab");
    }

    #[test]
    fn the_formatted_view() {
        let md = "# Title\n\nSome **bold** _it_ ~~gone~~ `x*y` [site](https://x.org) a_b\n\n- [ ] milk\n- [x] bread\n  1. nested\n\n> quoted\n\n```\ncode *here*\n```\n\n---\n\n| a | b |\n|---|---|\n| 1 | **2** |\n\n![map](.attachments/map.png) ![t](https://tracker.example/p.gif)\n\n<b>raw</b>";
        let b = blocks(md);
        assert_eq!(
            b[0],
            Block::Heading {
                level: 1,
                inline: "Title".into()
            }
        );
        assert_eq!(
            b[1],
            Block::Paragraph {
                inline: "Some **bold** *it* ~~gone~~ `x*y` [site](https://x.org) a\\_b".into()
            }
        );
        assert_eq!(
            b[2],
            Block::Item {
                depth: 0,
                marker: Marker::Check(false),
                inline: "milk".into()
            }
        );
        assert_eq!(
            b[3],
            Block::Item {
                depth: 0,
                marker: Marker::Check(true),
                inline: "bread".into()
            }
        );
        assert_eq!(
            b[4],
            Block::Item {
                depth: 1,
                marker: Marker::Number(1),
                inline: "nested".into()
            }
        );
        assert_eq!(
            b[5],
            Block::Quote {
                inline: "quoted".into()
            }
        );
        assert_eq!(
            b[6],
            Block::Code {
                text: "code *here*".into()
            }
        );
        assert_eq!(b[7], Block::Rule);
        assert_eq!(
            b[8],
            Block::Row {
                head: true,
                cells: vec!["a".into(), "b".into()]
            }
        );
        assert_eq!(
            b[9],
            Block::Row {
                head: false,
                cells: vec!["1".into(), "**2**".into()]
            }
        );
        assert_eq!(
            b[10],
            Block::Picture {
                alt: "map".into(),
                src: ".attachments/map.png".into(),
                web: false
            }
        );
        assert_eq!(
            b[11],
            Block::Picture {
                alt: "t".into(),
                src: "https://tracker.example/p.gif".into(),
                web: true
            }
        );
        assert_eq!(
            b[12],
            Block::Paragraph {
                inline: "\\<b\\>raw\\</b\\>".into()
            }
        );
        assert_eq!(b.len(), 13);
        assert!(blocks("").is_empty());
    }

    #[test]
    fn plain_words_and_the_pdf() {
        assert_eq!(unmark("[open"), "[open");
        assert_eq!(unmark("[x](x)"), "x");
        let b = blocks("# T\n\n- [x] **done**\n\n![p](.attachments/p.jpg) ![w](https://x/w.png)");
        let p = pdf_blocks(&b, &|src| {
            (src == ".attachments/p.jpg").then(|| (vec![1], 2, 3))
        });
        use plenty_pdf::document::Block as P;
        assert_eq!(
            p[0],
            P::Heading {
                level: 1,
                text: "T".into()
            }
        );
        assert_eq!(
            p[1],
            P::Item {
                depth: 0,
                marker: "[x]".into(),
                text: "done".into(),
                done: true
            }
        );
        assert_eq!(
            p[2],
            P::Picture {
                jpeg: vec![1],
                width: 2,
                height: 3
            }
        );
        assert_eq!(p[3], P::Paragraph { text: "[w]".into() });
        assert!(plenty_pdf::document::write(&plenty_pdf::document::Doc {
            title: "T".into(),
            blocks: p
        })
        .is_ok());
    }

    #[test]
    fn tick_matches_the_formatted_view() {
        // a note the formatting tools have been over: every box the view shows ticks itself and no other
        let t = "- [ ] ## ~~~~# Weekend\n\n~~~~\n- [ ] in code\n~~~~\n\n- [ ] Ring Sam\n- [x] Book the car\n";
        let boxes = |s: &str| -> Vec<bool> {
            blocks(s)
                .iter()
                .filter_map(|b| match b {
                    Block::Item {
                        marker: Marker::Check(on),
                        ..
                    } => Some(*on),
                    _ => None,
                })
                .collect()
        };
        let before = boxes(t);
        assert!(before.len() >= 2, "{before:?}");
        for n in 0..before.len() {
            let mut want = before.clone();
            want[n] = !want[n];
            assert_eq!(boxes(&tick(t, n)), want, "box {n}");
        }
        assert_eq!(tick(t, before.len()), t);
    }

    #[test]
    fn finding() {
        assert!(find("abc", "").is_empty());
        assert_eq!(find("ÄÖ äö", "äö"), [(0, 4), (5, 9)]);
        assert_eq!(find("aaaa", "aa"), [(0, 2), (2, 4)]);
        assert_eq!(find_words(2, 7), "3 of 7");
        assert_eq!(find_words(0, 0), "None");
        assert_eq!(
            (step(6, 7, true), step(0, 7, false), step(0, 0, true)),
            (0, 6, 0)
        );
        for t in Tool::ALL {
            assert!(crate::icons::svg(t.icon()).is_some(), "{t:?}");
            assert!(!t.words().starts_with("plenty_core"), "{t:?}");
        }
    }
}
