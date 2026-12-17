//! NDEF, what NFC tags hold (Plenty Code Scanner handover §8 "NFC"), both ways: URI records with their prefixes,
//! Text, Smart Poster, `text/vcard`, Wi-Fi (`application/vnd.wfa.wsc`) and Android Application Records. The shell
//! moves the bytes; everything is read and made here. A broken message gives what could be read, never a panic.
//!
//! ```
//! use plenty_codes::ndef::{read, uri, write, Payload};
//! let bytes = write(&[uri("https://plentysoftware.org")]);
//! assert_eq!(read(&bytes)[0].payload, Payload::Uri("https://plentysoftware.org".into()));
//! ```

use crate::content::Wifi;

/// A record's type name format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tnf {
    /// 0: empty.
    Empty,
    /// 1: NFC Forum well-known (`U`, `T`, `Sp`).
    WellKnown,
    /// 2: a MIME type.
    Mime,
    /// 3: an absolute URI.
    AbsoluteUri,
    /// 4: NFC Forum external (`android.com:pkg`).
    External,
    /// 5, 6, 7: unknown, unchanged, reserved.
    Other(u8),
}

impl Tnf {
    fn from(b: u8) -> Tnf {
        match b & 7 {
            0 => Tnf::Empty,
            1 => Tnf::WellKnown,
            2 => Tnf::Mime,
            3 => Tnf::AbsoluteUri,
            4 => Tnf::External,
            o => Tnf::Other(o),
        }
    }
    fn code(self) -> u8 {
        match self {
            Tnf::Empty => 0,
            Tnf::WellKnown => 1,
            Tnf::Mime => 2,
            Tnf::AbsoluteUri => 3,
            Tnf::External => 4,
            Tnf::Other(o) => o & 7,
        }
    }
}

/// What a record means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    /// A link.
    Uri(String),
    /// Text, with its language.
    Text {
        /// The words.
        text: String,
        /// `en`, `en-AU`…
        lang: String,
    },
    /// A Smart Poster: a link with a title.
    SmartPoster {
        /// The link.
        uri: String,
        /// Its title ("" without one).
        title: String,
    },
    /// A contact card (the vCard's text).
    VCard(String),
    /// A Wi-Fi network.
    Wifi(Wifi),
    /// Opens an Android app (its package name).
    App(String),
    /// Anything else, kept as bytes.
    Other,
}

/// One record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Its type name format.
    pub tnf: Tnf,
    /// Its type (`U`, `text/vcard`…).
    pub kind: Vec<u8>,
    /// Its id (only shown in "Show the raw text").
    pub id: Vec<u8>,
    /// The bytes.
    pub raw: Vec<u8>,
    /// What it means.
    pub payload: Payload,
}

/// URI prefixes (NFC Forum URI RTD), by code.
const PREFIXES: [&str; 36] = [
    "",
    "http://www.",
    "https://www.",
    "http://",
    "https://",
    "tel:",
    "mailto:",
    "ftp://anonymous:anonymous@",
    "ftp://ftp.",
    "ftps://",
    "sftp://",
    "smb://",
    "nfs://",
    "ftp://",
    "dav://",
    "news:",
    "telnet://",
    "imap:",
    "rtsp://",
    "urn:",
    "pop:",
    "sip:",
    "sips:",
    "tftp:",
    "btspp://",
    "btl2cap://",
    "btgoep://",
    "tcpobex://",
    "irdaobex://",
    "file://",
    "urn:epc:id:",
    "urn:epc:tag:",
    "urn:epc:pat:",
    "urn:epc:raw:",
    "urn:epc:",
    "urn:nfc:",
];

/// Reads an NDEF message (chunked records are joined).
pub fn read(bytes: &[u8]) -> Vec<Record> {
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut chunk: Option<Record> = None;
    while let Some(&head) = bytes.get(i) {
        let short = head & 0x10 != 0;
        let has_id = head & 0x08 != 0;
        let cf = head & 0x20 != 0;
        let me = head & 0x40 != 0;
        let Some(&type_len) = bytes.get(i + 1) else {
            break;
        };
        let mut p = i + 2;
        let payload_len = if short {
            let Some(&l) = bytes.get(p) else { break };
            p += 1;
            l as usize
        } else {
            let Some(l) = bytes
                .get(p..p + 4)
                .and_then(|s| <[u8; 4]>::try_from(s).ok())
            else {
                break;
            };
            p += 4;
            u32::from_be_bytes(l) as usize
        };
        let id_len = if has_id {
            let Some(&l) = bytes.get(p) else { break };
            p += 1;
            l as usize
        } else {
            0
        };
        let Some(kind) = bytes.get(p..p + type_len as usize) else {
            break;
        };
        p += type_len as usize;
        let Some(id) = bytes.get(p..p + id_len) else {
            break;
        };
        p += id_len;
        let Some(raw) = bytes.get(p..p.saturating_add(payload_len)) else {
            break;
        };
        p += payload_len;
        let tnf = Tnf::from(head);
        match (&mut chunk, tnf) {
            (Some(c), Tnf::Other(6)) => {
                c.raw.extend_from_slice(raw);
                if !cf {
                    let mut done = chunk.take().unwrap_or_else(|| empty(Tnf::Empty));
                    done.payload = meaning(done.tnf, &done.kind, &done.raw);
                    out.push(done);
                }
            }
            _ if cf => {
                chunk = Some(Record {
                    tnf,
                    kind: kind.to_vec(),
                    id: id.to_vec(),
                    raw: raw.to_vec(),
                    payload: Payload::Other,
                });
            }
            _ => out.push(Record {
                tnf,
                kind: kind.to_vec(),
                id: id.to_vec(),
                raw: raw.to_vec(),
                payload: meaning(tnf, kind, raw),
            }),
        }
        i = p;
        if me {
            break;
        }
    }
    out
}

fn empty(tnf: Tnf) -> Record {
    Record {
        tnf,
        kind: Vec::new(),
        id: Vec::new(),
        raw: Vec::new(),
        payload: Payload::Other,
    }
}

fn meaning(tnf: Tnf, kind: &[u8], raw: &[u8]) -> Payload {
    match (tnf, kind) {
        (Tnf::WellKnown, b"U") => read_uri(raw).map(Payload::Uri).unwrap_or(Payload::Other),
        (Tnf::WellKnown, b"T") => read_text(raw)
            .map(|(text, lang)| Payload::Text { text, lang })
            .unwrap_or(Payload::Other),
        (Tnf::WellKnown, b"Sp") => {
            let inner = read(raw);
            let uri = inner.iter().find_map(|r| match &r.payload {
                Payload::Uri(u) => Some(u.clone()),
                _ => None,
            });
            let title = inner
                .iter()
                .find_map(|r| match &r.payload {
                    Payload::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            uri.map(|uri| Payload::SmartPoster { uri, title })
                .unwrap_or(Payload::Other)
        }
        (Tnf::AbsoluteUri, k) => Payload::Uri(String::from_utf8_lossy(k).into_owned()),
        (Tnf::Mime, k)
            if k.eq_ignore_ascii_case(b"text/vcard") || k.eq_ignore_ascii_case(b"text/x-vcard") =>
        {
            Payload::VCard(String::from_utf8_lossy(raw).into_owned())
        }
        (Tnf::Mime, k) if k.eq_ignore_ascii_case(b"application/vnd.wfa.wsc") => {
            read_wsc(raw).map(Payload::Wifi).unwrap_or(Payload::Other)
        }
        (Tnf::External, b"android.com:pkg") => {
            Payload::App(String::from_utf8_lossy(raw).into_owned())
        }
        _ => Payload::Other,
    }
}

fn read_uri(raw: &[u8]) -> Option<String> {
    let (&code, rest) = raw.split_first()?;
    let prefix = PREFIXES.get(code as usize).copied().unwrap_or("");
    Some(format!("{prefix}{}", String::from_utf8_lossy(rest)))
}

fn read_text(raw: &[u8]) -> Option<(String, String)> {
    let (&status, rest) = raw.split_first()?;
    let lang_len = (status & 0x3f) as usize;
    let lang = String::from_utf8_lossy(rest.get(..lang_len)?).into_owned();
    let body = rest.get(lang_len..)?;
    let text = if status & 0x80 != 0 {
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(body).into_owned()
    };
    Some((text, lang))
}

fn tlvs(raw: &[u8]) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some([a, b, c, d]) = raw.get(i..i + 4).and_then(|s| <[u8; 4]>::try_from(s).ok()) {
        let t = u16::from_be_bytes([a, b]);
        let l = u16::from_be_bytes([c, d]) as usize;
        let Some(v) = raw.get(i + 4..i + 4 + l) else {
            break;
        };
        out.push((t, v));
        i += 4 + l;
    }
    out
}

/// Wi-Fi Simple Configuration: the credential's network name, key and kind.
fn read_wsc(raw: &[u8]) -> Option<Wifi> {
    let cred = tlvs(raw).into_iter().find(|(t, _)| *t == 0x100E)?.1;
    let mut w = Wifi::default();
    for (t, v) in tlvs(cred) {
        match t {
            0x1045 => w.ssid = String::from_utf8_lossy(v).into_owned(),
            0x1027 => w.password = String::from_utf8_lossy(v).into_owned(),
            0x1003 => {
                let auth = v
                    .get(..2)
                    .and_then(|b| <[u8; 2]>::try_from(b).ok())
                    .map(u16::from_be_bytes)
                    .unwrap_or(1);
                w.security = if auth & 0x0022 != 0 || auth & 0x0002 != 0 {
                    "WPA".into()
                } else if auth & 0x0001 != 0 {
                    "nopass".into()
                } else {
                    "WPA".into()
                };
            }
            _ => {}
        }
    }
    if w.password.is_empty() {
        w.security = "nopass".into();
    }
    (!w.ssid.is_empty()).then_some(w)
}

/// A URI record, with the shortest prefix code.
pub fn uri(link: &str) -> Record {
    let (code, rest) = PREFIXES
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, p)| link.starts_with(*p))
        .max_by_key(|(_, p)| p.len())
        .map(|(i, p)| (i as u8, link.get(p.len()..).unwrap_or("")))
        .unwrap_or((0, link));
    let mut raw = vec![code];
    raw.extend_from_slice(rest.as_bytes());
    Record {
        tnf: Tnf::WellKnown,
        kind: b"U".to_vec(),
        id: Vec::new(),
        payload: Payload::Uri(link.to_string()),
        raw,
    }
}

/// A Text record (UTF-8).
pub fn text(words: &str, lang: &str) -> Record {
    let lang = lang.get(..lang.len().min(63)).unwrap_or("en");
    let mut raw = vec![lang.len() as u8];
    raw.extend_from_slice(lang.as_bytes());
    raw.extend_from_slice(words.as_bytes());
    Record {
        tnf: Tnf::WellKnown,
        kind: b"T".to_vec(),
        id: Vec::new(),
        payload: Payload::Text {
            text: words.into(),
            lang: lang.into(),
        },
        raw,
    }
}

/// A contact card record.
pub fn vcard(card: &str) -> Record {
    Record {
        tnf: Tnf::Mime,
        kind: b"text/vcard".to_vec(),
        id: Vec::new(),
        raw: card.as_bytes().to_vec(),
        payload: Payload::VCard(card.into()),
    }
}

/// An Android Application Record (opens the app).
pub fn app(package: &str) -> Record {
    Record {
        tnf: Tnf::External,
        kind: b"android.com:pkg".to_vec(),
        id: Vec::new(),
        raw: package.as_bytes().to_vec(),
        payload: Payload::App(package.into()),
    }
}

fn tlv(out: &mut Vec<u8>, t: u16, v: &[u8]) {
    out.extend_from_slice(&t.to_be_bytes());
    out.extend_from_slice(&(v.len().min(u16::MAX as usize) as u16).to_be_bytes());
    out.extend_from_slice(v);
}

/// A Wi-Fi record (Wi-Fi Simple Configuration, as Android writes it).
pub fn wifi(w: &Wifi) -> Record {
    let open = w.password.is_empty() || w.security.eq_ignore_ascii_case("nopass");
    let mut cred = Vec::new();
    tlv(&mut cred, 0x1026, &[1]); // network index
    tlv(&mut cred, 0x1045, w.ssid.as_bytes());
    tlv(
        &mut cred,
        0x1003,
        &(if open { 0x0001u16 } else { 0x0020u16 }).to_be_bytes(),
    );
    tlv(
        &mut cred,
        0x100F,
        &(if open { 0x0001u16 } else { 0x0008u16 }).to_be_bytes(),
    );
    tlv(
        &mut cred,
        0x1027,
        if open { b"" } else { w.password.as_bytes() },
    );
    tlv(&mut cred, 0x1020, &[0xff; 6]); // any access point
    let mut raw = Vec::new();
    tlv(&mut raw, 0x104A, &[0x10]); // version 1.0
    tlv(&mut raw, 0x100E, &cred);
    Record {
        tnf: Tnf::Mime,
        kind: b"application/vnd.wfa.wsc".to_vec(),
        id: Vec::new(),
        payload: Payload::Wifi(w.clone()),
        raw,
    }
}

/// The records as one NDEF message.
pub fn write(records: &[Record]) -> Vec<u8> {
    let mut out = Vec::new();
    let n = records.len();
    for (i, r) in records.iter().enumerate() {
        let short = r.raw.len() < 256;
        let mut head = r.tnf.code();
        if i == 0 {
            head |= 0x80;
        }
        if i + 1 == n {
            head |= 0x40;
        }
        if short {
            head |= 0x10;
        }
        if !r.id.is_empty() {
            head |= 0x08;
        }
        out.push(head);
        out.push(r.kind.len().min(255) as u8);
        if short {
            out.push(r.raw.len() as u8);
        } else {
            out.extend_from_slice(&(r.raw.len() as u32).to_be_bytes());
        }
        if !r.id.is_empty() {
            out.push(r.id.len().min(255) as u8);
        }
        out.extend_from_slice(r.kind.get(..255.min(r.kind.len())).unwrap_or(&[]));
        out.extend_from_slice(r.id.get(..255.min(r.id.len())).unwrap_or(&[]));
        out.extend_from_slice(&r.raw);
    }
    out
}

/// The text a code would hold for the first meaningful record (so a tag shows the same result as a code).
pub fn as_code_text(records: &[Record]) -> Option<String> {
    records.iter().find_map(|r| match &r.payload {
        Payload::Uri(u) | Payload::SmartPoster { uri: u, .. } => Some(u.clone()),
        Payload::Text { text, .. } => Some(text.clone()),
        Payload::VCard(v) => Some(v.clone()),
        Payload::Wifi(w) => Some(crate::content::make_wifi(w)),
        Payload::App(p) => Some(format!("market://details?id={p}")),
        Payload::Other => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_record_kind_both_ways() {
        let w = Wifi {
            ssid: "Home".into(),
            security: "WPA".into(),
            password: "secret".into(),
            ..Wifi::default()
        };
        let msg = write(&[
            uri("https://www.home-assistant.io/tag/abc"),
            text("Hello", "en"),
            vcard("BEGIN:VCARD\r\nFN:Jo\r\nEND:VCARD"),
            wifi(&w),
            app("org.plentysoftware.codescanner"),
        ]);
        let back = read(&msg);
        assert_eq!(back.len(), 5);
        assert_eq!(back[0].raw[0], 2); // https://www.
        assert_eq!(
            back[0].payload,
            Payload::Uri("https://www.home-assistant.io/tag/abc".into())
        );
        assert_eq!(
            back[1].payload,
            Payload::Text {
                text: "Hello".into(),
                lang: "en".into()
            }
        );
        assert!(matches!(&back[2].payload, Payload::VCard(v) if v.contains("FN:Jo")));
        match &back[3].payload {
            Payload::Wifi(x) => assert_eq!(
                (x.ssid.as_str(), x.password.as_str(), x.security.as_str()),
                ("Home", "secret", "WPA")
            ),
            o => panic!("{o:?}"),
        }
        assert_eq!(
            back[4].payload,
            Payload::App("org.plentysoftware.codescanner".into())
        );
        assert_eq!(
            as_code_text(&back).as_deref(),
            Some("https://www.home-assistant.io/tag/abc")
        );
    }

    #[test]
    fn smart_posters_utf16_text_and_long_records() {
        let inner = write(&[uri("https://x.au"), text("Title", "en")]);
        let sp = Record {
            tnf: Tnf::WellKnown,
            kind: b"Sp".to_vec(),
            id: Vec::new(),
            raw: inner,
            payload: Payload::Other,
        };
        assert_eq!(
            read(&write(&[sp]))[0].payload,
            Payload::SmartPoster {
                uri: "https://x.au".into(),
                title: "Title".into()
            }
        );
        let utf16 = [
            0xD1, 0x01, 0x07, b'T', 0x82, b'e', b'n', 0x00, b'H', 0x00, b'i',
        ];
        assert_eq!(
            read(&utf16)[0].payload,
            Payload::Text {
                text: "Hi".into(),
                lang: "en".into()
            }
        );
        let long = "x".repeat(400);
        assert_eq!(
            read(&write(&[text(&long, "en")]))[0].payload,
            Payload::Text {
                text: long,
                lang: "en".into()
            }
        );
    }

    #[test]
    fn broken_messages_never_panic() {
        for b in [
            &[][..],
            &[0xD1],
            &[0xD1, 0x01],
            &[0xD1, 0x01, 0x09, b'U'],
            &[0x01, 0xff, 0xff, 0xff, 0xff, 0xff],
        ] {
            let _ = read(b);
        }
    }
}
