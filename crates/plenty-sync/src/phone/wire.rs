//! What two paired phones say to each other over any pair of streams (the Kotlin `SyncWire`, sync-engine.md).
//! Frames are a 4-byte length then the bytes (at most [MAX_FRAME]). A round: the connecting phone says "PSY1", a
//! nonce, its fresh key and a hint only the paired phone can read; the listening phone answers with its nonce, key
//! and proof; the first proves itself too; from then on everything is sealed. Then the changes each way in pages,
//! then the files each side is missing, a piece at a time.

use std::io::{Read, Write};

use plenty_crypto::keys::{ecdh, new_secret, public_from_spki, random_bytes, spki};
use plenty_crypto::pairing::{self, hmac_parts, Channel};
use serde_json::{json, Value};

use super::ledger::Item;

/// The biggest frame.
pub const MAX_FRAME: usize = 8 * 1024 * 1024;
const MAGIC: &[u8] = b"PSY1";
/// Records per page.
pub const PAGE: usize = 400;
/// Most bytes of records in one page.
pub const PAGE_BYTES: usize = MAX_FRAME - 64 * 1024;
/// The largest file sent between phones.
pub const MAX_FILE: u64 = 4 * 1024 * 1024 * 1024;
/// Files asked for in one round at most.
pub const MAX_WANTS: usize = 500;
/// A piece of a file (one sealed frame).
pub const PIECE: usize = 1 << 20;
const PIECE_HEAD: usize = 6;
const MAX_PAGES: usize = 5_000;
const NONCE: usize = 32;
const SPKI: usize = 91;
/// A pairing code's secret size.
pub const SECRET: usize = 16;
/// The pairing QR code's scheme.
pub const PAIR_SCHEME: &str = "plentypair";

/// Something the other side said that isn't the protocol, or the connection failing.
#[derive(Debug, thiserror::Error)]
pub enum WireError {
    /// Refused (not a paired phone, a bad frame), with why (for the log; never personal).
    #[error("refused: {0}")]
    Refused(&'static str),
    /// The connection failed.
    #[error("the connection was lost")]
    Io(#[from] std::io::Error),
}

fn refused(why: &'static str) -> WireError {
    WireError::Refused(why)
}

/// Writes one frame.
pub fn write_frame(out: &mut dyn Write, bytes: &[u8]) -> Result<(), WireError> {
    let n = u32::try_from(bytes.len())
        .ok()
        .filter(|&n| n as usize <= MAX_FRAME)
        .ok_or(refused("frame too big"))?;
    out.write_all(&n.to_be_bytes())?;
    out.write_all(bytes)?;
    out.flush()?;
    Ok(())
}

/// Reads one frame.
pub fn read_frame(input: &mut dyn Read) -> Result<Vec<u8>, WireError> {
    let mut len = [0u8; 4];
    input.read_exact(&mut len)?;
    let n = i32::from_be_bytes(len);
    if n < 0 || n as usize > MAX_FRAME {
        return Err(refused("frame too big"));
    }
    let mut b = vec![0u8; n as usize];
    input.read_exact(&mut b)?;
    Ok(b)
}

/// One pair, as a round needs it.
#[derive(Clone)]
pub struct Link {
    /// The pair's id (the same on both phones).
    pub id: String,
    /// The app's key for it.
    pub app_key: Vec<u8>,
    /// Whether this phone has unpaired it.
    pub gone: bool,
}

impl Link {
    /// The other phone's key in the ledger.
    pub fn peer(&self) -> String {
        format!("p:{}", self.id)
    }
}

/// A file one phone wants, and how much of it it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Want {
    /// Its hash.
    pub hash: String,
    /// Bytes it has.
    pub have: u64,
}

/// Files on this phone, for a round.
pub trait Files {
    /// Files the synced records refer to that aren't here.
    fn wanted(&mut self) -> Vec<Want>;
    /// The size of a file this phone may send, or `None`.
    fn sendable(&mut self, hash: &str) -> Option<u64>;
    /// The file from `from` bytes on.
    fn open(&mut self, hash: &str, from: u64) -> Option<Box<dyn Read>>;
    /// Starts (or carries on) a file at `from`.
    fn begin(&mut self, hash: &str, from: u64) -> std::io::Result<()>;
    /// More of it.
    fn append(&mut self, hash: &str, bytes: &[u8]) -> std::io::Result<()>;
    /// All of it came: check and hand it to the app.
    fn finish(&mut self, hash: &str, size: u64) -> bool;
    /// The largest file taken.
    fn max_size(&self) -> u64 {
        MAX_FILE
    }
}

/// This phone's side of a round.
pub trait Side {
    /// What changed since the pair's phone last had everything, and the mark to remember once it has it.
    fn outgoing(&mut self, pair: &Link) -> (Vec<Item>, i64);
    /// The other phone has everything up to `mark`.
    fn delivered(&mut self, pair: &Link, mark: i64);
    /// Takes what came. False if something couldn't be taken.
    fn take(&mut self, pair: &Link, items: Vec<Item>) -> bool;
    /// One of the phones unpaired.
    fn unpaired(&mut self, _pair: &Link) {}
    /// The files (none: records only).
    fn files(&mut self) -> Option<&mut dyn Files> {
        None
    }
}

/// What a round did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The pair's id.
    pub pair: String,
    /// Records sent.
    pub sent: usize,
    /// Records received.
    pub received: usize,
    /// Whether it ended because a phone unpaired.
    pub unpaired: bool,
    /// Files that came whole.
    pub files: usize,
    /// Records too big to send (they stay here).
    pub too_big: usize,
}

struct Talk<'a> {
    out: &'a mut dyn Write,
    input: &'a mut dyn Read,
    send: Channel,
    receive: Channel,
}

impl Talk<'_> {
    fn write(&mut self, v: &Value) -> Result<(), WireError> {
        self.write_bytes(v.to_string().as_bytes())
    }
    fn write_bytes(&mut self, b: &[u8]) -> Result<(), WireError> {
        let sealed = self.send.seal(b).map_err(|_| refused("couldn't seal"))?;
        write_frame(self.out, &sealed)
    }
    fn read_bytes(&mut self) -> Result<Vec<u8>, WireError> {
        let f = read_frame(self.input)?;
        self.receive
            .open(&f)
            .map_err(|_| refused("a frame didn't open"))
    }
    fn read(&mut self) -> Result<Value, WireError> {
        let b = self.read_bytes()?;
        serde_json::from_slice::<Value>(&b)
            .ok()
            .filter(Value::is_object)
            .ok_or(refused("a frame didn't open"))
    }
}

fn t(v: &Value) -> Option<&str> {
    v.get("t").and_then(Value::as_str)
}

fn same(a: &[u8], b: &[u8]) -> bool {
    plenty_crypto::encoding::same(a, b)
}

/// The phone that connects. `until`: when to stop sending files (ms, by `now`).
pub fn initiate(
    input: &mut dyn Read,
    out: &mut dyn Write,
    pair: &Link,
    side: &mut dyn Side,
    until: i64,
    now: &dyn Fn() -> i64,
) -> Result<Outcome, WireError> {
    let eph = new_secret();
    let eph_pub = spki(&eph.public_key());
    let nonce = random_bytes(NONCE);
    let hint = pairing::hint(&pair.app_key, &nonce);
    let hello1 = [MAGIC, &nonce, &eph_pub, &hint].concat();
    write_frame(out, &hello1)?;
    let hello2 = read_frame(input)?;
    if hello2.len() != NONCE + SPKI + 32 {
        return Err(refused("the other phone didn't know this pair"));
    }
    let (nonce_r, rest) = hello2.split_at(NONCE);
    let (eph_r, mac_r) = rest.split_at(SPKI);
    let theirs = public_from_spki(eph_r).map_err(|_| refused("bad key"))?;
    let dh = ecdh(&eph, &theirs);
    let keys = pairing::session(&pair.app_key, &dh[..], &hello1, nonce_r, eph_r);
    if !same(mac_r, &hmac_parts(keys.mac_r.bytes(), &[&keys.transcript])) {
        return Err(refused(
            "the other phone couldn't prove it's the paired phone",
        ));
    }
    write_frame(out, &hmac_parts(keys.mac_i.bytes(), &[&keys.transcript]))?;
    let mut c = Talk {
        out,
        input,
        send: Channel::new(keys.i2r, "i2r"),
        receive: Channel::new(keys.r2i, "r2i"),
    };
    c.write(&json!({ "t": "hello", "gone": pair.gone }))?;
    let theirs = c.read()?;
    if t(&theirs) != Some("hello") {
        return Err(refused("unexpected answer"));
    }
    let base = Outcome {
        pair: pair.id.clone(),
        sent: 0,
        received: 0,
        unpaired: false,
        files: 0,
        too_big: 0,
    };
    if pair.gone || theirs.get("gone").and_then(Value::as_bool) == Some(true) {
        side.unpaired(pair);
        return Ok(Outcome {
            unpaired: true,
            ..base
        });
    }
    let (sent, too_big) = send_all(&mut c, pair, side)?;
    let received = receive_all(&mut c, pair, side)?;
    let files = fetch_files(&mut c, side.files())?;
    serve_files(&mut c, side.files(), until, now)?;
    Ok(Outcome {
        sent,
        received,
        files,
        too_big,
        ..base
    })
}

/// The listening phone: `pairs` are this app's pairs (and ones unpaired here the other phone hasn't heard about).
pub fn respond(
    input: &mut dyn Read,
    out: &mut dyn Write,
    pairs: &[Link],
    side: &mut dyn Side,
    until: i64,
    now: &dyn Fn() -> i64,
) -> Result<Outcome, WireError> {
    let hello1 = read_frame(input)?;
    let want = MAGIC.len() + NONCE + SPKI + 16;
    if hello1.len() != want || hello1.get(..MAGIC.len()) != Some(MAGIC) {
        return Err(refused("not a Plenty sync"));
    }
    let nonce = hello1.get(MAGIC.len()..MAGIC.len() + NONCE).unwrap_or(&[]);
    let eph_i = hello1
        .get(MAGIC.len() + NONCE..MAGIC.len() + NONCE + SPKI)
        .unwrap_or(&[]);
    let hint = hello1.get(want - 16..).unwrap_or(&[]);
    // every pair is checked, so how long this takes doesn't say which one matched
    let mut found: Option<&Link> = None;
    for p in pairs {
        if same(&pairing::hint(&p.app_key, nonce), hint) && found.is_none() {
            found = Some(p);
        }
    }
    let p = found.ok_or(refused("not a paired phone"))?;
    let eph = new_secret();
    let eph_pub = spki(&eph.public_key());
    let nonce_r = random_bytes(NONCE);
    let theirs = public_from_spki(eph_i).map_err(|_| refused("bad key"))?;
    let dh = ecdh(&eph, &theirs);
    let keys = pairing::session(&p.app_key, &dh[..], &hello1, &nonce_r, &eph_pub);
    write_frame(
        out,
        &[
            &nonce_r[..],
            &eph_pub,
            &hmac_parts(keys.mac_r.bytes(), &[&keys.transcript]),
        ]
        .concat(),
    )?;
    let mac_i = read_frame(input)?;
    if !same(&mac_i, &hmac_parts(keys.mac_i.bytes(), &[&keys.transcript])) {
        return Err(refused("not the paired phone"));
    }
    let mut c = Talk {
        out,
        input,
        send: Channel::new(keys.r2i, "r2i"),
        receive: Channel::new(keys.i2r, "i2r"),
    };
    let theirs = c.read()?;
    if t(&theirs) != Some("hello") {
        return Err(refused("unexpected message"));
    }
    c.write(&json!({ "t": "hello", "gone": p.gone }))?;
    let base = Outcome {
        pair: p.id.clone(),
        sent: 0,
        received: 0,
        unpaired: false,
        files: 0,
        too_big: 0,
    };
    if p.gone || theirs.get("gone").and_then(Value::as_bool) == Some(true) {
        side.unpaired(p);
        return Ok(Outcome {
            unpaired: true,
            ..base
        });
    }
    let received = receive_all(&mut c, p, side)?;
    let (sent, too_big) = send_all(&mut c, p, side)?;
    serve_files(&mut c, side.files(), until, now)?;
    let files = fetch_files(&mut c, side.files())?;
    Ok(Outcome {
        sent,
        received,
        files,
        too_big,
        ..base
    })
}

fn is_hash(h: &str) -> bool {
    h.len() == 43
        && h.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn fetch_files(c: &mut Talk<'_>, mut files: Option<&mut dyn Files>) -> Result<usize, WireError> {
    let wants: Vec<Want> = files
        .as_mut()
        .map(|f| f.wanted())
        .unwrap_or_default()
        .into_iter()
        .filter(|w| is_hash(&w.hash))
        .take(MAX_WANTS)
        .collect();
    c.write(&json!({ "t": "want", "files": wants.iter().map(|w| json!({ "h": w.hash, "from": w.have })).collect::<Vec<_>>() }))?;
    let mut done = 0;
    loop {
        let m = c.read()?;
        match t(&m) {
            Some("end") => return Ok(done),
            Some("file") => {
                let f = files.as_mut().ok_or(refused("a file nobody asked for"))?;
                let h = m
                    .get("h")
                    .and_then(Value::as_str)
                    .ok_or(refused("no hash"))?
                    .to_string();
                let size = m
                    .get("size")
                    .and_then(Value::as_i64)
                    .ok_or(refused("no size"))?;
                let from = m.get("from").and_then(Value::as_i64).unwrap_or(0);
                if !wants.iter().any(|w| w.hash == h)
                    || size < 0
                    || size as u64 > f.max_size()
                    || from < 0
                    || from > size
                {
                    return Err(refused("a file nobody asked for"));
                }
                let (size, from) = (size as u64, from as u64);
                f.begin(&h, from)?;
                let mut got = from;
                let mut piece: i32 = 0;
                loop {
                    let b = c.read_bytes()?;
                    match b.first() {
                        None => return Err(refused("empty piece")),
                        // the other phone ran out of time: carry on next time
                        Some(b'S') => break,
                        Some(b'P') if b.len() >= PIECE_HEAD => {}
                        _ => return Err(refused("not a piece")),
                    }
                    let head: [u8; 5] = b
                        .get(1..PIECE_HEAD)
                        .and_then(|h| h.try_into().ok())
                        .ok_or(refused("not a piece"))?;
                    let n = i32::from_be_bytes([head[0], head[1], head[2], head[3]]);
                    let last = head[4] == 1;
                    if n != piece {
                        return Err(refused("a piece out of order"));
                    }
                    piece += 1;
                    let bytes = b.get(PIECE_HEAD..).unwrap_or(&[]);
                    if got + bytes.len() as u64 > size {
                        return Err(refused("more than the file's size"));
                    }
                    f.append(&h, bytes)?;
                    got += bytes.len() as u64;
                    if last {
                        if got != size {
                            return Err(refused("the file was cut short"));
                        }
                        if f.finish(&h, size) {
                            done += 1;
                        }
                        break;
                    }
                }
            }
            _ => return Err(refused("unexpected message")),
        }
    }
}

fn serve_files(
    c: &mut Talk<'_>,
    mut files: Option<&mut dyn Files>,
    until: i64,
    now: &dyn Fn() -> i64,
) -> Result<(), WireError> {
    let m = c.read()?;
    if t(&m) != Some("want") {
        return Err(refused("unexpected message"));
    }
    let wants: Vec<Want> = m
        .get("files")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(MAX_WANTS)
                .filter_map(|o| {
                    Some(Want {
                        hash: o.get("h")?.as_str().filter(|h| is_hash(h))?.to_string(),
                        have: o.get("from").and_then(Value::as_u64).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut buf = vec![0u8; PIECE_HEAD + PIECE];
    for w in wants {
        let Some(f) = files.as_mut() else { break };
        if now() > until {
            break;
        }
        let Some(size) = f.sendable(&w.hash) else {
            continue;
        };
        let from = if w.have <= size { w.have } else { 0 };
        let Some(mut input) = f.open(&w.hash, from) else {
            continue;
        };
        c.write(&json!({ "t": "file", "h": w.hash, "size": size, "from": from }))?;
        let mut left = size - from;
        let mut piece: i32 = 0;
        loop {
            if now() > until {
                c.write_bytes(b"S")?;
                break;
            }
            let want = usize::try_from(left.min(PIECE as u64)).unwrap_or(PIECE);
            let mut read = 0;
            while read < want {
                let n = input.read(
                    buf.get_mut(PIECE_HEAD + read..PIECE_HEAD + want)
                        .unwrap_or(&mut []),
                )?;
                if n == 0 {
                    break;
                }
                read += n;
            }
            if read < want {
                return Err(WireError::Io(std::io::Error::other(
                    "the file got shorter while it was being sent",
                )));
            }
            left -= read as u64;
            let last = left == 0;
            let mut head = [0u8; PIECE_HEAD];
            head[0] = b'P';
            head[1..5].copy_from_slice(&piece.to_be_bytes());
            head[5] = u8::from(last);
            if let Some(dst) = buf.get_mut(..PIECE_HEAD) {
                dst.copy_from_slice(&head);
            }
            piece += 1;
            c.write_bytes(buf.get(..PIECE_HEAD + read).unwrap_or(&[]))?;
            if last {
                break;
            }
        }
    }
    c.write(&json!({ "t": "end" }))
}

/// The records in pages; a record too big even alone is left out. Always at least one page.
pub fn pages_of(items: &[Item], count: usize, bytes: usize) -> (Vec<Vec<Value>>, usize, usize) {
    let mut pages: Vec<Vec<Value>> = Vec::new();
    let mut page: Vec<Value> = Vec::new();
    let mut size = 0usize;
    let (mut sent, mut too_big) = (0, 0);
    for item in items {
        let o = item.to_json();
        let n = o.to_string().len() + 1;
        if n > bytes {
            too_big += 1;
            continue;
        }
        if !page.is_empty() && (page.len() >= count || size + n > bytes) {
            pages.push(std::mem::take(&mut page));
            size = 0;
        }
        page.push(o);
        size += n;
        sent += 1;
    }
    if !page.is_empty() || pages.is_empty() {
        pages.push(page);
    }
    (pages, sent, too_big)
}

fn send_all(
    c: &mut Talk<'_>,
    pair: &Link,
    side: &mut dyn Side,
) -> Result<(usize, usize), WireError> {
    let (items, mark) = side.outgoing(pair);
    let (pages, sent, too_big) = pages_of(&items, PAGE, PAGE_BYTES);
    let n = pages.len();
    for (i, page) in pages.into_iter().enumerate() {
        c.write(&json!({ "t": "changes", "items": page, "last": i == n - 1 }))?;
    }
    let ack = c.read()?;
    if t(&ack) != Some("ack") {
        return Err(refused("unexpected answer"));
    }
    if ack.get("ok").and_then(Value::as_bool) == Some(true) {
        side.delivered(pair, mark);
    }
    Ok((sent, too_big))
}

fn receive_all(c: &mut Talk<'_>, pair: &Link, side: &mut dyn Side) -> Result<usize, WireError> {
    let mut all = Vec::new();
    let mut pages = 0;
    loop {
        let m = c.read()?;
        if t(&m) != Some("changes") {
            return Err(refused("unexpected message"));
        }
        for e in m
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(i) = Item::from_json(e) {
                all.push(i);
            }
        }
        if m.get("last").and_then(Value::as_bool) == Some(true) {
            break;
        }
        pages += 1;
        if pages > MAX_PAGES {
            return Err(refused("too much at once"));
        }
    }
    let n = all.len();
    let ok = side.take(pair, all);
    c.write(&json!({ "t": "ack", "ok": ok }))?;
    Ok(n)
}

// ------------------------------------------------------------------ pairing

/// What a pairing QR code holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairOffer {
    /// The showing phone's address on this Wi-Fi.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The one-off secret.
    pub secret: Vec<u8>,
    /// The showing phone's pairing key (SPKI).
    pub key: Vec<u8>,
    /// The app.
    pub app: String,
    /// The showing phone's name.
    pub name: String,
}

fn enc(v: &str) -> String {
    crate::link::form_encode(v).replace('+', "%20")
}

impl PairOffer {
    /// The QR code's text.
    pub fn link(&self) -> String {
        let b = |x: &[u8]| plenty_crypto::encoding::b64u(x);
        format!(
            "{PAIR_SCHEME}://v1?h={}:{}&s={}&k={}&a={}&n={}",
            self.host,
            self.port,
            b(&self.secret),
            b(&self.key),
            enc(&self.app),
            enc(&self.name)
        )
    }

    /// Reads a scanned pairing code, or `None` (including when it points anywhere but this Wi-Fi).
    pub fn parse(text: &str) -> Option<PairOffer> {
        let text = text.trim();
        let rest = text.strip_prefix(PAIR_SCHEME)?.strip_prefix("://")?;
        let (host, query) = rest.split_once('?')?;
        if host.split('/').next() != Some("v1") {
            return None;
        }
        let mut q: Vec<(String, String)> = Vec::new();
        for part in query.split('&') {
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            if k.is_empty() {
                continue;
            }
            let v = crate::link::form_decode_pub(v)?;
            q.retain(|(kk, _)| kk != k);
            q.push((k.to_string(), v));
        }
        let get = |k: &str| q.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
        let hp = get("h")?;
        let (h, p) = hp.rsplit_once(':')?;
        let port = p.parse::<u16>().ok().filter(|&p| p >= 1)?;
        let parts: Vec<&str> = h.split('.').collect();
        if parts.len() != 4
            || !parts
                .iter()
                .all(|x| (1..=3).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_digit()))
            || !crate::net::is_local(h)
        {
            return None;
        }
        let secret = plenty_crypto::encoding::unb64u(&get("s")?)
            .ok()
            .filter(|s| s.len() == SECRET)?;
        let key = plenty_crypto::encoding::unb64u(&get("k")?)
            .ok()
            .filter(|s| s.len() == SPKI)?;
        let app = get("a").filter(|a| {
            (1..=64).contains(&a.len())
                && a.bytes().all(|b| {
                    b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || b == b'.'
                        || b == b'_'
                        || b == b'-'
                })
        })?;
        let name: String = get("n")
            .unwrap_or_default()
            .encode_utf16()
            .take(60)
            .collect::<Vec<u16>>()
            .pipe_string();
        Some(PairOffer {
            host: h.to_string(),
            port,
            secret,
            key,
            app,
            name,
        })
    }
}

trait Utf16ToString {
    fn pipe_string(self) -> String;
}
impl Utf16ToString for Vec<u16> {
    fn pipe_string(self) -> String {
        String::from_utf16_lossy(&self)
    }
}

fn short60(s: &str) -> String {
    s.encode_utf16()
        .take(60)
        .collect::<Vec<u16>>()
        .pipe_string()
}

/// A phone's sync id: letters, digits, `-` and `_`, 8 to 40.
pub fn ok_id(id: &str) -> bool {
    (8..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A pairing in progress: the code to show, then confirm.
pub struct Pairing<'a> {
    /// The pair's root key.
    pub root: plenty_crypto::keys::Key,
    /// The six digits both people check.
    pub code: String,
    /// The other phone's sync id.
    pub peer: String,
    /// Its name.
    pub peer_name: String,
    c: Talk<'a>,
    shower: bool,
}

impl Pairing<'_> {
    /// The person said the codes match (or not). True once both people have said they match.
    pub fn confirm(&mut self, ok: bool) -> Result<bool, WireError> {
        if self.shower {
            let theirs = self.c.read()?;
            let they = theirs.get("ok").and_then(Value::as_bool) == Some(true);
            self.c.write(&json!({ "ok": ok && they }))?;
            return Ok(ok && they);
        }
        self.c.write(&json!({ "ok": ok }))?;
        if !ok {
            return Ok(false);
        }
        Ok(self.c.read()?.get("ok").and_then(Value::as_bool) == Some(true))
    }
}

/// The phone that showed the code answers the phone that scanned it.
pub fn pair_answer<'a>(
    input: &'a mut dyn Read,
    out: &'a mut dyn Write,
    offer: &PairOffer,
    mine: &p256::SecretKey,
    me: &str,
    my_name: &str,
) -> Result<Pairing<'a>, WireError> {
    let hello: Value =
        serde_json::from_slice(&read_frame(input)?).map_err(|_| refused("not a pairing"))?;
    let s = |k: &str| hello.get(k).and_then(Value::as_str);
    let key = s("pub")
        .and_then(|k| plenty_crypto::encoding::unb64u(k).ok())
        .filter(|k| k.len() == SPKI)
        .ok_or(refused("no key"))?;
    let id = s("id")
        .filter(|i| ok_id(i))
        .ok_or(refused("no id"))?
        .to_string();
    let name = short60(s("name").unwrap_or(""));
    let app = s("app").unwrap_or("");
    let mac = s("mac")
        .and_then(|m| plenty_crypto::encoding::unb64u(m).ok())
        .ok_or(refused("no proof"))?;
    if app != offer.app {
        return Err(refused("another app"));
    }
    if !same(
        &mac,
        &pairing::proof(&offer.secret, app, &offer.key, &key, &id, &name),
    ) {
        return Err(refused("didn't see the code"));
    }
    let dh = ecdh(
        mine,
        &public_from_spki(&key).map_err(|_| refused("bad key"))?,
    );
    let th = pairing::transcript(&offer.secret, app, &offer.key, &key);
    let root = pairing::root(&dh[..], &th);
    let mut c = Talk {
        out,
        input,
        send: Channel::new(pairing::pair_message_key(root.bytes(), &th, true), "pair-s"),
        receive: Channel::new(
            pairing::pair_message_key(root.bytes(), &th, false),
            "pair-c",
        ),
    };
    c.write(&json!({ "id": me, "name": my_name }))?;
    let code = pairing::short_code(root.bytes(), &th);
    Ok(Pairing {
        root,
        code,
        peer: id,
        peer_name: name,
        c,
        shower: true,
    })
}

/// The phone that scanned the code introduces itself.
pub fn pair_ask<'a>(
    input: &'a mut dyn Read,
    out: &'a mut dyn Write,
    offer: &PairOffer,
    me: &str,
    my_name: &str,
) -> Result<Pairing<'a>, WireError> {
    let eph = new_secret();
    let key = spki(&eph.public_key());
    let name = short60(my_name);
    let mac = pairing::proof(&offer.secret, &offer.app, &offer.key, &key, me, &name);
    let hello = json!({ "v": 1, "pub": plenty_crypto::encoding::b64u(&key), "id": me, "name": name, "app": offer.app, "mac": plenty_crypto::encoding::b64u(&mac) });
    write_frame(out, hello.to_string().as_bytes())?;
    let dh = ecdh(
        &eph,
        &public_from_spki(&offer.key).map_err(|_| refused("bad key"))?,
    );
    let th = pairing::transcript(&offer.secret, &offer.app, &offer.key, &key);
    let root = pairing::root(&dh[..], &th);
    let mut c = Talk {
        out,
        input,
        send: Channel::new(
            pairing::pair_message_key(root.bytes(), &th, false),
            "pair-c",
        ),
        receive: Channel::new(pairing::pair_message_key(root.bytes(), &th, true), "pair-s"),
    };
    let them = c.read()?;
    let id = them
        .get("id")
        .and_then(Value::as_str)
        .filter(|i| ok_id(i))
        .ok_or(refused("no id"))?
        .to_string();
    let mut their_name = short60(them.get("name").and_then(Value::as_str).unwrap_or(""));
    if their_name.is_empty() {
        their_name = offer.name.clone();
    }
    let code = pairing::short_code(root.bytes(), &th);
    Ok(Pairing {
        root,
        code,
        peer: id,
        peer_name: their_name,
        c,
        shower: false,
    })
}
