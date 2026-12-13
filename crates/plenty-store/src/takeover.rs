//! Takeover: reading what the Kotlin version of an app left on the phone, so its Rust rewrite (the same app ID, so the
//! same private folder) starts with the person's settings and recycle bin (guide §12, "Takeover readers").
//!
//! - **Settings:** Android keeps them in `shared_prefs/<name>.xml` (the shared ones in `Prefs.xml`). [`read_prefs`]
//!   reads that file into typed values, and [`settings_file`] turns them into the Kotlin settings file's JSON
//!   (`PlentySettingsFile.toJson`'s form), so they go through the same settings rules as a settings file or a Move.
//! - **The recycle bin:** `files/plenty_recycle_bin.json` (the Kotlin `PlentyBin`). [`read_bin`] reads it. A bin
//!   kept for the family by another Plenty app (the Kotlin "home" app) isn't this app's to take.
//!
//! The old files are only read, never changed or deleted. Nothing here logs what's in them.
//!
//! ```
//! use plenty_store::takeover::{read_prefs, Pref};
//! let xml = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
//! <map>
//!     <int name="plenty_theme_mode" value="3" />
//!     <boolean name="plenty_bold" value="true" />
//!     <string name="plenty_region_country">AU</string>
//! </map>"#;
//! let p = read_prefs(xml).unwrap();
//! assert_eq!(p.get("plenty_theme_mode"), Some(&Pref::Int(3)));
//! assert_eq!(p.get("plenty_bold"), Some(&Pref::Bool(true)));
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{json, Map, Value};

/// The shared settings file's name (`shared_prefs/Prefs.xml`; the Kotlin `PlentySettingsFile.MAIN_FILE`).
pub const MAIN_PREFS: &str = "Prefs";
/// The Kotlin bin's file, in the app's `files` folder.
pub const BIN_FILE: &str = "plenty_recycle_bin.json";
/// The most a settings or bin file may be (anything bigger isn't one).
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// The most entries the Kotlin bin keeps.
pub const MAX_BIN: usize = 5000;

/// What went wrong reading an old file, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TakeoverError {
    /// The file is too big to be one.
    #[error("the old app's file is too big to be one of its own")]
    TooBig,
    /// The file isn't in the shape the old app wrote.
    #[error("the old app's file couldn't be read ({0})")]
    Bad(&'static str),
    /// The file couldn't be opened.
    #[error("the old app's file couldn't be opened")]
    Unreadable,
}

/// One saved setting, as Android keeps it.
#[derive(Debug, Clone, PartialEq)]
pub enum Pref {
    /// `<boolean>`
    Bool(bool),
    /// `<int>`
    Int(i32),
    /// `<long>`
    Long(i64),
    /// `<float>`
    Float(f32),
    /// `<string>`
    Text(String),
    /// `<set>` of strings, sorted.
    Texts(Vec<String>),
}

impl Pref {
    /// The value as the Kotlin settings file writes it (a set as a sorted list).
    pub fn plain(&self) -> Value {
        match self {
            Pref::Bool(b) => json!(b),
            Pref::Int(i) => json!(i),
            Pref::Long(l) => json!(l),
            Pref::Float(f) => json!(f64::from(*f)),
            Pref::Text(s) => json!(s),
            Pref::Texts(v) => json!(v),
        }
    }

    /// The value with its kind, as Export everything's settings part writes it (`{"t": "i", "v": 3}`).
    pub fn typed(&self) -> Value {
        let t = match self {
            Pref::Bool(_) => "b",
            Pref::Int(_) => "i",
            Pref::Long(_) => "l",
            Pref::Float(_) => "f",
            Pref::Text(_) => "s",
            Pref::Texts(_) => "set",
        };
        json!({ "t": t, "v": self.plain() })
    }
}

/// One thing in the Kotlin bin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinEntry {
    /// Its id in the bin.
    pub id: String,
    /// What kind of thing it is (the app's own name for it; the app knows how to put it back).
    pub kind: String,
    /// What the bin shows.
    pub title: String,
    /// The line under it.
    pub detail: String,
    /// When it was deleted (milliseconds since 1970).
    pub at: i64,
    /// What the app needs to put it back.
    pub data: String,
}

/// Reads an Android `shared_prefs` file. Anything not in the shape Android writes is an error, never a crash.
pub fn read_prefs(xml: &str) -> Result<BTreeMap<String, Pref>, TakeoverError> {
    if xml.len() > MAX_BYTES {
        return Err(TakeoverError::TooBig);
    }
    let mut r = Reader { s: xml, at: 0 };
    r.skip_prolog()?;
    let mut out = BTreeMap::new();
    let root = r.open_tag()?;
    if root.name != "map" {
        return Err(TakeoverError::Bad("no map"));
    }
    if root.closed {
        return Ok(out);
    }
    loop {
        r.skip_space_and_comments()?;
        if r.eat("</map") {
            r.skip_space();
            return if r.eat(">") {
                Ok(out)
            } else {
                Err(TakeoverError::Bad("map not closed"))
            };
        }
        let tag = r.open_tag()?;
        let name = tag
            .attr("name")
            .ok_or(TakeoverError::Bad("a setting with no name"))?;
        let number = |k: &'static str| {
            tag.attr("value")
                .ok_or(TakeoverError::Bad("a setting with no value"))
                .map(|v| v.trim().to_string())
                .and_then(|v| {
                    if v.is_empty() {
                        Err(TakeoverError::Bad(k))
                    } else {
                        Ok(v)
                    }
                })
        };
        let value = match tag.name.as_str() {
            "boolean" => match number("boolean")?.as_str() {
                "true" => Pref::Bool(true),
                "false" => Pref::Bool(false),
                _ => return Err(TakeoverError::Bad("boolean")),
            },
            "int" => Pref::Int(
                number("int")?
                    .parse()
                    .map_err(|_| TakeoverError::Bad("int"))?,
            ),
            "long" => Pref::Long(
                number("long")?
                    .parse()
                    .map_err(|_| TakeoverError::Bad("long"))?,
            ),
            "float" => {
                let f: f32 = number("float")?
                    .parse()
                    .map_err(|_| TakeoverError::Bad("float"))?;
                if !f.is_finite() {
                    return Err(TakeoverError::Bad("float"));
                }
                Pref::Float(f)
            }
            "string" => Pref::Text(if tag.closed {
                String::new()
            } else {
                r.text_until("</string")?
            }),
            "set" => {
                let mut v = Vec::new();
                if !tag.closed {
                    loop {
                        r.skip_space_and_comments()?;
                        if r.eat("</set") {
                            r.skip_space();
                            if !r.eat(">") {
                                return Err(TakeoverError::Bad("set not closed"));
                            }
                            break;
                        }
                        let item = r.open_tag()?;
                        if item.name != "string" {
                            return Err(TakeoverError::Bad("set"));
                        }
                        v.push(if item.closed {
                            String::new()
                        } else {
                            r.text_until("</string")?
                        });
                    }
                }
                v.sort();
                v.dedup();
                Pref::Texts(v)
            }
            // Android writes `<null name="x" />` for a removed string: there's nothing to take
            "null" => {
                if !tag.closed {
                    return Err(TakeoverError::Bad("null"));
                }
                continue;
            }
            _ => return Err(TakeoverError::Bad("an unknown kind of setting")),
        };
        if matches!(
            value,
            Pref::Bool(_) | Pref::Int(_) | Pref::Long(_) | Pref::Float(_)
        ) && !tag.closed
        {
            r.skip_space();
            let close = format!("</{}", tag.name);
            if !r.eat(&close) {
                return Err(TakeoverError::Bad("a setting not closed"));
            }
            r.skip_space();
            if !r.eat(">") {
                return Err(TakeoverError::Bad("a setting not closed"));
            }
        }
        out.insert(name, value);
    }
}

/// The Kotlin settings file's JSON (`{"plenty_settings": 1, "app": …, "Prefs": {…}}`) from each `shared_prefs` file
/// that was read (its name, such as [`MAIN_PREFS`], and its settings). `is_secret` and `stays_here` leave out what
/// the Kotlin leaves out (`PlentySettingsRules`); the app's settings rules still check every value as it's taken.
pub fn settings_file(
    app: &str,
    files: &[(&str, &BTreeMap<String, Pref>)],
    leave_out: impl Fn(&str, &str) -> bool,
) -> Value {
    let mut root = Map::new();
    root.insert("plenty_settings".into(), json!(1));
    root.insert("app".into(), json!(app));
    for (name, prefs) in files {
        let mut out = Map::new();
        for (k, v) in prefs.iter() {
            if !leave_out(name, k) {
                out.insert(k.clone(), v.plain());
            }
        }
        root.insert((*name).to_string(), Value::Object(out));
    }
    Value::Object(root)
}

/// Reads the Kotlin bin. The Kotlin treats a file it can't read as an empty bin; this says why instead, and the app
/// decides (normally the same: start with an empty bin, and leave the old file where it is).
pub fn read_bin(text: &str) -> Result<Vec<BinEntry>, TakeoverError> {
    if text.len() > MAX_BYTES {
        return Err(TakeoverError::TooBig);
    }
    let v: Value = serde_json::from_str(text).map_err(|_| TakeoverError::Bad("not a bin"))?;
    let list = v.as_array().ok_or(TakeoverError::Bad("not a bin"))?;
    if list.len() > MAX_BIN {
        return Err(TakeoverError::TooBig);
    }
    let mut out = Vec::with_capacity(list.len());
    for o in list {
        let s = |k: &str| o.get(k).and_then(Value::as_str);
        // as the Kotlin: id, kind and at must be there; the rest default to ""
        let (Some(id), Some(kind)) = (s("id"), s("kind")) else {
            return Err(TakeoverError::Bad("a bin entry with no id"));
        };
        let at = o
            .get("at")
            .and_then(|a| {
                a.as_i64()
                    .or_else(|| a.as_str().and_then(|t| t.parse().ok()))
            })
            .ok_or(TakeoverError::Bad("a bin entry with no time"))?;
        let opt = |k: &str| {
            o.get(k)
                .map(|x| {
                    x.as_str().map(str::to_string).unwrap_or_else(|| {
                        if x.is_null() {
                            String::new()
                        } else {
                            x.to_string()
                        }
                    })
                })
                .unwrap_or_default()
        };
        out.push(BinEntry {
            id: id.into(),
            kind: kind.into(),
            title: opt("title"),
            detail: opt("detail"),
            at,
            data: opt("data"),
        });
    }
    Ok(out)
}

/// What a Kotlin app left in its private folder (`/data/data/<app id>`, which the rewrite shares).
#[derive(Debug, Default)]
pub struct Left {
    /// Each `shared_prefs` file asked for that was there, by name.
    pub prefs: BTreeMap<String, BTreeMap<String, Pref>>,
    /// The bin, or None when there's no bin file.
    pub bin: Option<Result<Vec<BinEntry>, TakeoverError>>,
    /// Settings files that were there but couldn't be read, by name, and why.
    pub unreadable: Vec<(String, TakeoverError)>,
}

/// Reads the old app's settings files (`names`, such as [`MAIN_PREFS`] and the app's own) and bin from its folder.
pub fn read_left(app_dir: &Path, names: &[&str]) -> Left {
    let mut left = Left::default();
    for name in names {
        let path = app_dir.join("shared_prefs").join(format!("{name}.xml"));
        if !path.exists() {
            continue;
        }
        match read_small(&path).and_then(|t| read_prefs(&t)) {
            Ok(p) => {
                left.prefs.insert((*name).to_string(), p);
            }
            Err(e) => left.unreadable.push(((*name).to_string(), e)),
        }
    }
    let bin = app_dir.join("files").join(BIN_FILE);
    if bin.exists() {
        left.bin = Some(read_small(&bin).and_then(|t| read_bin(&t)));
    }
    left
}

fn read_small(path: &Path) -> Result<String, TakeoverError> {
    let len = std::fs::metadata(path)
        .map_err(|_| TakeoverError::Unreadable)?
        .len();
    if len > MAX_BYTES as u64 {
        return Err(TakeoverError::TooBig);
    }
    std::fs::read_to_string(path).map_err(|_| TakeoverError::Unreadable)
}

struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    closed: bool,
}

impl Tag {
    fn attr(&self, k: &str) -> Option<String> {
        self.attrs
            .iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.clone())
    }
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        self.s.get(self.at..).unwrap_or("")
    }

    fn eat(&mut self, p: &str) -> bool {
        if self.rest().starts_with(p) {
            self.at += p.len();
            true
        } else {
            false
        }
    }

    fn skip_space(&mut self) {
        let n = self.rest().len() - self.rest().trim_start().len();
        self.at += n;
    }

    fn skip_past(&mut self, end: &str) -> Result<(), TakeoverError> {
        let i = self
            .rest()
            .find(end)
            .ok_or(TakeoverError::Bad("cut short"))?;
        self.at += i + end.len();
        Ok(())
    }

    fn skip_space_and_comments(&mut self) -> Result<(), TakeoverError> {
        loop {
            self.skip_space();
            if self.eat("<!--") {
                self.skip_past("-->")?;
            } else {
                return Ok(());
            }
        }
    }

    fn skip_prolog(&mut self) -> Result<(), TakeoverError> {
        self.eat("\u{feff}");
        loop {
            self.skip_space_and_comments()?;
            if self.eat("<?") {
                self.skip_past("?>")?;
            } else if self.eat("<!DOCTYPE") {
                self.skip_past(">")?;
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> Result<String, TakeoverError> {
        let n: String = self
            .rest()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
            .collect();
        if n.is_empty() {
            return Err(TakeoverError::Bad("a tag with no name"));
        }
        self.at += n.len();
        Ok(n)
    }

    fn open_tag(&mut self) -> Result<Tag, TakeoverError> {
        if !self.eat("<") {
            return Err(TakeoverError::Bad("expected a tag"));
        }
        let name = self.name()?;
        let mut attrs = Vec::new();
        loop {
            self.skip_space();
            if self.eat("/>") {
                return Ok(Tag {
                    name,
                    attrs,
                    closed: true,
                });
            }
            if self.eat(">") {
                return Ok(Tag {
                    name,
                    attrs,
                    closed: false,
                });
            }
            let k = self.name()?;
            self.skip_space();
            if !self.eat("=") {
                return Err(TakeoverError::Bad("an attribute with no value"));
            }
            self.skip_space();
            let q = if self.eat("\"") {
                '"'
            } else if self.eat("'") {
                '\''
            } else {
                return Err(TakeoverError::Bad("an attribute not in quotes"));
            };
            let i = self.rest().find(q).ok_or(TakeoverError::Bad("cut short"))?;
            let raw = self.rest().get(..i).unwrap_or("").to_string();
            self.at += i + 1;
            attrs.push((k, unescape(&raw)?));
        }
    }

    fn text_until(&mut self, close: &str) -> Result<String, TakeoverError> {
        let i = self
            .rest()
            .find(close)
            .ok_or(TakeoverError::Bad("cut short"))?;
        let raw = self.rest().get(..i).unwrap_or("").to_string();
        if raw.contains('<') {
            return Err(TakeoverError::Bad("a tag inside a string"));
        }
        self.at += i + close.len();
        self.skip_space();
        if !self.eat(">") {
            return Err(TakeoverError::Bad("a string not closed"));
        }
        unescape(&raw)
    }
}

/// XML's five named marks and numbered characters (`&#10;`, `&#x1F600;`).
fn unescape(s: &str) -> Result<String, TakeoverError> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let after = rest.get(i + 1..).unwrap_or("");
        let end = after
            .find(';')
            .filter(|e| *e <= 10)
            .ok_or(TakeoverError::Bad("a stray &"))?;
        let ent = after.get(..end).unwrap_or("");
        let c = match ent {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let n = if let Some(h) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(d) = ent.strip_prefix('#') {
                    d.parse().ok()
                } else {
                    None
                };
                n.and_then(char::from_u32)
                    .ok_or(TakeoverError::Bad("an unknown & mark"))?
            }
        };
        out.push(c);
        rest = after.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    const PREFS: &str = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <float name="plenty_text_scale" value="1.15" />
    <long name="plenty_first_open" value="1797125439000" />
    <string name="note">Fish &amp; chips &lt;3 &quot;yum&quot; &#10;line&#x1F600;</string>
    <string name="empty"></string>
    <string name="empty2" />
    <boolean name="plenty_bold" value="true" />
    <set name="plenty_recent_tools">
        <string>pay</string>
        <string>gst</string>
    </set>
    <set name="nothing" />
    <null name="gone" />
    <int name="plenty_theme_mode" value="-1" />
</map>
"#;

    #[test]
    fn reads_what_android_writes() {
        let p = read_prefs(PREFS).unwrap();
        assert_eq!(p["plenty_text_scale"], Pref::Float(1.15));
        assert_eq!(p["plenty_first_open"], Pref::Long(1_797_125_439_000));
        assert_eq!(
            p["note"],
            Pref::Text("Fish & chips <3 \"yum\" \nline😀".into())
        );
        assert_eq!(p["empty"], Pref::Text(String::new()));
        assert_eq!(p["empty2"], Pref::Text(String::new()));
        assert_eq!(p["plenty_bold"], Pref::Bool(true));
        assert_eq!(
            p["plenty_recent_tools"],
            Pref::Texts(vec!["gst".into(), "pay".into()])
        );
        assert_eq!(p["nothing"], Pref::Texts(vec![]));
        assert_eq!(p["plenty_theme_mode"], Pref::Int(-1));
        assert!(!p.contains_key("gone"));
        assert_eq!(read_prefs("<map />").unwrap().len(), 0);
        assert_eq!(p["plenty_theme_mode"].typed(), json!({"t": "i", "v": -1}));
    }

    #[test]
    fn never_crashes_on_nonsense() {
        let cut: Vec<&str> = (0..PREFS.len())
            .filter(|i| PREFS.is_char_boundary(*i))
            .map(|i| &PREFS[..i])
            .collect();
        for c in cut {
            let _ = read_prefs(c);
        }
        for bad in [
            "",
            "<list/>",
            "<map><int name=\"a\" value=\"x\"/></map>",
            "<map><int name=\"a\" value=\"99999999999\"/></map>",
            "<map><boolean name=\"a\" value=\"yes\"/></map>",
            "<map><float name=\"a\" value=\"NaN\"/></map>",
            "<map><string name=\"a\">a & b</string></map>",
            "<map><string>no name</string></map>",
            "<map><widget name=\"a\"/></map>",
            "<map><string name=\"a\">x<b/></string></map>",
        ] {
            assert!(read_prefs(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_settings_file_leaves_out_what_its_told() {
        let p = read_prefs(PREFS).unwrap();
        let f = settings_file(
            "org.plentysoftware.calculator",
            &[(MAIN_PREFS, &p)],
            |_, k| k == "note",
        );
        assert_eq!(f["plenty_settings"], 1);
        assert_eq!(f["Prefs"]["plenty_bold"], true);
        assert_eq!(f["Prefs"]["plenty_recent_tools"], json!(["gst", "pay"]));
        assert!(f["Prefs"].get("note").is_none());
    }

    #[test]
    fn reads_the_kotlin_bin() {
        let t = r#"[{"id":"a1","kind":"tape","title":"Tape 3","detail":"12 lines","at":1797125439000,"data":"{\"x\":1}"},
                    {"id":"a2","kind":"tape","at":1797125439001}]"#;
        let b = read_bin(t).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].data, "{\"x\":1}");
        assert_eq!(b[1].title, "");
        assert_eq!(read_bin("[]").unwrap(), vec![]);
        for bad in [
            "",
            "{}",
            "[{\"kind\":\"x\",\"at\":1}]",
            "[{\"id\":\"a\",\"kind\":\"x\"}]",
            "[1]",
        ] {
            assert!(read_bin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_an_old_apps_folder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("shared_prefs")).unwrap();
        std::fs::create_dir_all(d.path().join("files")).unwrap();
        std::fs::write(d.path().join("shared_prefs/Prefs.xml"), PREFS).unwrap();
        std::fs::write(d.path().join("shared_prefs/broken.xml"), "<map><int").unwrap();
        std::fs::write(d.path().join("files").join(BIN_FILE), "[]").unwrap();
        let left = read_left(d.path(), &[MAIN_PREFS, "broken", "missing"]);
        assert_eq!(left.prefs.len(), 1);
        assert_eq!(left.unreadable.len(), 1);
        assert_eq!(left.bin, Some(Ok(vec![])));
        // the old files are left as they were
        assert_eq!(
            std::fs::read_to_string(d.path().join("shared_prefs/Prefs.xml")).unwrap(),
            PREFS
        );
    }
}
