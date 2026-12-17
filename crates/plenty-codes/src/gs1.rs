//! GS1 numbers, offline (Plenty Code Scanner handover §8): check digits for every GTIN length, UPC-E to UPC-A, ISBN-10
//! and ISBN-13 both ways, where a prefix was registered and what it's for, Application Identifiers in element strings
//! (FNC1, `]d2`, `]C1`, `]Q3`, brackets), dates with the DD 00 rule, and GS1 Digital Link addresses.
//!
//! ```
//! use plenty_codes::gs1;
//! assert_eq!(gs1::check_digit("930000000000"), Some(2));
//! assert!(gs1::valid_gtin("9300000000002"));
//! assert_eq!(gs1::isbn10_to_13("0306406152").as_deref(), Some("9780306406157"));
//! assert_eq!(gs1::prefix("9300000000002").map(|p| p.place), Some("Australia"));
//! ```

/// The date the prefix table was last checked against GS1's list.
pub const PREFIXES_CHECKED: &str = "2026-12-16";

/// The GS1 mod-10 check digit for the digits given (without their check digit). None unless all are digits.
pub fn check_digit(digits: &str) -> Option<u8> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    Some(((10 - sum % 10) % 10) as u8)
}

/// Whether `code` is a GTIN-8, -12, -13 or -14 with the right check digit.
pub fn valid_gtin(code: &str) -> bool {
    matches!(code.len(), 8 | 12 | 13 | 14) && check_ok(code)
}

/// Whether the last digit is the right check digit for the rest.
pub fn check_ok(code: &str) -> bool {
    match code.len().checked_sub(1) {
        Some(n) if n > 0 => {
            let (body, last) = code.split_at(n);
            check_digit(body).map(|d| char::from(b'0' + d).to_string()) == Some(last.to_string())
        }
        _ => false,
    }
}

/// What the check digit says about a number someone typed (Check a barcode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckDigit {
    /// "Check digit's right".
    Right,
    /// "Check digit's wrong: it should be 5".
    Wrong(u8),
    /// "Needs a check digit: 5" (one digit short of a full length).
    Needs(u8),
}

/// The check-digit state of a typed number: right, wrong (with the right one), or needing one.
pub fn check_state(code: &str) -> Option<CheckDigit> {
    if !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match code.len() {
        7 | 11 | 12 if code.len() != 12 || !check_ok(code) => {
            // 12 digits could be a full UPC-A or an EAN-13 without its check digit: a right UPC-A wins
            check_digit(code).map(CheckDigit::Needs)
        }
        8 | 12 | 13 | 14 => {
            let body = code.get(..code.len() - 1)?;
            let d = check_digit(body)?;
            Some(if check_ok(code) {
                CheckDigit::Right
            } else {
                CheckDigit::Wrong(d)
            })
        }
        _ => None,
    }
}

/// UPC-E (8 digits: number system, six, check; or 7 without the check; or the six alone) expanded to its UPC-A.
pub fn upce_to_upca(upce: &str) -> Option<String> {
    if !upce.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (ns, six) = match upce.len() {
        6 => ("0", upce),
        7 | 8 => (upce.get(..1)?, upce.get(1..7)?),
        _ => return None,
    };
    if ns != "0" && ns != "1" {
        return None;
    }
    let d: Vec<char> = six.chars().collect();
    let g = |i: usize| d.get(i).copied().unwrap_or('0');
    let body: String = match g(5) {
        '0' | '1' | '2' => format!("{}{}{}0000{}{}{}", g(0), g(1), g(5), g(2), g(3), g(4)),
        '3' => format!("{}{}{}00000{}{}", g(0), g(1), g(2), g(3), g(4)),
        '4' => format!("{}{}{}{}00000{}", g(0), g(1), g(2), g(3), g(4)),
        _ => format!("{}{}{}{}{}0000{}", g(0), g(1), g(2), g(3), g(4), g(5)),
    };
    let eleven = format!("{ns}{body}");
    let check = check_digit(&eleven)?;
    let full = format!("{eleven}{check}");
    if upce.len() == 8 && upce.get(7..8) != full.get(11..12) {
        return None;
    }
    Some(full)
}

/// ISBN-10 (with `X`, hyphens and spaces allowed) to ISBN-13 (978).
pub fn isbn10_to_13(isbn: &str) -> Option<String> {
    let s: String = isbn.chars().filter(|c| *c != '-' && *c != ' ').collect();
    if s.len() != 10 || !isbn10_ok(&s) {
        return None;
    }
    let body = format!("978{}", s.get(..9)?);
    let d = check_digit(&body)?;
    Some(format!("{body}{d}"))
}

/// ISBN-13 starting 978 back to ISBN-10.
pub fn isbn13_to_10(isbn: &str) -> Option<String> {
    let s: String = isbn.chars().filter(|c| *c != '-' && *c != ' ').collect();
    if s.len() != 13 || !s.starts_with("978") || !check_ok(&s) {
        return None;
    }
    let nine = s.get(3..12)?;
    let sum: u32 = nine
        .bytes()
        .enumerate()
        .map(|(i, b)| (10 - i as u32) * u32::from(b - b'0'))
        .sum();
    let c = (11 - sum % 11) % 11;
    Some(format!(
        "{nine}{}",
        if c == 10 {
            "X".to_string()
        } else {
            c.to_string()
        }
    ))
}

/// Whether ten characters make a right ISBN-10.
pub fn isbn10_ok(s: &str) -> bool {
    if s.len() != 10 {
        return false;
    }
    let mut sum = 0u32;
    for (i, c) in s.chars().enumerate() {
        let v = match (i, c) {
            (9, 'X' | 'x') => 10,
            (_, d) if d.is_ascii_digit() => d.to_digit(10).unwrap_or(0),
            _ => return false,
        };
        sum += (10 - i as u32) * v;
    }
    sum.is_multiple_of(11)
}

/// Whether a 13-digit code is a book (ISBN, 978 or 979, but not 979-0 sheet music).
pub fn is_isbn13(code: &str) -> bool {
    code.len() == 13 && (code.starts_with("978") || code.starts_with("979")) && check_ok(code)
}

/// What a prefix is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// "A product sold in shops".
    Product,
    /// "A book (ISBN)".
    Book,
    /// "A magazine or newspaper (ISSN)".
    Serial,
    /// "A coupon".
    Coupon,
    /// "For use inside a shop only".
    InShop,
    /// "For use inside a company only".
    Restricted,
    /// "A refund receipt".
    Refund,
}

/// Where a number's prefix was registered and what it's for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefix {
    /// The three digits looked at (`"930"`).
    pub digits: [u8; 3],
    /// "Australia", or a GS1 office's place ("" for in-shop numbers, books and coupons).
    pub place: &'static str,
    /// What it's for.
    pub used_for: Use,
}

/// Prefix ranges (first three digits of a GTIN-13), GS1's list as checked on [`PREFIXES_CHECKED`].
const TABLE: &[(u16, u16, &str)] = &[
    (0, 19, "United States and Canada"),
    (30, 39, "United States"),
    (60, 139, "United States and Canada"),
    (300, 379, "France and Monaco"),
    (380, 380, "Bulgaria"),
    (383, 383, "Slovenia"),
    (385, 385, "Croatia"),
    (387, 387, "Bosnia and Herzegovina"),
    (389, 389, "Montenegro"),
    (390, 390, "Kosovo"),
    (400, 440, "Germany"),
    (450, 459, "Japan"),
    (460, 469, "Russia"),
    (470, 470, "Kyrgyzstan"),
    (471, 471, "Taiwan"),
    (474, 474, "Estonia"),
    (475, 475, "Latvia"),
    (476, 476, "Azerbaijan"),
    (477, 477, "Lithuania"),
    (478, 478, "Uzbekistan"),
    (479, 479, "Sri Lanka"),
    (480, 480, "the Philippines"),
    (481, 481, "Belarus"),
    (482, 482, "Ukraine"),
    (483, 483, "Turkmenistan"),
    (484, 484, "Moldova"),
    (485, 485, "Armenia"),
    (486, 486, "Georgia"),
    (487, 487, "Kazakhstan"),
    (488, 488, "Tajikistan"),
    (489, 489, "Hong Kong"),
    (490, 499, "Japan"),
    (500, 509, "the United Kingdom"),
    (520, 521, "Greece"),
    (528, 528, "Lebanon"),
    (529, 529, "Cyprus"),
    (530, 530, "Albania"),
    (531, 531, "North Macedonia"),
    (535, 535, "Malta"),
    (539, 539, "Ireland"),
    (540, 549, "Belgium and Luxembourg"),
    (560, 560, "Portugal"),
    (569, 569, "Iceland"),
    (570, 579, "Denmark"),
    (590, 590, "Poland"),
    (594, 594, "Romania"),
    (599, 599, "Hungary"),
    (600, 601, "South Africa"),
    (603, 603, "Ghana"),
    (604, 604, "Senegal"),
    (608, 608, "Bahrain"),
    (609, 609, "Mauritius"),
    (611, 611, "Morocco"),
    (613, 613, "Algeria"),
    (615, 615, "Nigeria"),
    (616, 616, "Kenya"),
    (618, 618, "Côte d'Ivoire"),
    (619, 619, "Tunisia"),
    (620, 620, "Tanzania"),
    (621, 621, "Syria"),
    (622, 622, "Egypt"),
    (623, 623, "Brunei"),
    (624, 624, "Libya"),
    (625, 625, "Jordan"),
    (626, 626, "Iran"),
    (627, 627, "Kuwait"),
    (628, 628, "Saudi Arabia"),
    (629, 629, "the United Arab Emirates"),
    (630, 630, "Qatar"),
    (640, 649, "Finland"),
    (690, 699, "China"),
    (700, 709, "Norway"),
    (729, 729, "Israel"),
    (730, 739, "Sweden"),
    (740, 740, "Guatemala"),
    (741, 741, "El Salvador"),
    (742, 742, "Honduras"),
    (743, 743, "Nicaragua"),
    (744, 744, "Costa Rica"),
    (745, 745, "Panama"),
    (746, 746, "the Dominican Republic"),
    (750, 750, "Mexico"),
    (754, 755, "Canada"),
    (759, 759, "Venezuela"),
    (760, 769, "Switzerland and Liechtenstein"),
    (770, 771, "Colombia"),
    (773, 773, "Uruguay"),
    (775, 775, "Peru"),
    (777, 777, "Bolivia"),
    (778, 779, "Argentina"),
    (780, 780, "Chile"),
    (784, 784, "Paraguay"),
    (786, 786, "Ecuador"),
    (789, 790, "Brazil"),
    (800, 839, "Italy"),
    (840, 849, "Spain and Andorra"),
    (850, 850, "Cuba"),
    (858, 858, "Slovakia"),
    (859, 859, "Czechia"),
    (860, 860, "Serbia"),
    (865, 865, "Mongolia"),
    (867, 867, "North Korea"),
    (868, 869, "Türkiye"),
    (870, 879, "the Netherlands"),
    (880, 880, "South Korea"),
    (883, 883, "Myanmar"),
    (884, 884, "Cambodia"),
    (885, 885, "Thailand"),
    (888, 888, "Singapore"),
    (890, 890, "India"),
    (893, 893, "Vietnam"),
    (896, 896, "Pakistan"),
    (899, 899, "Indonesia"),
    (900, 919, "Austria"),
    (930, 939, "Australia"),
    (940, 949, "New Zealand"),
    (955, 955, "Malaysia"),
    (958, 958, "Macau"),
];

fn three(d: &str) -> Option<[u8; 3]> {
    let b = d.as_bytes();
    let get = |i: usize| b.get(i).filter(|c| c.is_ascii_digit()).map(|c| c - b'0');
    Some([get(0)?, get(1)?, get(2)?])
}

/// Where a GTIN's prefix was registered and what it's for. EAN-13 and GTIN-14 (after its first digit) by their
/// first three digits, UPC-A as an EAN-13 with a 0 in front, EAN-8 by its own first three.
pub fn prefix(code: &str) -> Option<Prefix> {
    if !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let thirteen = match code.len() {
        12 => format!("0{code}"),
        13 => code.to_string(),
        14 => code.get(1..)?.to_string(),
        8 => {
            let d = three(code)?;
            if d[0] == 0 || d[0] == 2 {
                return Some(Prefix {
                    digits: d,
                    place: "",
                    used_for: Use::InShop,
                });
            }
            code.to_string()
        }
        _ => return None,
    };
    let digits = three(&thirteen)?;
    let n = u16::from(digits[0]) * 100 + u16::from(digits[1]) * 10 + u16::from(digits[2]);
    let (place, used_for) = match n {
        20..=29 | 40..=49 => ("", Use::Restricted),
        50..=59 | 981..=984 | 990..=999 => ("", Use::Coupon),
        200..=299 => ("", Use::InShop),
        977 => ("", Use::Serial),
        978 | 979 => ("", Use::Book),
        980 => ("", Use::Refund),
        _ => match TABLE.iter().find(|(lo, hi, _)| (*lo..=*hi).contains(&n)) {
            Some((_, _, p)) => (*p, Use::Product),
            None => return None,
        },
    };
    Some(Prefix {
        digits,
        place,
        used_for,
    })
}

/// A date from a GS1 code (YYMMDD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    /// The full year.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31 (DD 00 already turned into the month's last day).
    pub day: u8,
}

fn month_days(year: i32, month: u8) -> u8 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// YYMMDD to a date, the century by GS1's rule (General Specifications 7.12) from `this_year`: 51 to 99 years ahead
/// means last century, 50 to 99 years back means next century. DD 00 is the month's last day.
pub fn date(yymmdd: &str, this_year: i32) -> Option<Date> {
    if yymmdd.len() != 6 || !yymmdd.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num = |r: std::ops::Range<usize>| yymmdd.get(r).and_then(|s| s.parse::<i32>().ok());
    let (yy, mm, dd) = (num(0..2)?, num(2..4)?, num(4..6)?);
    if !(1..=12).contains(&mm) {
        return None;
    }
    let cur = this_year.rem_euclid(100);
    let century = this_year - cur;
    let diff = yy - cur;
    let year = if (51..=99).contains(&diff) {
        century - 100 + yy
    } else if (-99..=-50).contains(&diff) {
        century + 100 + yy
    } else {
        century + yy
    };
    let month = mm as u8;
    let last = month_days(year, month);
    let day = if dd == 0 { last } else { dd as u8 };
    (day <= last).then_some(Date { year, month, day })
}

/// What an Application Identifier means, for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    /// 00: the shipping container's number (SSCC).
    Sscc,
    /// 01: the product number (GTIN).
    Gtin,
    /// 02: the product number of what's inside.
    Contents,
    /// 10: batch or lot.
    Batch,
    /// 11: made on.
    MadeOn,
    /// 12: due.
    Due,
    /// 13: packed on.
    PackedOn,
    /// 15: best before.
    BestBefore,
    /// 16: sell by.
    SellBy,
    /// 17: use by.
    UseBy,
    /// 20: variant.
    Variant,
    /// 21: serial number.
    Serial,
    /// 22: consumer product variant.
    ProductVariant,
    /// 30, 37: how many.
    Count,
    /// 310n to 369n: a weight or measure, with its decimals applied.
    Measure,
    /// 390n to 393n: an amount or price, with its decimals applied.
    Price,
    /// 400: order number.
    Order,
    /// 410 to 417: a location number (GLN).
    Location,
    /// 422: made in (a country's ISO number).
    MadeIn,
    /// 7003: use by, with a time.
    UseByTime,
    /// 8200: the product's web page.
    ProductPage,
    /// Anything else (kept as read).
    Other,
}

/// One element of a GS1 element string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The Application Identifier (`"01"`, `"3103"`).
    pub ai: String,
    /// The value as read.
    pub value: String,
    /// What it means.
    pub meaning: Meaning,
}

impl Element {
    /// The date for a date AI (11, 12, 13, 15, 16, 17; 7003's first six digits).
    pub fn date(&self, this_year: i32) -> Option<Date> {
        match self.meaning {
            Meaning::MadeOn
            | Meaning::Due
            | Meaning::PackedOn
            | Meaning::BestBefore
            | Meaning::SellBy
            | Meaning::UseBy
            | Meaning::UseByTime => date(self.value.get(..6)?, this_year),
            _ => None,
        }
    }

    /// The decimal places for 310n to 369n and 390n to 395n (the AI's fourth digit).
    pub fn decimals(&self) -> Option<u32> {
        matches!(self.meaning, Meaning::Measure | Meaning::Price)
            .then(|| self.ai.get(3..4)?.parse().ok())
            .flatten()
    }

    /// A weight, measure or price as a decimal string ("1.250").
    pub fn number(&self) -> Option<String> {
        let d = self.decimals()? as usize;
        let digits = if self.ai.starts_with("393") {
            self.value.get(3..)?
        } else {
            self.value.as_str()
        };
        if d == 0 || digits.len() <= d {
            return Some(digits.trim_start_matches('0').to_string()).map(|s| {
                if s.is_empty() {
                    "0".into()
                } else {
                    s
                }
            });
        }
        let (a, b) = digits.split_at(digits.len() - d);
        let a = a.trim_start_matches('0');
        Some(format!("{}.{b}", if a.is_empty() { "0" } else { a }))
    }
}

fn ai_len(s: &str) -> Option<usize> {
    let two = s.get(..2)?;
    Some(match two {
        "00" | "01" | "02" | "03" | "04" | "10" | "11" | "12" | "13" | "15" | "16" | "17"
        | "20" | "21" | "22" | "30" | "37" => 2,
        "90" | "91" | "92" | "93" | "94" | "95" | "96" | "97" | "98" | "99" => 2,
        "31" | "32" | "33" | "34" | "35" | "36" | "39" | "43" | "70" | "72" | "80" | "81"
        | "82" => 4,
        _ => 3,
    })
}

/// The fixed length of an AI's value, when it has one.
fn fixed(ai: &str) -> Option<usize> {
    Some(match ai {
        "00" => 18,
        "01" | "02" | "03" => 14,
        "04" => 16,
        "11" | "12" | "13" | "15" | "16" | "17" => 6,
        "20" => 2,
        "422" | "424" | "426" => 3,
        "7003" => 10,
        a if a.len() == 3 && ("410"..="417").contains(&a) => 13,
        a if a.len() == 4 && ("3100"..="3699").contains(&a) => 6,
        _ => return None,
    })
}

fn meaning(ai: &str) -> Meaning {
    match ai {
        "00" => Meaning::Sscc,
        "01" => Meaning::Gtin,
        "02" => Meaning::Contents,
        "10" => Meaning::Batch,
        "11" => Meaning::MadeOn,
        "12" => Meaning::Due,
        "13" => Meaning::PackedOn,
        "15" => Meaning::BestBefore,
        "16" => Meaning::SellBy,
        "17" => Meaning::UseBy,
        "20" => Meaning::Variant,
        "21" => Meaning::Serial,
        "22" => Meaning::ProductVariant,
        "30" | "37" => Meaning::Count,
        "400" => Meaning::Order,
        "422" => Meaning::MadeIn,
        "7003" => Meaning::UseByTime,
        "8200" => Meaning::ProductPage,
        a if a.len() == 3 && ("410"..="417").contains(&a) => Meaning::Location,
        a if a.len() == 4 && ("3100"..="3699").contains(&a) => Meaning::Measure,
        a if a.len() == 4 && ("3900"..="3939").contains(&a) => Meaning::Price,
        _ => Meaning::Other,
    }
}

/// The group separator (FNC1 inside an element string).
pub const GS: char = '\u{1d}';

/// Reads a GS1 element string: `]d2`, `]C1`, `]Q3`, `]e0` or a leading FNC1 (GS) then AIs and values, variable
/// values ended by GS; or the bracketed form people type, `(01)09300000000002(17)270101`. None unless it reads
/// cleanly from end to end with a GTIN, SSCC or a date in it (so ordinary numbers and words don't turn into GS1).
pub fn element_string(text: &str) -> Option<Vec<Element>> {
    let t = text.trim_end_matches(['\r', '\n']);
    if t.starts_with('(') {
        return bracketed(t);
    }
    let body = ["]d2", "]C1", "]Q3", "]e0", "]J1"]
        .iter()
        .find_map(|p| t.strip_prefix(p))
        .or_else(|| t.strip_prefix(GS))?;
    let mut out = Vec::new();
    let mut rest = body.trim_start_matches(GS);
    while !rest.is_empty() {
        let n = ai_len(rest)?;
        let ai = rest.get(..n)?;
        if !ai.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        rest = rest.get(n..)?;
        let value = match fixed(ai) {
            Some(len) => {
                let v = rest.get(..len)?;
                rest = rest.get(len..)?.trim_start_matches(GS);
                v
            }
            None => {
                let end = rest.find(GS).unwrap_or(rest.len());
                let v = rest.get(..end)?;
                rest = rest.get(end..)?.trim_start_matches(GS);
                v
            }
        };
        if value.is_empty() || value.len() > 90 {
            return None;
        }
        out.push(Element {
            ai: ai.to_string(),
            value: value.to_string(),
            meaning: meaning(ai),
        });
    }
    sensible(out)
}

fn bracketed(t: &str) -> Option<Vec<Element>> {
    let mut out = Vec::new();
    let mut rest = t;
    while let Some(r) = rest.strip_prefix('(') {
        let (ai, r) = r.split_once(')')?;
        if !(2..=4).contains(&ai.len()) || !ai.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let end = r.find('(').unwrap_or(r.len());
        let value = r.get(..end)?;
        if value.is_empty() || fixed(ai).is_some_and(|l| l != value.len()) {
            return None;
        }
        out.push(Element {
            ai: ai.to_string(),
            value: value.to_string(),
            meaning: meaning(ai),
        });
        rest = r.get(end..)?;
    }
    if !rest.is_empty() {
        return None;
    }
    sensible(out)
}

fn sensible(out: Vec<Element>) -> Option<Vec<Element>> {
    let gtins_ok = out
        .iter()
        .filter(|e| matches!(e.meaning, Meaning::Gtin | Meaning::Contents | Meaning::Sscc))
        .all(|e| check_ok(&e.value));
    let has_key = out.iter().any(|e| {
        matches!(
            e.meaning,
            Meaning::Gtin
                | Meaning::Contents
                | Meaning::Sscc
                | Meaning::UseBy
                | Meaning::BestBefore
        )
    });
    (!out.is_empty() && gtins_ok && has_key).then_some(out)
}

/// The GTIN-14 in AI 01 turned into the shortest GTIN people know (`09300000000002` → `9300000000002`).
pub fn short_gtin(gtin14: &str) -> String {
    let t = gtin14.trim_start_matches('0');
    match t.len() {
        0..=8 if gtin14.len() == 14 && gtin14.starts_with("000000") => {
            gtin14.get(6..).unwrap_or(gtin14).to_string()
        }
        9..=12 => gtin14.get(2..).unwrap_or(gtin14).to_string(),
        13 => t.to_string(),
        _ => gtin14.to_string(),
    }
}

/// Reads a GS1 Digital Link: an `https` address whose path holds `/01/<gtin>` (with `/10/`, `/21/`, `/22/` after
/// it, and AIs like `17=` in the query). The elements come out as an element string's would.
pub fn digital_link(address: &str) -> Option<Vec<Element>> {
    let rest = address.trim().strip_prefix("https://")?;
    let (host_path, query) = match rest.split_once('?') {
        Some((a, q)) => (a, q.split('#').next().unwrap_or("")),
        None => (rest.split('#').next().unwrap_or(rest), ""),
    };
    let path = host_path.split_once('/')?.1;
    let parts: Vec<&str> = path.split('/').collect();
    let start = parts.iter().position(|p| *p == "01")?;
    let mut out = Vec::new();
    let mut i = start;
    while let (Some(ai), Some(v)) = (parts.get(i), parts.get(i + 1)) {
        if !matches!(*ai, "01" | "10" | "21" | "22" | "235") || v.is_empty() {
            break;
        }
        let value = pct_decode(v);
        let value = if *ai == "01" && value.len() < 14 {
            format!("{value:0>14}")
        } else {
            value
        };
        out.push(Element {
            ai: ai.to_string(),
            meaning: meaning(ai),
            value,
        });
        i += 2;
    }
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        if let Some((k, v)) = pair.split_once('=') {
            if (2..=4).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_digit()) && !v.is_empty()
            {
                out.push(Element {
                    ai: k.to_string(),
                    meaning: meaning(k),
                    value: pct_decode(v),
                });
            }
        }
    }
    let gtin = out.first()?;
    (gtin.meaning == Meaning::Gtin && gtin.value.len() == 14 && check_ok(&gtin.value))
        .then_some(out)
}

/// Percent-decoding for small parts of addresses (bad escapes are kept as typed).
pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'%' {
            let hex = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(v) = hex {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if c == b'+' { b' ' } else { c });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_digits_for_every_length() {
        assert_eq!(check_digit("9300633"), Some(0));
        assert!(check_ok("96385074"));
        assert!(valid_gtin("036000291452")); // UPC-A
        assert!(valid_gtin("9780306406157")); // EAN-13
        assert!(valid_gtin("10012345678902")); // GTIN-14
        assert!(!valid_gtin("9780306406158"));
        assert_eq!(check_digit("x12"), None);
        assert_eq!(check_digit(""), None);
    }

    #[test]
    fn typed_numbers_say_how_their_check_digit_is() {
        assert_eq!(check_state("9780306406157"), Some(CheckDigit::Right));
        assert_eq!(check_state("9780306406150"), Some(CheckDigit::Wrong(7)));
        assert_eq!(check_state("978030640615"), Some(CheckDigit::Needs(7)));
        assert_eq!(check_state("036000291452"), Some(CheckDigit::Right));
        assert_eq!(check_state("abc"), None);
    }

    #[test]
    fn upc_e_expands() {
        assert_eq!(upce_to_upca("01234565").as_deref(), Some("012345000065"));
        assert_eq!(upce_to_upca("0123456").as_deref(), Some("012345000065"));
        assert_eq!(upce_to_upca("04252614").as_deref(), Some("042100005264"));
        assert_eq!(upce_to_upca("01234560"), None);
        assert_eq!(upce_to_upca("21234565"), None);
    }

    #[test]
    fn isbns_both_ways() {
        assert_eq!(
            isbn10_to_13("0-306-40615-2").as_deref(),
            Some("9780306406157")
        );
        assert_eq!(isbn13_to_10("9780306406157").as_deref(), Some("0306406152"));
        assert_eq!(isbn10_to_13("080442957X").as_deref(), Some("9780804429573"));
        assert_eq!(isbn13_to_10("9780804429573").as_deref(), Some("080442957X"));
        assert_eq!(isbn10_to_13("0306406153"), None);
        assert!(is_isbn13("9780306406157"));
    }

    #[test]
    fn prefixes_say_where_and_what() {
        let p = prefix("9300633000004").unwrap();
        assert_eq!((p.place, p.used_for), ("Australia", Use::Product));
        assert_eq!(prefix("9780306406157").unwrap().used_for, Use::Book);
        assert_eq!(prefix("2012345000009").unwrap().used_for, Use::InShop);
        assert_eq!(prefix("9912345000004").unwrap().used_for, Use::Coupon);
        assert_eq!(prefix("9771234567003").unwrap().used_for, Use::Serial);
        assert_eq!(
            prefix("036000291452").unwrap().place,
            "United States and Canada"
        );
        assert_eq!(prefix("9421000000000").unwrap().place, "New Zealand");
        assert_eq!(prefix("20000000").unwrap().used_for, Use::InShop);
        assert_eq!(prefix("x"), None);
    }

    #[test]
    fn dates_with_the_century_and_00_rules() {
        assert_eq!(
            date("270100", 2026),
            Some(Date {
                year: 2027,
                month: 1,
                day: 31
            })
        );
        assert_eq!(date("240200", 2026).map(|d| d.day), Some(29));
        assert_eq!(date("990101", 2026).map(|d| d.year), Some(1999));
        assert_eq!(date("760101", 2026).map(|d| d.year), Some(2076));
        assert_eq!(date("770101", 2026).map(|d| d.year), Some(1977));
        assert_eq!(date("261301", 2026), None);
        assert_eq!(date("260231", 2026), None);
    }

    #[test]
    fn element_strings_with_fnc1_and_brackets() {
        let e = element_string("]d20109300000000002172701001010A123\u{1d}21XYZ").unwrap();
        let ais: Vec<&str> = e.iter().map(|x| x.ai.as_str()).collect();
        assert_eq!(ais, ["01", "17", "10", "21"]);
        assert_eq!(e[2].value, "10A123");
        assert_eq!(e[1].date(2026).unwrap().day, 31);
        let b = element_string("(01)09300000000002(3103)001250(422)036").unwrap();
        assert_eq!(b[1].number().as_deref(), Some("1.250"));
        assert_eq!(b[2].meaning, Meaning::MadeIn);
        assert_eq!(element_string("\u{1d}0109300000000002").unwrap().len(), 1);
        assert_eq!(element_string("(01)09300000000001"), None);
        assert_eq!(element_string("hello"), None);
        assert_eq!(element_string("]d2"), None);
        assert_eq!(short_gtin("09300000000002"), "9300000000002");
        assert_eq!(short_gtin("00036000291452"), "036000291452");
    }

    #[test]
    fn digital_links_read() {
        let e =
            digital_link("https://id.example.com/gtin/01/09300000000002/10/AB12/21/77?17=270600")
                .unwrap();
        let ais: Vec<&str> = e.iter().map(|x| x.ai.as_str()).collect();
        assert_eq!(ais, ["01", "10", "21", "17"]);
        assert_eq!(
            digital_link("https://example.com/01/9300000000002").unwrap()[0].value,
            "09300000000002"
        );
        assert_eq!(digital_link("http://example.com/01/09300000000002"), None);
        assert_eq!(digital_link("https://example.com/01/09300000000001"), None);
        assert_eq!(digital_link("https://example.com/page"), None);
    }

    #[test]
    fn strange_input_never_panics() {
        for s in [
            "",
            "(",
            "()",
            "(01",
            "]d2\u{1d}",
            "]d201",
            "😀😀😀",
            "https://",
            "https://a/01/",
        ] {
            let _ = element_string(s);
            let _ = digital_link(s);
            let _ = prefix(s);
            let _ = check_state(s);
            let _ = upce_to_upca(s);
        }
    }
}
