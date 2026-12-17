//! What a code holds (Plenty Code Scanner handover §8 "Content kinds"), tried in this order: Home Assistant tag,
//! Wi-Fi, vCard (2.1, 3.0, 4.0), MeCard, iCalendar `VEVENT`, `mailto:`/`MATMSG:`, `SMSTO:`/`sms:`, `tel:`,
//! `geo:`, GS1 Digital Link, a link (any scheme), a GS1 element string, an ISBN, a product number, text. And the
//! other way: each payload made from its fields, with Wi-Fi's escapes and vCard 3.0. Fields nobody reads are kept.
//! Plain text work: nothing here opens or fetches anything.
//!
//! ```
//! use plenty_codes::content::{read, Content};
//! match read("QR_CODE", "WIFI:S:Home\\;Net;T:WPA;P:pa55;;") {
//!     Content::Wifi(w) => assert_eq!((w.ssid.as_str(), w.password.as_str()), ("Home;Net", "pa55")),
//!     other => panic!("{other:?}"),
//! }
//! ```

use crate::gs1::{self, Element};

/// A Wi-Fi network.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wifi {
    /// The network's name.
    pub ssid: String,
    /// `WPA` (WPA2 or WPA3 too), `WEP`, `nopass`, or what the code said.
    pub security: String,
    /// The password ("" for none).
    pub password: String,
    /// A hidden network.
    pub hidden: bool,
    /// Fields we don't read (`E:`, `PH2:`, `R:`…), kept as `K:value` in their order.
    pub other: Vec<String>,
}

/// A contact (vCard or MeCard).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Contact {
    /// The name to show.
    pub name: String,
    /// Phone numbers.
    pub phones: Vec<String>,
    /// Email addresses.
    pub emails: Vec<String>,
    /// Work (organisation, and title after a comma when there is one).
    pub work: String,
    /// The address, one line.
    pub address: String,
    /// Web addresses.
    pub urls: Vec<String>,
    /// A note.
    pub note: String,
    /// Lines we don't read, as they were.
    pub other: Vec<String>,
}

/// A date and time from an event (as written; `utc` when it ended in `Z`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct When {
    /// The year.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23 (0 for a whole day).
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// A whole day, no time.
    pub all_day: bool,
    /// The time is UTC.
    pub utc: bool,
}

/// A calendar event.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Event {
    /// Its title.
    pub title: String,
    /// When it starts.
    pub start: Option<When>,
    /// When it ends.
    pub end: Option<When>,
    /// Where.
    pub place: String,
    /// The description.
    pub notes: String,
    /// Lines we don't read.
    pub other: Vec<String>,
}

/// An email to write.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Email {
    /// To.
    pub to: String,
    /// The subject.
    pub subject: String,
    /// The body.
    pub body: String,
}

/// A text message to send.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sms {
    /// The number.
    pub number: String,
    /// The message.
    pub body: String,
}

/// A place.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Place {
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
    /// A search or label (`?q=`).
    pub query: String,
}

/// What a code holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    /// A Home Assistant tag (`https://www.home-assistant.io/tag/<id>`).
    HaTag(String),
    /// A Wi-Fi network.
    Wifi(Wifi),
    /// A contact.
    Contact(Contact),
    /// An event.
    Event(Event),
    /// An email.
    Email(Email),
    /// A text message.
    Sms(Sms),
    /// A phone number.
    Phone(String),
    /// A place.
    Place(Place),
    /// A GS1 Digital Link (a product with its details; the address opens only when asked).
    DigitalLink(String, Vec<Element>),
    /// A link (any scheme).
    Link(String),
    /// A GS1 element string (a medicine, a carton).
    Gs1(Vec<Element>),
    /// A book's ISBN-13 (from an ISBN-10 too).
    Isbn(String),
    /// A product number (GTIN; UPC-E expanded to UPC-A).
    Product(String),
    /// Anything else.
    Text(String),
}

impl Content {
    /// The record's `content` word (handover §9): `link`, `wifi`, `contact`, `event`, `email`, `sms`, `phone`,
    /// `place`, `text`, `product`, `book`, `gs1`, `ha-tag`.
    pub fn key(&self) -> &'static str {
        match self {
            Content::HaTag(_) => "ha-tag",
            Content::Wifi(_) => "wifi",
            Content::Contact(_) => "contact",
            Content::Event(_) => "event",
            Content::Email(_) => "email",
            Content::Sms(_) => "sms",
            Content::Phone(_) => "phone",
            Content::Place(_) => "place",
            Content::DigitalLink(..) | Content::Gs1(_) => "gs1",
            Content::Link(_) => "link",
            Content::Isbn(_) => "book",
            Content::Product(_) => "product",
            Content::Text(_) => "text",
        }
    }
}

/// The address a Home Assistant tag starts with.
pub const HA_TAG: &str = "https://www.home-assistant.io/tag/";

/// Reads what a code holds. `format` is ZXing's name (`QR_CODE`, `EAN_13`…).
pub fn read(format: &str, text: &str) -> Content {
    let t = text.trim();
    let upper = t.get(..t.len().min(12)).unwrap_or("").to_ascii_uppercase();
    if let Some(id) = t.strip_prefix(HA_TAG) {
        let id = id.trim_end_matches('/');
        if !id.is_empty() && !id.contains(['/', '?', '#']) {
            return Content::HaTag(id.to_string());
        }
    }
    if upper.starts_with("WIFI:") {
        if let Some(w) = wifi(t) {
            return Content::Wifi(w);
        }
    }
    if upper.starts_with("BEGIN:VCARD") {
        return Content::Contact(vcard(t));
    }
    if upper.starts_with("MECARD:") {
        return Content::Contact(mecard(t));
    }
    if upper.starts_with("BEGIN:VEVENT") || upper.starts_with("BEGIN:VCALEN") {
        if let Some(e) = vevent(t) {
            return Content::Event(e);
        }
    }
    if upper.starts_with("MAILTO:") || upper.starts_with("MATMSG:") {
        return Content::Email(email(t));
    }
    if upper.starts_with("SMSTO:") || upper.starts_with("SMS:") || upper.starts_with("MMSTO:") {
        return Content::Sms(sms(t));
    }
    if upper.starts_with("TEL:") {
        return Content::Phone(t.get(4..).unwrap_or("").trim().to_string());
    }
    if upper.starts_with("GEO:") {
        if let Some(p) = geo(t) {
            return Content::Place(p);
        }
    }
    if let Some(e) = gs1::digital_link(t) {
        return Content::DigitalLink(t.to_string(), e);
    }
    if is_link(t) {
        return Content::Link(t.to_string());
    }
    if let Some(e) = gs1::element_string(text) {
        return Content::Gs1(e);
    }
    // GS1 DataMatrix and GS1-128 often come out without their symbology mark: an AI 00, 01 or 02 first
    if matches!(format, "DATA_MATRIX" | "CODE_128" | "QR_CODE")
        && t.len() >= 16
        && (t.starts_with("00") || t.starts_with("01") || t.starts_with("02"))
    {
        if let Some(e) = gs1::element_string(&format!("{}{t}", gs1::GS)) {
            return Content::Gs1(e);
        }
    }
    let digits = t.bytes().all(|b| b.is_ascii_digit());
    if digits {
        match (format, t.len()) {
            ("UPC_E", 6..=8) => {
                if let Some(a) = gs1::upce_to_upca(t) {
                    return Content::Product(a);
                }
            }
            (_, 13) if gs1::is_isbn13(t) && !t.starts_with("9790") => {
                return Content::Isbn(t.into())
            }
            (_, 8 | 12 | 13 | 14) if gs1::valid_gtin(t) && format != "QR_CODE" => {
                return Content::Product(t.to_string())
            }
            _ => {}
        }
    }
    // an ISBN-10 only when it says so: "ISBN", hyphens or an X (a bare ten digits is more often a phone number)
    let compact: String = t.chars().filter(|c| *c != '-' && *c != ' ').collect();
    let marked = compact.to_ascii_uppercase().starts_with("ISBN")
        || t.contains('-')
        || t.ends_with(['X', 'x']);
    if marked && compact.len() <= 15 {
        let bare = compact
            .get(4..)
            .filter(|_| compact.to_ascii_uppercase().starts_with("ISBN"));
        if let Some(isbn) = gs1::isbn10_to_13(bare.unwrap_or(&compact).trim_start_matches(':')) {
            return Content::Isbn(isbn);
        }
    }
    Content::Text(text.to_string())
}

/// Whether text is one link (a scheme and no spaces, or starting `www.`).
pub fn is_link(t: &str) -> bool {
    if t.is_empty() || t.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("www.") && lower.len() > 6 && lower.contains('.') {
        return true;
    }
    match t.split_once(':') {
        Some((scheme, rest)) => {
            let ok_scheme = scheme.len() >= 2
                && scheme
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
            ok_scheme
                && (rest.starts_with("//")
                    || !rest.is_empty() && !rest.bytes().all(|b| b.is_ascii_digit()))
        }
        None => false,
    }
}

// ---- Wi-Fi ----

fn split_unescaped(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            cur.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == sep {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if esc {
        cur.push('\\');
    }
    out.push(cur);
    out
}

/// Reads `WIFI:S:<name>;T:<WPA|WEP|nopass>;P:<password>;H:<true>;;` (fields in any order, `\;` `\,` `\:` `\\`
/// escapes, a quoted name or password unquoted).
pub fn wifi(text: &str) -> Option<Wifi> {
    let body = text.get(5..)?;
    let mut w = Wifi::default();
    for field in split_unescaped_keep(body) {
        if field.is_empty() {
            continue;
        }
        let Some((k, v)) = field.split_once(':') else {
            continue;
        };
        let v = unescape_wifi(v);
        match k.to_ascii_uppercase().as_str() {
            "S" => w.ssid = unquote(&v),
            "T" => w.security = v,
            "P" => w.password = unquote(&v),
            "H" => w.hidden = v.eq_ignore_ascii_case("true"),
            _ => w.other.push(format!("{k}:{v}")),
        }
    }
    (!w.ssid.is_empty()).then_some(w)
}

/// Fields split on unescaped `;`, escapes left in for the value to undo.
fn split_unescaped_keep(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            cur.push(c);
            esc = false;
            continue;
        }
        if c == '\\' {
            esc = true;
            cur.push(c);
        } else if c == ';' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

fn unescape_wifi(v: &str) -> String {
    split_unescaped(v, '\u{0}').concat()
}

fn unquote(v: &str) -> String {
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        v.get(1..v.len() - 1).unwrap_or(v).to_string()
    } else {
        v.to_string()
    }
}

fn escape_wifi(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Makes a Wi-Fi code's text (`security` `WPA`, `WEP` or `nopass`).
pub fn make_wifi(w: &Wifi) -> String {
    let sec = if w.security.is_empty() || w.password.is_empty() {
        "nopass"
    } else {
        w.security.as_str()
    };
    let mut s = format!("WIFI:T:{};S:{};", escape_wifi(sec), escape_wifi(&w.ssid));
    if sec != "nopass" {
        s.push_str(&format!("P:{};", escape_wifi(&w.password)));
    }
    if w.hidden {
        s.push_str("H:true;");
    }
    s.push(';');
    s
}

// ---- vCard and MeCard ----

fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let raw = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut qp_soft = false;
    for line in raw.split('\n') {
        if qp_soft {
            if let Some(last) = lines.last_mut() {
                last.push_str(line);
            }
        } else if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            if let Some(last) = lines.last_mut() {
                last.push_str(line.get(1..).unwrap_or(""));
            }
        } else {
            lines.push(line.to_string());
        }
        qp_soft = lines.last().is_some_and(|l| {
            l.to_ascii_uppercase().contains("QUOTED-PRINTABLE") && l.ends_with('=')
        });
        if qp_soft {
            if let Some(last) = lines.last_mut() {
                last.pop();
            }
        }
    }
    lines.into_iter().filter(|l| !l.trim().is_empty()).collect()
}

fn qp_decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'=' {
            if let Some(h) = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(h);
                i += 3;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn vunescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn vescape(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

/// Reads a vCard 2.1, 3.0 or 4.0.
pub fn vcard(text: &str) -> Contact {
    let mut c = Contact::default();
    let mut structured = String::new();
    for line in unfold(text) {
        let Some((left, value)) = line.split_once(':') else {
            continue;
        };
        let mut params = left.split(';');
        let prop = params.next().unwrap_or("");
        let prop = prop.rsplit('.').next().unwrap_or(prop).to_ascii_uppercase();
        let qp = left.to_ascii_uppercase().contains("QUOTED-PRINTABLE");
        let value = if qp {
            qp_decode(value)
        } else {
            value.to_string()
        };
        match prop.as_str() {
            "BEGIN" | "END" | "VERSION" => {}
            "FN" => c.name = vunescape(&value),
            "N" => {
                let parts: Vec<String> = split_unescaped(&value, ';')
                    .iter()
                    .map(|p| vunescape(p))
                    .collect();
                let g = |i: usize| parts.get(i).map(String::as_str).unwrap_or("");
                structured = [g(3), g(1), g(2), g(0), g(4)]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            "TEL" => c.phones.push(value.trim_start_matches("tel:").to_string()),
            "EMAIL" => c.emails.push(value),
            "ORG" => {
                let org = split_unescaped(&value, ';').join(", ");
                c.work = if c.work.is_empty() {
                    org
                } else {
                    format!("{org}, {}", c.work)
                };
            }
            "TITLE" => {
                c.work = if c.work.is_empty() {
                    vunescape(&value)
                } else {
                    format!("{}, {}", c.work, vunescape(&value))
                };
            }
            "ADR" => {
                c.address = split_unescaped(&value, ';')
                    .iter()
                    .map(|p| vunescape(p).trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            "URL" => c.urls.push(value),
            "NOTE" => c.note = vunescape(&value),
            _ => c.other.push(line.clone()),
        }
    }
    if c.name.is_empty() {
        c.name = structured;
    }
    c
}

/// Reads a MeCard (`MECARD:N:Smith,Jane;TEL:...;;`).
pub fn mecard(text: &str) -> Contact {
    let mut c = Contact::default();
    for field in split_unescaped_keep(text.get(7..).unwrap_or("")) {
        let Some((k, v)) = field.split_once(':') else {
            continue;
        };
        let v = unescape_wifi(v);
        match k.to_ascii_uppercase().as_str() {
            "N" => {
                c.name = match v.split_once(',') {
                    Some((last, first)) => format!("{} {}", first.trim(), last.trim()),
                    None => v,
                }
            }
            "TEL" => c.phones.push(v),
            "EMAIL" => c.emails.push(v),
            "ADR" => c.address = v.replace(',', ", ").replace(",  ", ", "),
            "ORG" => c.work = v,
            "URL" => c.urls.push(v),
            "NOTE" => c.note = v,
            "" => {}
            _ => c.other.push(field.clone()),
        }
    }
    c
}

/// Makes a vCard 3.0 (My card and contacts).
pub fn make_vcard(c: &Contact) -> String {
    let mut s = String::from("BEGIN:VCARD\r\nVERSION:3.0\r\n");
    let (first, last) = match c.name.rsplit_once(' ') {
        Some((f, l)) => (f, l),
        None => ("", c.name.as_str()),
    };
    s.push_str(&format!("N:{};{};;;\r\n", vescape(last), vescape(first)));
    s.push_str(&format!("FN:{}\r\n", vescape(&c.name)));
    for p in &c.phones {
        s.push_str(&format!("TEL;TYPE=CELL:{p}\r\n"));
    }
    for e in &c.emails {
        s.push_str(&format!("EMAIL:{e}\r\n"));
    }
    if !c.work.is_empty() {
        s.push_str(&format!("ORG:{}\r\n", vescape(&c.work)));
    }
    if !c.address.is_empty() {
        s.push_str(&format!("ADR:;;{};;;;\r\n", vescape(&c.address)));
    }
    for u in &c.urls {
        s.push_str(&format!("URL:{u}\r\n"));
    }
    if !c.note.is_empty() {
        s.push_str(&format!("NOTE:{}\r\n", vescape(&c.note)));
    }
    s.push_str("END:VCARD");
    s
}

// ---- Events ----

/// Reads an iCalendar date or date-time (`20261224`, `20261224T183000`, `…Z`).
pub fn when(v: &str) -> Option<When> {
    let v = v.trim();
    let n = |r: std::ops::Range<usize>| v.get(r).and_then(|s| s.parse::<u32>().ok());
    let (year, month, day) = (n(0..4)? as i32, n(4..6)? as u8, n(6..8)? as u8);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    if v.len() == 8 {
        return Some(When {
            year,
            month,
            day,
            all_day: true,
            ..When::default()
        });
    }
    if v.get(8..9) != Some("T") {
        return None;
    }
    let (hour, minute) = (n(9..11)? as u8, n(11..13)? as u8);
    (hour < 24 && minute < 60).then_some(When {
        year,
        month,
        day,
        hour,
        minute,
        all_day: false,
        utc: v.ends_with('Z'),
    })
}

/// Reads the first `VEVENT`.
pub fn vevent(text: &str) -> Option<Event> {
    let mut e = Event::default();
    let mut inside = !text.to_ascii_uppercase().contains("BEGIN:VEVENT");
    let mut seen = false;
    for line in unfold(text) {
        let Some((left, value)) = line.split_once(':') else {
            continue;
        };
        let prop = left.split(';').next().unwrap_or("").to_ascii_uppercase();
        match (prop.as_str(), value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VEVENT") => {
                inside = true;
                seen = true;
                continue;
            }
            ("END", "VEVENT") => break,
            ("BEGIN" | "END" | "VERSION" | "PRODID", _) => continue,
            _ => {}
        }
        if !inside {
            continue;
        }
        match prop.as_str() {
            "SUMMARY" => e.title = vunescape(value),
            "DTSTART" => e.start = when(value),
            "DTEND" => e.end = when(value),
            "LOCATION" => e.place = vunescape(value),
            "DESCRIPTION" => e.notes = vunescape(value),
            _ => e.other.push(line.clone()),
        }
    }
    (seen && (e.start.is_some() || !e.title.is_empty())).then_some(e)
}

fn when_text(w: &When) -> String {
    if w.all_day {
        format!("{:04}{:02}{:02}", w.year, w.month, w.day)
    } else {
        format!(
            "{:04}{:02}{:02}T{:02}{:02}00{}",
            w.year,
            w.month,
            w.day,
            w.hour,
            w.minute,
            if w.utc { "Z" } else { "" }
        )
    }
}

/// Makes an event code's text (a `VEVENT` in a `VCALENDAR`).
pub fn make_event(e: &Event) -> String {
    let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n");
    s.push_str(&format!("SUMMARY:{}\r\n", vescape(&e.title)));
    if let Some(w) = &e.start {
        let p = if w.all_day { ";VALUE=DATE" } else { "" };
        s.push_str(&format!("DTSTART{p}:{}\r\n", when_text(w)));
    }
    if let Some(w) = &e.end {
        let p = if w.all_day { ";VALUE=DATE" } else { "" };
        s.push_str(&format!("DTEND{p}:{}\r\n", when_text(w)));
    }
    if !e.place.is_empty() {
        s.push_str(&format!("LOCATION:{}\r\n", vescape(&e.place)));
    }
    if !e.notes.is_empty() {
        s.push_str(&format!("DESCRIPTION:{}\r\n", vescape(&e.notes)));
    }
    s.push_str("END:VEVENT\r\nEND:VCALENDAR");
    s
}

// ---- Email, text messages, places ----

fn query_pairs(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_ascii_lowercase(), gs1::pct_decode(v)))
        .collect()
}

fn email(t: &str) -> Email {
    let mut e = Email::default();
    if t.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("MATMSG:"))
    {
        for field in split_unescaped_keep(t.get(7..).unwrap_or("")) {
            if let Some((k, v)) = field.split_once(':') {
                let v = unescape_wifi(v);
                match k.to_ascii_uppercase().as_str() {
                    "TO" => e.to = v,
                    "SUB" => e.subject = v,
                    "BODY" => e.body = v,
                    _ => {}
                }
            }
        }
        return e;
    }
    let rest = t.get(7..).unwrap_or("");
    let (to, q) = rest.split_once('?').unwrap_or((rest, ""));
    e.to = gs1::pct_decode(to);
    for (k, v) in query_pairs(q) {
        match k.as_str() {
            "subject" => e.subject = v,
            "body" => e.body = v,
            "to" if e.to.is_empty() => e.to = v,
            _ => {}
        }
    }
    e
}

/// Makes a `mailto:` address.
pub fn make_email(e: &Email) -> String {
    let mut s = format!("mailto:{}", e.to.trim());
    let mut q = Vec::new();
    if !e.subject.is_empty() {
        q.push(format!("subject={}", pct_encode(&e.subject)));
    }
    if !e.body.is_empty() {
        q.push(format!("body={}", pct_encode(&e.body)));
    }
    if !q.is_empty() {
        s.push('?');
        s.push_str(&q.join("&"));
    }
    s
}

fn sms(t: &str) -> Sms {
    let (scheme, rest) = t.split_once(':').unwrap_or((t, ""));
    if scheme.eq_ignore_ascii_case("sms") {
        let (n, q) = rest.split_once('?').unwrap_or((rest, ""));
        let body = query_pairs(q)
            .into_iter()
            .find(|(k, _)| k == "body")
            .map(|(_, v)| v)
            .unwrap_or_default();
        return Sms {
            number: gs1::pct_decode(n),
            body,
        };
    }
    let (n, body) = rest.split_once(':').unwrap_or((rest, ""));
    Sms {
        number: n.to_string(),
        body: body.to_string(),
    }
}

/// Makes an `SMSTO:` code's text.
pub fn make_sms(s: &Sms) -> String {
    format!("SMSTO:{}:{}", s.number.trim(), s.body)
}

fn geo(t: &str) -> Option<Place> {
    let rest = t.get(4..)?;
    let (coords, q) = rest.split_once('?').unwrap_or((rest, ""));
    let mut it = coords.split(';').next()?.split(',');
    let lat: f64 = it.next()?.trim().parse().ok()?;
    let lon: f64 = it.next()?.trim().parse().ok()?;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let query = query_pairs(q)
        .into_iter()
        .find(|(k, _)| k == "q")
        .map(|(_, v)| v)
        .unwrap_or_default();
    Some(Place { lat, lon, query })
}

/// Makes a `geo:` address.
pub fn make_place(p: &Place) -> String {
    let mut s = format!("geo:{},{}", p.lat, p.lon);
    if !p.query.is_empty() {
        s.push_str(&format!("?q={}", pct_encode(&p.query)));
    }
    s
}

/// Makes a `tel:` address.
pub fn make_phone(n: &str) -> String {
    format!("tel:{}", n.trim().replace(' ', ""))
}

/// Percent-encodes everything but unreserved characters.
pub fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(f: &str, t: &str) -> &'static str {
        read(f, t).key()
    }

    #[test]
    fn kinds_in_the_handovers_order() {
        assert_eq!(
            kind("QR_CODE", "https://www.home-assistant.io/tag/abc-123"),
            "ha-tag"
        );
        assert_eq!(kind("QR_CODE", "WIFI:S:x;;"), "wifi");
        assert_eq!(kind("QR_CODE", "BEGIN:VCARD\nFN:A\nEND:VCARD"), "contact");
        assert_eq!(kind("QR_CODE", "MECARD:N:Smith,Jane;;"), "contact");
        assert_eq!(
            kind(
                "QR_CODE",
                "BEGIN:VEVENT\nSUMMARY:x\nDTSTART:20261224\nEND:VEVENT"
            ),
            "event"
        );
        assert_eq!(kind("QR_CODE", "mailto:a@b.au"), "email");
        assert_eq!(kind("QR_CODE", "SMSTO:0400000000:hi"), "sms");
        assert_eq!(kind("QR_CODE", "tel:+61400000000"), "phone");
        assert_eq!(kind("QR_CODE", "geo:-33.86,151.2"), "place");
        assert_eq!(
            kind("QR_CODE", "https://id.gs1.org/01/09300000000002"),
            "gs1"
        );
        assert_eq!(kind("QR_CODE", "https://example.com"), "link");
        assert_eq!(kind("QR_CODE", "intent://scan#Intent;end"), "link");
        assert_eq!(kind("QR_CODE", "www.example.com"), "link");
        assert_eq!(kind("DATA_MATRIX", "]d2010930000000000217270101"), "gs1");
        assert_eq!(kind("EAN_13", "9780306406157"), "book");
        assert_eq!(kind("EAN_13", "9300633000004"), "product");
        assert_eq!(kind("UPC_E", "01234565"), "product");
        assert_eq!(kind("QR_CODE", "0-306-40615-2"), "book");
        assert_eq!(kind("QR_CODE", "hello there"), "text");
        assert_eq!(kind("QR_CODE", "12:30"), "text");
        assert_eq!(kind("CODE_128", "1234"), "text");
    }

    #[test]
    fn wifi_both_ways_with_escapes() {
        let w = wifi(r#"WIFI:T:WPA;S:"My \;Net\\";P:p\:a\,ss;H:true;E:PEAP;;"#).unwrap();
        assert_eq!(w.ssid, "My ;Net\\");
        assert_eq!(w.password, "p:a,ss");
        assert!(w.hidden);
        assert_eq!(w.other, vec!["E:PEAP".to_string()]);
        let made = make_wifi(&w);
        let back = wifi(&made).unwrap();
        assert_eq!(
            (back.ssid, back.password, back.hidden),
            (w.ssid, w.password, true)
        );
        let open = make_wifi(&Wifi {
            ssid: "Cafe".into(),
            ..Wifi::default()
        });
        assert_eq!(open, "WIFI:T:nopass;S:Cafe;;");
        assert_eq!(wifi("WIFI:;"), None);
    }

    #[test]
    fn vcards_of_every_version() {
        let v21 = "BEGIN:VCARD\r\nVERSION:2.1\r\nN:Smith;Jane\r\nTEL;CELL:0400 000 000\r\nNOTE;ENCODING=QUOTED-PRINTABLE:Caf=C3=A9 =\r\nowner\r\nEND:VCARD";
        let c = vcard(v21);
        assert_eq!(c.name, "Jane Smith");
        assert_eq!(c.phones, vec!["0400 000 000"]);
        assert_eq!(c.note, "Café owner");
        let v3 = "BEGIN:VCARD\nVERSION:3.0\nFN:Jane Smith\nORG:Bluegum\nTITLE:Boss\nADR;TYPE=WORK:;;1 Main St;Hobart;TAS;7000;Australia\nEMAIL:j@x.au\nX-SOCIAL:@j\nEND:VCARD";
        let c = vcard(v3);
        assert_eq!(c.work, "Bluegum, Boss");
        assert_eq!(c.address, "1 Main St, Hobart, TAS, 7000, Australia");
        assert_eq!(c.other, vec!["X-SOCIAL:@j".to_string()]);
        let v4 = "BEGIN:VCARD\nVERSION:4.0\nFN:Jo\nTEL;VALUE=uri:tel:+61-3-0000\n 0000\nEND:VCARD";
        assert_eq!(vcard(v4).phones, vec!["+61-3-00000000"]);
        let made = make_vcard(&Contact {
            name: "Jane Smith".into(),
            phones: vec!["0400000000".into()],
            work: "A, B".into(),
            ..Contact::default()
        });
        let back = vcard(&made);
        assert_eq!(
            (back.name.as_str(), back.work.as_str()),
            ("Jane Smith", "A, B")
        );
    }

    #[test]
    fn mecards() {
        let c = mecard("MECARD:N:Smith,Jane;TEL:0400;EMAIL:j@x.au;NOTE:a\\;b;;");
        assert_eq!(c.name, "Jane Smith");
        assert_eq!(c.note, "a;b");
    }

    #[test]
    fn events_both_ways() {
        let e = vevent("BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Party\\, yes\nDTSTART:20261224T183000\nDTEND:20261224T230000Z\nLOCATION:Home\nEND:VEVENT\nEND:VCALENDAR").unwrap();
        assert_eq!(e.title, "Party, yes");
        assert_eq!(e.start.unwrap().hour, 18);
        assert!(e.end.unwrap().utc);
        let back = vevent(&make_event(&e)).unwrap();
        assert_eq!(back, e);
        assert!(when("20261224").unwrap().all_day);
        assert_eq!(when("20261324"), None);
    }

    #[test]
    fn email_sms_phone_place() {
        let e = email("mailto:a@b.au?subject=Hi%20there&body=Yes");
        assert_eq!(
            (e.to.as_str(), e.subject.as_str(), e.body.as_str()),
            ("a@b.au", "Hi there", "Yes")
        );
        let m = email("MATMSG:TO:a@b.au;SUB:S;BODY:B;;");
        assert_eq!(m.subject, "S");
        assert_eq!(read("QR_CODE", &make_email(&e)), Content::Email(e));
        assert_eq!(sms("SMSTO:0400:Hello: you").body, "Hello: you");
        assert_eq!(sms("sms:0400?body=Hi%21").body, "Hi!");
        let p = geo("geo:-42.88,147.33?q=Hobart").unwrap();
        assert_eq!(p.query, "Hobart");
        assert_eq!(geo("geo:100,0"), None);
        assert_eq!(make_phone("0400 000 000"), "tel:0400000000");
    }

    #[test]
    fn junk_never_panics() {
        for t in [
            "",
            "WIFI:",
            "BEGIN:VCARD",
            "MECARD:",
            "BEGIN:VEVENT",
            "mailto:",
            "SMSTO:",
            "geo:",
            "tel:",
            "😀",
            "\\",
            "WIFI:S:\\",
        ] {
            let _ = read("QR_CODE", t);
        }
    }
}
