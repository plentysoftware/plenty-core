//! Where's this number from? (Plenty Core 0.35.4, T12, on by default): a phone number's kind and where it's from,
//! worked out on the phone from the number alone. "Mobile · Australia", "Landline · London", "Free call ·
//! Australia", with the longer words for a number's page ("A mobile number from Australia. Worked out on this phone,
//! from the number alone.") and the number written the way its country writes it ("0491 570 156", "+61 491 570
//! 156").
//!
//! The data is libphonenumber's (github.com/google/libphonenumber, Apache-2.0; `data/SOURCE` says which release and
//! `data/LICENSE-libphonenumber` is its licence): every country's numbering (its calling code, prefixes, the pattern
//! of each kind of number and how numbers are written) and the places of landline ranges, in English. It is all
//! here, packed (`tools/numbers_data.py` makes it): about 1.2 MB for every country, inside [`NUMBERING_BUDGET`] and
//! [`PLACES_BUDGET`]. Nothing goes out: no lookup service, no carrier names, no crowd-sourced caller names. The
//! countries and numbers it can't do are in the README, each with why.
//!
//! ```
//! use plenty_numbers::{look_up, Kind};
//! // a made-up number (ACMA's range for drama and examples), seen on a phone in Australia
//! let n = look_up("0491 570 156", "AU").unwrap();
//! assert_eq!(n.kind, Kind::Mobile);
//! assert_eq!(n.line(), "Mobile · Australia");
//! assert_eq!(n.said(), "A mobile number from Australia. Worked out on this phone, from the number alone.");
//! assert_eq!((n.written(), n.international(), n.e164()), ("0491 570 156".into(), "+61 491 570 156".into(), "+61491570156".into()));
//! // Ofcom's London range for drama, on a phone in the UK: the place
//! assert_eq!(look_up("020 7946 0123", "GB").unwrap().line(), "Landline · London");
//! ```

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, OnceLock};

use regex::Regex;

/// The numbering, packed: one zlib stream of tab-separated lines (`tools/numbers_data.py`):
/// `R` id, calling code, main region for the code (1 or 0), name, national prefix, the prefix as it's taken off
/// (a pattern), what replaces it (with `$1`), the international prefix (a pattern), the leading digits that pick this
/// region among those sharing its code; then the region's `T` lines (a kind's letter and its pattern: `g` any
/// number, `f` landline, `m` mobile, `t` free call, `p` premium rate, `s` shared cost, `v` internet, `n` personal,
/// `a` pager, `u` company, `w` voicemail) and `F` lines (a pattern with groups, how it's written, the leading digits
/// it's for, the national prefix's rule, and how it's written from abroad: "-" the same, "NA" not at all).
const NUMBERING: &[u8] = include_bytes!("../data/numbering.z");

/// The places, packed: an index line ("61:0:9876 64:9876:512 …", each calling code's start and length after the
/// line), then one zlib stream per calling code of sorted "prefix|place" lines (the prefix after the code).
const PLACES: &[u8] = include_bytes!("../data/places.z");

/// The credit Settings › About shows in every app that uses this crate (libphonenumber's data is Apache-2.0:
/// `data/LICENSE-libphonenumber` and `data/NOTICE`). Added by itself the first time the data is read, and by
/// [`register_credit`], which an app calls as it starts so About shows it before any number is looked up.
pub const CREDIT: &str = "libphonenumber data (Google), Apache License 2.0";

/// Adds [`CREDIT`] to Settings › About's credits (`plenty_model::credits`); calling it again changes nothing.
pub fn register_credit() {
    plenty_model::credits::add(CREDIT);
}

/// The most the packed numbering may take (it's about 38 KB).
pub const NUMBERING_BUDGET: usize = 64 * 1024;
/// The most the packed places may take (about 1.1 MB for every country libphonenumber has places for).
pub const PLACES_BUDGET: usize = 1536 * 1024;

/// How the number's page says where the answer came from.
const WORKED_OUT: &str = "Worked out on this phone, from the number alone.";

/// Calling codes whose mobile numbers have places too (libphonenumber's geographical mobile countries: Mexico,
/// Argentina, Brazil, Indonesia and China).
const PLACED_MOBILES: &[&str] = &["52", "54", "55", "62", "86"];

/// The kind of number, from its country's numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A mobile.
    Mobile,
    /// A landline.
    Landline,
    /// Either: the country's landlines and mobiles look the same (the United States, Canada).
    LandlineOrMobile,
    /// A free call (1800 in Australia).
    FreeCall,
    /// A premium-rate number (1900).
    PremiumRate,
    /// A shared-cost number (13 and 1300).
    SharedCost,
    /// An internet phone number (VoIP).
    Internet,
    /// A personal number that follows the person.
    Personal,
    /// A pager.
    Pager,
    /// A company's number (a universal access number).
    Company,
    /// A voicemail number.
    Voicemail,
    /// A number from the country whose kind the numbering doesn't say (or that isn't one the country gives out).
    Unknown,
}

impl Kind {
    /// The kind in a word or two: "Mobile", "Landline", "Free call"; "" for [`Kind::Unknown`].
    pub fn word(self) -> &'static str {
        match self {
            Kind::Mobile => "Mobile",
            Kind::Landline => "Landline",
            Kind::LandlineOrMobile => "Landline or mobile",
            Kind::FreeCall => "Free call",
            Kind::PremiumRate => "Premium rate",
            Kind::SharedCost => "Shared cost",
            Kind::Internet => "Internet phone",
            Kind::Personal => "Personal number",
            Kind::Pager => "Pager",
            Kind::Company => "Company number",
            Kind::Voicemail => "Voicemail",
            Kind::Unknown => "",
        }
    }

    /// The kind as the start of a sentence: "A mobile number", "A landline".
    pub fn a(self) -> &'static str {
        match self {
            Kind::Mobile => "A mobile number",
            Kind::Landline => "A landline",
            Kind::LandlineOrMobile => "A landline or mobile number",
            Kind::FreeCall => "A free-call number",
            Kind::PremiumRate => "A premium-rate number",
            Kind::SharedCost => "A shared-cost number",
            Kind::Internet => "An internet phone number",
            Kind::Personal => "A personal number",
            Kind::Pager => "A pager number",
            Kind::Company => "A company number",
            Kind::Voicemail => "A voicemail number",
            Kind::Unknown => "A number",
        }
    }
}

/// What the number is and where it's from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Number {
    /// Its region: "AU", "GB"; "001" for an international service (satellite phones, international free calls).
    pub region: String,
    /// The region's name: "Australia", "United Kingdom"; "International" for "001".
    pub country: String,
    /// Its calling code, without the +: "61".
    pub code: String,
    /// The number after the calling code, digits only: "491570156".
    pub national: String,
    /// Its kind.
    pub kind: Kind,
    /// Its place in its country ("Brisbane", "London"), for a landline whose range the data places; None otherwise.
    pub place: Option<String>,
    /// It's from the phone's own country (the `home` it was looked up with).
    pub home: bool,
}

impl Number {
    /// The number as the world writes it to dial from anywhere: "+61491570156".
    pub fn e164(&self) -> String {
        format!("+{}{}", self.code, self.national)
    }

    /// The short line under a number in a list: "Mobile · Australia", "Landline · Brisbane". A number from the
    /// phone's own country shows its place when the data has one; a number from elsewhere shows its country. A
    /// number whose kind isn't known shows where it's from only ("Australia").
    pub fn line(&self) -> String {
        let place = match (&self.place, self.home) {
            (Some(p), true) => p.as_str(),
            _ => self.country.as_str(),
        };
        if self.kind == Kind::Unknown {
            place.to_string()
        } else {
            format!("{} · {place}", self.kind.word())
        }
    }

    /// The longer words for the number's page, under "Where's this number from": "A mobile number from Australia.
    /// Worked out on this phone, from the number alone." A placed number says its place and country ("A landline
    /// from London, United Kingdom.").
    pub fn said(&self) -> String {
        if self.region == "001" {
            return format!(
                "{}, not from any one country (an international service). {WORKED_OUT}",
                self.kind.a()
            );
        }
        let from = match &self.place {
            Some(p) => format!("{p}, {}", self.country),
            None => self.country.clone(),
        };
        format!("{} from {from}. {WORKED_OUT}", self.kind.a())
    }

    /// The number as its own country writes it: "0491 570 156", "(07) 5550 1234", "020 7946 0123". Digits only when
    /// the numbering has no way of writing it.
    pub fn written(&self) -> String {
        self.format(false).unwrap_or_else(|| self.national.clone())
    }

    /// The number as it's written from abroad: "+61 491 570 156". "+61 131144" for a number that can't be called
    /// from abroad (written as its country writes it, after the code).
    pub fn international(&self) -> String {
        self.format(true)
            .unwrap_or_else(|| format!("+{} {}", self.code, self.national))
    }

    fn format(&self, abroad: bool) -> Option<String> {
        let all = regions();
        let r = all
            .iter()
            .find(|r| r.id == self.region && r.code == self.code)?;
        // a region without its own ways of writing numbers uses its code's main region's (Canada uses the US's)
        let formats = if r.formats.is_empty() {
            &all.iter().find(|m| m.code == self.code && m.main)?.formats
        } else {
            &r.formats
        };
        let n = self.national.as_str();
        let f = formats.iter().find(|f| {
            (f.leading.is_empty() || starts(&f.leading, n).is_some()) && full(&f.pattern, n)
        })?;
        let caps = compiled(&f.pattern, true)?.captures(n)?;
        if abroad {
            let how = match f.abroad.as_str() {
                "NA" => return None,
                "-" | "" => f.how.as_str(),
                other => other,
            };
            return Some(format!("+{} {}", self.code, fill(how, &caps)));
        }
        let how = if f.rule.is_empty() {
            f.how.clone()
        } else {
            let rule = f.rule.replace("$NP", &r.prefix).replace("$FG", "$1");
            f.how.replacen("$1", &rule, 1)
        };
        Some(fill(&how, &caps))
    }
}

/// Looks up `number` as written ("0491 570 156", "+44 20 7946 0123", "0011 44 20 7946 0123") on a phone in `home`
/// (the phone's country, "AU"; a number without a + is read as one of its numbers, or with its international
/// prefix). None when it isn't a phone number any country has: no digits, or a calling code no one has.
pub fn look_up(number: &str, home: &str) -> Option<Number> {
    let all = regions();
    let (mut plus, mut d) = digits(number);
    if d.is_empty() {
        return None;
    }
    let mine = all
        .iter()
        .find(|r| r.id.eq_ignore_ascii_case(home) && r.id != "001");
    if !plus {
        // dialled with the home country's international prefix ("0011 44 …" in Australia)
        if let Some(h) = mine.filter(|h| !h.idd.is_empty()) {
            if let Some(end) = starts(&h.idd, &d) {
                let rest = d.get(end..).unwrap_or("");
                if !rest.is_empty() && !rest.starts_with('0') {
                    d = rest.to_string();
                    plus = true;
                }
            }
        }
    }
    if plus {
        let (code, national) = (1..=3).find_map(|k| {
            let cc = d.get(..k)?;
            all.iter()
                .any(|r| r.code == cc)
                .then(|| (cc.to_string(), d.get(k..).unwrap_or("").to_string()))
        })?;
        return found(all, &code, &national, home);
    }
    let h = mine?;
    let national = h.take_prefix(&d);
    // written with the home country's code but no + ("61491570156")
    if h.kind(&national).is_none() {
        if let Some(rest) = d.strip_prefix(h.code.as_str()) {
            let rest = h.take_prefix(rest);
            if h.kind(&rest).is_some() {
                return found(all, &h.code, &rest, home);
            }
        }
    }
    found(all, &h.code, &national, home)
}

/// The number's digits, and whether it starts with a + (before an extension or pause: "x", "ext", ",", ";", "#").
fn digits(text: &str) -> (bool, String) {
    let t = text.trim();
    let plus = t.starts_with('+') || t.starts_with('\u{FF0B}');
    let mut d = String::new();
    for c in t.chars() {
        if matches!(c, 'x' | 'X' | ',' | ';' | '#' | 'e' | 'E') && !d.is_empty() {
            break;
        }
        if c.is_ascii_digit() {
            d.push(c);
        }
    }
    (plus, d)
}

/// The region of `code` the national number belongs to (the main region first, then the others sharing the code,
/// each only for its leading digits), its kind and place.
fn found(all: &[Region], code: &str, national: &str, home: &str) -> Option<Number> {
    if national.is_empty() {
        return None;
    }
    let mut of: Vec<&Region> = all.iter().filter(|r| r.code == code).collect();
    of.sort_by_key(|r| !r.main);
    let known = of
        .iter()
        .filter(|r| r.leading.is_empty() || starts(&r.leading, national).is_some())
        .find_map(|r| {
            r.kind(national)
                .filter(|k| *k != Kind::Unknown)
                .map(|k| (*r, k))
        });
    let (region, kind) = match known {
        Some(k) => k,
        None => (*of.first()?, Kind::Unknown),
    };
    let placed = matches!(kind, Kind::Landline | Kind::LandlineOrMobile)
        || (kind == Kind::Mobile && PLACED_MOBILES.contains(&code));
    let place = if placed {
        place(code, national).filter(|p| *p != region.name)
    } else {
        None
    };
    Some(Number {
        region: region.id.clone(),
        country: region.name.clone(),
        code: code.to_string(),
        national: national.to_string(),
        kind,
        place,
        home: region.id.eq_ignore_ascii_case(home),
    })
}

/// One way of writing numbers.
#[derive(Debug, Clone)]
struct Format {
    pattern: String,
    how: String,
    leading: String,
    rule: String,
    abroad: String,
}

/// One region's numbering.
#[derive(Debug, Clone)]
struct Region {
    id: String,
    code: String,
    main: bool,
    name: String,
    prefix: String,
    for_parsing: String,
    transform: String,
    idd: String,
    leading: String,
    kinds: Vec<(char, String)>,
    formats: Vec<Format>,
}

impl Region {
    fn pattern(&self, letter: char) -> &str {
        self.kinds
            .iter()
            .find(|(k, _)| *k == letter)
            .map_or("", |(_, p)| p.as_str())
    }

    /// The kind of `national` here, in libphonenumber's order; Some(Unknown) for a number of the country's shape
    /// whose kind isn't said; None when it isn't one of this region's numbers at all.
    fn kind(&self, national: &str) -> Option<Kind> {
        if !full(self.pattern('g'), national) {
            return None;
        }
        let kinds = [
            ('p', Kind::PremiumRate),
            ('t', Kind::FreeCall),
            ('s', Kind::SharedCost),
            ('v', Kind::Internet),
            ('n', Kind::Personal),
            ('a', Kind::Pager),
            ('u', Kind::Company),
            ('w', Kind::Voicemail),
        ];
        if let Some((_, k)) = kinds.iter().find(|(c, _)| full(self.pattern(*c), national)) {
            return Some(*k);
        }
        Some(
            match (
                full(self.pattern('f'), national),
                full(self.pattern('m'), national),
            ) {
                (true, true) => Kind::LandlineOrMobile,
                (true, false) => Kind::Landline,
                (false, true) => Kind::Mobile,
                (false, false) => Kind::Unknown,
            },
        )
    }

    /// `digits` without the national prefix ("0491 570 156" → "491570156"), as libphonenumber takes it off: only
    /// when what's left is still one of the country's numbers, or the whole wasn't one.
    fn take_prefix(&self, digits: &str) -> String {
        let Some(re) = (!self.for_parsing.is_empty())
            .then(|| compiled(&self.for_parsing, false))
            .flatten()
        else {
            return digits.to_string();
        };
        let Some(caps) = re.captures(digits) else {
            return digits.to_string();
        };
        let end = caps.get(0).map_or(0, |m| m.end());
        let rest = digits.get(end..).unwrap_or("");
        let last = caps.len().saturating_sub(1);
        let out = if !self.transform.is_empty() && last > 0 && caps.get(last).is_some() {
            format!("{}{rest}", fill(&self.transform, &caps))
        } else {
            rest.to_string()
        };
        let any = self.pattern('g');
        if full(any, digits) && !full(any, &out) {
            digits.to_string()
        } else {
            out
        }
    }
}

/// `template` with `$1` to `$9` filled from `caps`.
fn fill(template: &str, caps: &regex::Captures<'_>) -> String {
    let mut out = String::with_capacity(template.len() + 8);
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            if let Some(d) = chars.peek().and_then(|d| d.to_digit(10)) {
                chars.next();
                if let Some(m) = usize::try_from(d).ok().and_then(|i| caps.get(i)) {
                    out.push_str(m.as_str());
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn inflate(packed: &[u8]) -> Option<String> {
    let mut out = String::new();
    flate2::read::ZlibDecoder::new(packed)
        .read_to_string(&mut out)
        .ok()?;
    Some(out)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn regions() -> &'static [Region] {
    static R: OnceLock<Vec<Region>> = OnceLock::new();
    R.get_or_init(|| {
        register_credit();
        inflate(NUMBERING).map(|t| parse(&t)).unwrap_or_default()
    })
}

fn parse(text: &str) -> Vec<Region> {
    let mut all: Vec<Region> = Vec::new();
    for line in text.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        let part = |i: usize| p.get(i).copied().unwrap_or("").to_string();
        match p.first().copied() {
            Some("R") => all.push(Region {
                id: part(1),
                code: part(2),
                main: part(3) == "1",
                name: part(4),
                prefix: part(5),
                for_parsing: part(6),
                transform: part(7),
                idd: part(8),
                leading: part(9),
                kinds: Vec::new(),
                formats: Vec::new(),
            }),
            Some("T") => {
                if let (Some(r), Some(letter)) = (all.last_mut(), part(1).chars().next()) {
                    r.kinds.push((letter, part(2)));
                }
            }
            Some("F") => {
                if let Some(r) = all.last_mut() {
                    r.formats.push(Format {
                        pattern: part(1),
                        how: part(2),
                        leading: part(3),
                        rule: part(4),
                        abroad: part(5),
                    });
                }
            }
            _ => {}
        }
    }
    all
}

/// Each pattern as it's been made, by its words and whether it must match all of the digits.
type Made = HashMap<(String, bool), Option<Regex>>;

/// The pattern made once (whole: it must match all of the digits; else only their start).
fn compiled(pattern: &str, whole: bool) -> Option<Regex> {
    static MADE: OnceLock<Mutex<Made>> = OnceLock::new();
    let mut made = lock(MADE.get_or_init(Mutex::default));
    made.entry((pattern.to_string(), whole))
        .or_insert_with(|| {
            let p = if whole {
                format!("^(?:{pattern})$")
            } else {
                format!("^(?:{pattern})")
            };
            Regex::new(&p).ok()
        })
        .clone()
}

fn full(pattern: &str, digits: &str) -> bool {
    !pattern.is_empty() && compiled(pattern, true).is_some_and(|r| r.is_match(digits))
}

/// Where the pattern's match at the start of `digits` ends, if it matches there.
fn starts(pattern: &str, digits: &str) -> Option<usize> {
    compiled(pattern, false)?.find(digits).map(|m| m.end())
}

/// The places of one calling code, unpacked ("prefix|place" lines, sorted); the last one looked at is kept.
fn places_of(code: &str) -> Option<String> {
    register_credit();
    let nl = PLACES.iter().position(|b| *b == b'\n')?;
    let head = std::str::from_utf8(PLACES.get(..nl)?).ok()?;
    let body = PLACES.get(nl + 1..)?;
    let (at, len) = head.split(' ').find_map(|e| {
        let mut p = e.split(':');
        if p.next()? != code {
            return None;
        }
        Some((
            p.next()?.parse::<usize>().ok()?,
            p.next()?.parse::<usize>().ok()?,
        ))
    })?;
    inflate(body.get(at..at.checked_add(len)?)?)
}

/// The place of the longest prefix of `national` under `code` that the data has.
fn place(code: &str, national: &str) -> Option<String> {
    static KEPT: Mutex<Option<(String, String)>> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    if kept.as_ref().map(|(c, _)| c.as_str()) != Some(code) {
        *kept = Some((code.to_string(), places_of(code)?));
    }
    let (_, text) = kept.as_ref()?;
    (1..=national.len())
        .rev()
        .find_map(|k| line_for(text, national.get(..k)?))
        .map(str::to_string)
}

/// The place for exactly `prefix` in sorted "prefix|place" lines, by halves.
fn line_for<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let b = text.as_bytes();
    let (mut lo, mut hi) = (0usize, b.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let start = b
            .get(..mid)?
            .iter()
            .rposition(|c| *c == b'\n')
            .map_or(0, |i| i + 1);
        let end = b
            .get(start..)?
            .iter()
            .position(|c| *c == b'\n')
            .map_or(b.len(), |i| start + i);
        let (p, name) = text.get(start..end)?.split_once('|')?;
        match p.cmp(prefix) {
            std::cmp::Ordering::Equal => return Some(name),
            std::cmp::Ordering::Less => lo = end + 1,
            std::cmp::Ordering::Greater => hi = start,
        }
    }
    None
}

/// Every region the numbering has ("AU", …, and "001" for each international service), with its name.
pub fn regions_known() -> Vec<(String, String)> {
    regions()
        .iter()
        .map(|r| (r.id.clone(), r.name.clone()))
        .collect()
}

/// Every calling code the places cover ("1", "7", "20", …).
pub fn codes_with_places() -> Vec<String> {
    let nl = PLACES.iter().position(|b| *b == b'\n').unwrap_or(0);
    let head = PLACES
        .get(..nl)
        .and_then(|h| std::str::from_utf8(h).ok())
        .unwrap_or("");
    head.split(' ')
        .filter_map(|e| e.split(':').next())
        .filter(|c| !c.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    // Made-up numbers only: ACMA's ranges for drama and examples (0491 570 156, 07 5550 1234, 1800 160 401),
    // Ofcom's (020 7946 0123) and the US's 555-01xx.

    #[test]
    fn australian_numbers_on_an_australian_phone() {
        for written in [
            "0491 570 156",
            "+61 491 570 156",
            "61491570156",
            "0491570156",
        ] {
            let n = look_up(written, "AU").unwrap();
            assert_eq!(
                (n.region.as_str(), n.kind),
                ("AU", Kind::Mobile),
                "{written}"
            );
            assert_eq!(n.national, "491570156", "{written}");
            assert_eq!(n.line(), "Mobile · Australia");
            assert!(n.home);
        }
        let l = look_up("(07) 5550 1234", "AU").unwrap();
        assert_eq!(l.kind, Kind::Landline);
        // the range for examples has no place in the data: the country
        assert_eq!(
            (l.place.clone(), l.line()),
            (None, "Landline · Australia".into())
        );
        assert_eq!(l.written(), "(07) 5550 1234");
        assert_eq!(l.international(), "+61 7 5550 1234");
        let free = look_up("1800 160 401", "AU").unwrap();
        assert_eq!(
            (free.kind, free.line()),
            (Kind::FreeCall, "Free call · Australia".into())
        );
        assert_eq!(free.written(), "1800 160 401");
        assert_eq!(
            free.said(),
            "A free-call number from Australia. Worked out on this phone, from the number alone."
        );
    }

    #[test]
    fn a_landline_shows_its_place_at_home_and_its_country_abroad() {
        let home = look_up("020 7946 0123", "GB").unwrap();
        assert_eq!(home.kind, Kind::Landline);
        assert_eq!(home.place.as_deref(), Some("London"));
        assert_eq!(home.line(), "Landline · London");
        assert_eq!(home.said(), "A landline from London, United Kingdom. Worked out on this phone, from the number alone.");
        assert_eq!(home.written(), "020 7946 0123");
        // from Australia, with Australia's international prefix or a +
        for written in ["0011 44 20 7946 0123", "+44 20 7946 0123"] {
            let away = look_up(written, "AU").unwrap();
            assert_eq!(away.line(), "Landline · United Kingdom", "{written}");
            assert_eq!(away.international(), "+44 20 7946 0123");
            assert!(!away.home);
        }
    }

    #[test]
    fn a_shared_calling_code_finds_its_region() {
        let us = look_up("+1 202 555 0123", "AU").unwrap();
        assert_eq!(
            (us.region.as_str(), us.kind),
            ("US", Kind::LandlineOrMobile)
        );
        assert_eq!(us.line(), "Landline or mobile · United States");
        let at_home = look_up("(202) 555-0123", "US").unwrap();
        assert_eq!(at_home.line(), "Landline or mobile · Washington D.C.");
        assert_eq!(at_home.written(), "(202) 555-0123");
    }

    #[test]
    fn what_isnt_a_number_is_nothing() {
        for not in ["", "hello", "+", "+999 123 4567"] {
            assert_eq!(look_up(not, "AU"), None, "{not}");
        }
        // a number of no kind the country gives out still says where it's from
        let odd = look_up("+61 9", "AU").unwrap();
        assert_eq!((odd.kind, odd.line()), (Kind::Unknown, "Australia".into()));
        assert_eq!(
            odd.said(),
            "A number from Australia. Worked out on this phone, from the number alone."
        );
    }

    #[test]
    fn an_extension_isnt_part_of_the_number() {
        let n = look_up("(07) 5550 1234 x 22", "AU").unwrap();
        assert_eq!(n.national, "755501234");
    }

    #[test]
    fn about_credits_the_data() {
        let _ = look_up("0491 570 156", "AU");
        assert!(plenty_model::credits::all().contains(&CREDIT));
        assert_eq!(CREDIT, "libphonenumber data (Google), Apache License 2.0");
    }

    #[test]
    fn it_stays_small() {
        assert!(
            NUMBERING.len() <= NUMBERING_BUDGET,
            "the numbering is {} bytes",
            NUMBERING.len()
        );
        assert!(
            PLACES.len() <= PLACES_BUDGET,
            "the places are {} bytes",
            PLACES.len()
        );
    }

    #[test]
    fn every_region_is_named_and_every_pattern_reads() {
        let all = regions();
        assert!(all.len() >= 250, "only {} regions", all.len());
        for r in all {
            assert!(!r.name.is_empty() && !r.code.is_empty(), "{}", r.id);
            for (letter, p) in &r.kinds {
                assert!(compiled(p, true).is_some(), "{} {letter}: {p}", r.id);
            }
            for f in &r.formats {
                assert!(
                    compiled(&f.pattern, true).is_some(),
                    "{}: {}",
                    r.id,
                    f.pattern
                );
            }
            for p in [&r.for_parsing, &r.idd, &r.leading] {
                assert!(
                    p.is_empty() || compiled(p, false).is_some(),
                    "{}: {p}",
                    r.id
                );
            }
        }
        let known = regions_known();
        assert!(known
            .iter()
            .any(|(id, name)| id == "AU" && name == "Australia"));
    }

    #[test]
    fn every_calling_codes_places_unpack_in_order() {
        let codes = codes_with_places();
        assert!(
            codes.len() >= 150,
            "only {} calling codes have places",
            codes.len()
        );
        let all = regions();
        for code in &codes {
            assert!(
                all.iter().any(|r| &r.code == code),
                "+{code} has places but no numbering"
            );
            let text = places_of(code).unwrap();
            let mut last = "";
            for line in text.lines() {
                let (p, name) = line.split_once('|').unwrap();
                assert!(p > last && !name.is_empty(), "+{code}: {line}");
                last = p;
            }
        }
        assert_eq!(
            line_for("2|Sydney\n3|Melbourne\n7|Brisbane\n", "7"),
            Some("Brisbane")
        );
        assert_eq!(line_for("2|Sydney\n3|Melbourne\n7|Brisbane\n", "4"), None);
        // a Brisbane range's prefix, as the data has it (after +61)
        assert_eq!(
            line_for(&places_of("61").unwrap(), "731023"),
            Some("Brisbane")
        );
        assert_eq!(places_of("0"), None);
    }
}
