//! Move and Send once: a file straight to another phone on the same Wi-Fi (the Kotlin `PlentyLan`). This phone
//! shows a QR code with its address, a one-time token and a one-time key; the other phone scans it and fetches the
//! file, sealed with that key. Nothing goes through a server or the internet. The sender stops after one fetch or
//! after 10 minutes.
//!
//! Small files go as one sealed box (iv | tag | ciphertext, as Plenty Connect's link). Files over 8 MiB go a piece at
//! a time: `PLNTYLN2` | nonce start (7) | pieces (as the locked files), so neither phone holds all of it in memory.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use plenty_crypto::boxv1;
use plenty_crypto::encoding::{b64u, same, unb64u};
use plenty_crypto::keys::{random_bytes, Key};

/// The QR code's scheme.
pub const SCHEME: &str = "plentysend";
/// How long a sender waits.
pub const WAIT: Duration = Duration::from_secs(10 * 60);
/// Files bigger than this go in pieces.
pub const BIG: u64 = 8 * 1024 * 1024;
const MAX_RECEIVE: usize = 512 * 1024 * 1024;
const MAGIC2: &[u8] = b"PLNTYLN2";

/// What the QR code holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The sending phone's address on the Wi-Fi.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The one-time token.
    pub token: String,
    /// The one-time key (32 bytes).
    pub key: Vec<u8>,
    /// The app.
    pub app: String,
    /// What's being sent, in words.
    pub name: String,
}

/// Why a transfer didn't work, in plain words.
#[derive(Debug, thiserror::Error)]
pub enum LanError {
    /// The sender stopped.
    #[error("The other phone has stopped sending. Ask them to show the code again.")]
    Stopped,
    /// Damaged on the way.
    #[error("What arrived was damaged, so it wasn't used. Try again.")]
    Damaged,
    /// More than it said, or no size.
    #[error("The other phone sent more than it said, so it wasn't used.")]
    TooMuch,
    /// Couldn't reach it.
    #[error("The other phone couldn't be reached. Check you're both on the same Wi-Fi.")]
    Unreachable,
    /// Writing here failed.
    #[error("There isn't room on this phone for that file.")]
    NoRoom,
}

fn enc(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => {
                out.push(char::from(b))
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn dec(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        match c {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(
                    u8::from_str_radix(std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?, 16).ok()?,
                );
                i += 2;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// An address on your own network (numbers only here).
fn is_local_v4(h: &str) -> bool {
    let Ok(ip) = h.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let o = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || (o[0] == 100 && (o[1] & 0xC0) == 64)
}

impl Offer {
    /// A new offer for this phone's address and port.
    pub fn new(host: &str, port: u16, app: &str, name: &str) -> Offer {
        Offer {
            host: host.into(),
            port,
            token: b64u(&random_bytes(16)),
            key: random_bytes(32),
            app: app.into(),
            name: name.into(),
        }
    }

    /// The QR code's text.
    pub fn link(&self) -> String {
        format!(
            "{SCHEME}://v1?h={}:{}&t={}&k={}&a={}&n={}",
            self.host,
            self.port,
            self.token,
            b64u(&self.key),
            enc(&self.app),
            enc(&self.name)
        )
    }

    /// Reads a scanned link, or `None` (including when it points anywhere but this Wi-Fi).
    pub fn parse(text: &str) -> Option<Offer> {
        let rest = text.trim().strip_prefix(SCHEME)?.strip_prefix("://")?;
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
            let v = dec(v)?;
            q.retain(|(kk, _)| kk != k);
            q.push((k.to_string(), v));
        }
        let get = |k: &str| q.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
        let hp = get("h")?;
        let (h, p) = hp.rsplit_once(':')?;
        let port = p.parse::<u16>().ok().filter(|&p| p >= 1)?;
        let token = get("t").filter(|t| {
            (16..=40).contains(&t.len())
                && t.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })?;
        let key = unb64u(&get("k")?).ok().filter(|k| k.len() == 32)?;
        let four = h.split('.').count() == 4
            && h.split('.')
                .all(|x| (1..=3).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_digit()));
        if !four || !is_local_v4(h) {
            return None;
        }
        Some(Offer {
            host: h.to_string(),
            port,
            token,
            key,
            app: get("a").unwrap_or_default(),
            name: get("n").unwrap_or_default(),
        })
    }
}

fn read_line(r: &mut impl BufRead) -> std::io::Result<String> {
    let mut out = Vec::new();
    r.by_ref().take(4096).read_until(b'\n', &mut out)?;
    Ok(String::from_utf8_lossy(&out)
        .trim_end_matches(['\r', '\n'])
        .to_string())
}

/// Offers `bytes` once over the Wi-Fi from `host` (this phone's address; the Kotlin `PlentyLan.send`): gives the offer
/// (its link goes in a QR code) and the sender, which ends true once the other phone had it, or false after [WAIT].
pub fn send(
    host: &str,
    app: &str,
    name: &str,
    bytes: Vec<u8>,
) -> std::io::Result<(Offer, std::thread::JoinHandle<bool>)> {
    let listener = TcpListener::bind((host, 0))?;
    let port = listener.local_addr()?.port();
    let offer = Offer::new(host, port, app, name);
    let theirs = offer.clone();
    let bytes = std::sync::Arc::new(bytes);
    let size = bytes.len() as u64;
    let sender = std::thread::spawn(move || {
        let open = || -> std::io::Result<Box<dyn Read>> {
            Ok(Box::new(std::io::Cursor::new(bytes.as_ref().clone())))
        };
        serve(&listener, &theirs, size, &open)
    });
    Ok((offer, sender))
}

/// Serves one fetch of the file (`open` gives it from the start, `size` long), then stops: true once the other phone
/// had it. Another device asking with the wrong token gets nothing. Stops after [WAIT].
pub fn serve(
    listener: &TcpListener,
    offer: &Offer,
    size: u64,
    open: &dyn Fn() -> std::io::Result<Box<dyn Read>>,
) -> bool {
    let until = Instant::now() + WAIT;
    let key = match Key::from_slice(&offer.key) {
        Ok(k) => k,
        Err(_) => return false,
    };
    let _ = listener.set_nonblocking(true);
    while Instant::now() < until {
        let (mut client, _) = match listener.accept() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(_) => return false,
        };
        let _ = client.set_nonblocking(false);
        let _ = client.set_read_timeout(Some(Duration::from_secs(10)));
        let Ok(reader) = client.try_clone() else {
            continue;
        };
        let mut reader = BufReader::new(reader);
        let Ok(request) = read_line(&mut reader) else {
            continue;
        };
        for _ in 0..64 {
            match read_line(&mut reader) {
                Ok(l) if !l.is_empty() => {}
                _ => break,
            }
        }
        let asked = request
            .strip_prefix("GET /")
            .map(|r| r.split(' ').next().unwrap_or(""))
            .unwrap_or("");
        // compared in constant time, so the token can't be guessed a letter at a time
        if !request.starts_with("GET /") || !same(asked.as_bytes(), offer.token.as_bytes()) {
            let _ = client.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            continue;
        }
        if send_to(&mut client, &key, size, open).is_ok() {
            return true;
        }
    }
    false
}

fn send_to(
    client: &mut TcpStream,
    key: &Key,
    size: u64,
    open: &dyn Fn() -> std::io::Result<Box<dyn Read>>,
) -> std::io::Result<()> {
    let mut input = open()?;
    if size <= BIG {
        let mut plain = Vec::new();
        input.read_to_end(&mut plain)?;
        let sealed = boxv1::seal(key, &plain)
            .map_err(|_| std::io::Error::other("seal"))?;
        client.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", sealed.len()).as_bytes())?;
        client.write_all(&sealed)?;
    } else {
        let prefix = random_bytes(7);
        let pieces = size.div_ceil(plenty_crypto::locked::PIECE as u64).max(1);
        let length = MAGIC2.len() as u64 + 7 + size + pieces * 16;
        client.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n").as_bytes())?;
        let header = [MAGIC2, &prefix].concat();
        let mut out = std::io::BufWriter::with_capacity(256 * 1024, &mut *client);
        out.write_all(&header)?;
        plenty_crypto::locked::seal_pieces(key, &prefix, &header, &mut input, &mut out)
            .map_err(|_| std::io::Error::other("seal"))?;
        out.flush()?;
    }
    client.flush()
}

/// Fetches and opens what another phone is offering, into `out` (any size).
pub fn receive(offer: &Offer, out: &mut impl Write) -> Result<(), LanError> {
    let addr = format!("{}:{}", offer.host, offer.port);
    let sock = addr.parse().map_err(|_| LanError::Unreachable)?;
    let mut s = TcpStream::connect_timeout(&sock, Duration::from_secs(8))
        .map_err(|_| LanError::Unreachable)?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
    s.write_all(
        format!(
            "GET /{} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n",
            offer.token
        )
        .as_bytes(),
    )
    .map_err(|_| LanError::Unreachable)?;
    let mut r = BufReader::new(s);
    let status = read_line(&mut r).map_err(|_| LanError::Stopped)?;
    if !status.split(' ').nth(1).is_some_and(|c| c == "200") {
        return Err(LanError::Stopped);
    }
    let mut length: Option<u64> = None;
    for _ in 0..64 {
        let l = read_line(&mut r).map_err(|_| LanError::Stopped)?;
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().ok();
            }
        }
    }
    // the sender always says how much is coming: never take more than that
    let length = length.filter(|&l| l > 0).ok_or(LanError::TooMuch)?;
    let mut body = r.take(length);
    let key = Key::from_slice(&offer.key).map_err(|_| LanError::Damaged)?;
    let mut magic = [0u8; 8];
    let mut got = 0;
    while got < 8 {
        match body.read(magic.get_mut(got..).unwrap_or(&mut [])) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(_) => return Err(LanError::Damaged),
        }
    }
    if got == 8 && magic == MAGIC2 {
        let mut prefix = [0u8; 7];
        body.read_exact(&mut prefix)
            .map_err(|_| LanError::Damaged)?;
        let aad = [&magic[..], &prefix].concat();
        return plenty_crypto::locked::open_pieces(&key, &prefix, &aad, &mut body, out).map_err(
            |e| match e {
                plenty_crypto::CryptoError::TooBig => LanError::NoRoom,
                _ => LanError::Damaged,
            },
        );
    }
    // one sealed box (small files, and phones from before 0.12)
    let mut blob = magic.get(..got).unwrap_or(&[]).to_vec();
    (&mut body)
        .take(MAX_RECEIVE as u64)
        .read_to_end(&mut blob)
        .map_err(|_| LanError::Damaged)?;
    let plain = boxv1::open(&key, &blob).map_err(|_| LanError::Damaged)?;
    out.write_all(&plain).map_err(|_| LanError::NoRoom)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn both_ways(size: usize) {
        let data: Vec<u8> = (0..size).map(|i| (i % 233) as u8).collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let offer = Offer::new(
            "127.0.0.1",
            listener.local_addr().unwrap().port(),
            "notes",
            "Everything from Plenty Notes",
        );
        let parsed = Offer::parse(&offer.link()).unwrap();
        assert_eq!(parsed, offer);
        let d2 = data.clone();
        let o2 = offer.clone();
        let h = std::thread::spawn(move || {
            serve(&listener, &o2, d2.len() as u64, &move || {
                Ok(Box::new(std::io::Cursor::new(d2.clone())) as Box<dyn Read>)
            })
        });
        // someone else on the Wi-Fi with a wrong token gets nothing, and the sender keeps waiting
        let wrong = Offer {
            token: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            ..offer.clone()
        };
        assert!(matches!(
            receive(&wrong, &mut Vec::new()),
            Err(LanError::Stopped)
        ));
        let mut got = Vec::new();
        receive(&offer, &mut got).unwrap();
        assert!(h.join().unwrap());
        assert!(got == data, "{size} bytes came across exactly");
    }

    #[test]
    fn send_once_over_wifi_round_trip() {
        let (offer, sender) = send(
            "127.0.0.1",
            "org.plentysoftware.notes",
            "Recipe",
            b"a long recipe".to_vec(),
        )
        .unwrap();
        let link = offer.link();
        let mut got = Vec::new();
        receive(&Offer::parse(&link).unwrap(), &mut got).unwrap();
        assert_eq!(got, b"a long recipe");
        assert!(sender.join().unwrap());
    }

    #[test]
    fn a_small_file_and_a_big_one() {
        both_ways(5000);
        both_ways(9 * 1024 * 1024 + 7);
    }

    #[test]
    fn only_this_wifi() {
        let o = Offer::new("8.8.8.8", 80, "notes", "x");
        assert!(Offer::parse(&o.link()).is_none());
        let o = Offer::new("192.168.1.9", 80, "notes", "Alice & Bob");
        assert_eq!(Offer::parse(&o.link()).unwrap().name, "Alice & Bob");
    }
}
