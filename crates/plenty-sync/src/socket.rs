//! Plain TCP connections with hard time limits (Plenty Core, branch `weather-core`, for Plenty Weather's own FTP
//! client to BOM's radar server, and any app that must speak a plain protocol): every address of a host tried side
//! by side, IPv6 and IPv4 taking turns a quarter of a second apart ("happy eyeballs", RFC 8305), the first to answer
//! kept; a limit on connecting, on each read, and on the whole conversation. Pure Rust (the standard library), so it
//! runs the same on the phone and the computer. Nothing about the person goes in a log.
//!
//! ```no_run
//! use plenty_sync::socket::{Limits, Socket};
//! let mut s = Socket::connect("ftp.bom.gov.au", 21, Limits::seconds(8, 15, 60)).unwrap();
//! let hello = s.read_line(4096).unwrap();
//! s.write_all(b"QUIT\r\n").unwrap();
//! # let _ = hello;
//! ```

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long one attempt has before the next address is tried alongside it (RFC 8305's suggested 250 ms).
pub const ATTEMPT_DELAY: Duration = Duration::from_millis(250);

/// Why a connection failed, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SocketError {
    /// The name didn't lead to any address.
    #[error("Couldn't find that server. Check the phone is online.")]
    NoAddress,
    /// No address answered (refused, unreachable).
    #[error("The server couldn't be reached.")]
    Unreachable,
    /// A time limit ran out.
    #[error("The server took too long to answer.")]
    TimedOut,
    /// More came than the limit allows.
    #[error("The answer was too big.")]
    TooBig,
    /// The other side closed the connection part of the way.
    #[error("The connection closed part of the way.")]
    Closed,
    /// Sending or receiving failed.
    #[error("The connection broke.")]
    Broken,
}

impl SocketError {
    fn from_io(e: &std::io::Error) -> SocketError {
        use std::io::ErrorKind::*;
        match e.kind() {
            TimedOut | WouldBlock => SocketError::TimedOut,
            ConnectionRefused | AddrNotAvailable | NotConnected | HostUnreachable
            | NetworkUnreachable => SocketError::Unreachable,
            UnexpectedEof | ConnectionReset | ConnectionAborted | BrokenPipe => SocketError::Closed,
            _ => SocketError::Broken,
        }
    }
}

/// The time limits on one conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// To connect (all addresses together).
    pub connect: Duration,
    /// For each read to bring something.
    pub read: Duration,
    /// For everything, from the first look-up to the last byte: the hard limit.
    pub total: Duration,
}

impl Limits {
    /// Limits in whole seconds: connect, each read, the whole thing.
    pub fn seconds(connect: u64, read: u64, total: u64) -> Limits {
        Limits {
            connect: Duration::from_secs(connect),
            read: Duration::from_secs(read),
            total: Duration::from_secs(total),
        }
    }
}

/// The order addresses are tried in (RFC 8305 §4): the families take turns, starting with the family of the first
/// address the look-up gave (the phone's own preference), each family keeping its own order.
///
/// ```
/// use plenty_sync::socket::order;
/// let a: Vec<std::net::SocketAddr> = ["[::1]:21", "[::2]:21", "10.0.0.1:21", "10.0.0.2:21"]
///     .iter().map(|s| s.parse().unwrap()).collect();
/// let o: Vec<String> = order(&a).iter().map(|s| s.to_string()).collect();
/// assert_eq!(o, ["[::1]:21", "10.0.0.1:21", "[::2]:21", "10.0.0.2:21"]);
/// ```
pub fn order(addrs: &[SocketAddr]) -> Vec<SocketAddr> {
    let Some(first) = addrs.first() else {
        return Vec::new();
    };
    let six_first = first.is_ipv6();
    let (mut a, mut b): (Vec<SocketAddr>, Vec<SocketAddr>) =
        addrs.iter().partition(|x| x.is_ipv6() == six_first);
    a.reverse();
    b.reverse();
    let mut out = Vec::with_capacity(addrs.len());
    loop {
        match (a.pop(), b.pop()) {
            (None, None) => break,
            (x, y) => {
                out.extend(x);
                out.extend(y);
            }
        }
    }
    let mut seen = Vec::with_capacity(out.len());
    out.retain(|x| {
        if seen.contains(x) {
            false
        } else {
            seen.push(*x);
            true
        }
    });
    out
}

/// Connects to the first of `addrs` to answer, trying them side by side in [`order`]: the next one starts
/// [`ATTEMPT_DELAY`] after the last, or at once when the last failed. Gives up after `limit`. The slower attempts
/// finish on their own threads and are closed.
pub fn race(addrs: &[SocketAddr], limit: Duration) -> Result<TcpStream, SocketError> {
    let ordered = order(addrs);
    if ordered.is_empty() {
        return Err(SocketError::NoAddress);
    }
    let deadline = Instant::now() + limit;
    let (tx, rx) = mpsc::channel::<Result<TcpStream, SocketError>>();
    let mut next = 0usize;
    let mut running = 0usize;
    let mut next_start = Instant::now();
    let mut last = SocketError::Unreachable;
    loop {
        let now = Instant::now();
        if now >= deadline {
            return Err(SocketError::TimedOut);
        }
        if next < ordered.len() && (running == 0 || now >= next_start) {
            if let Some(addr) = ordered.get(next).copied() {
                let tx = tx.clone();
                let left = deadline.saturating_duration_since(now);
                std::thread::spawn(move || {
                    let r = TcpStream::connect_timeout(&addr, left)
                        .map_err(|e| SocketError::from_io(&e));
                    // the race may be over; then the stream is simply closed
                    let _ = tx.send(r);
                });
            }
            next += 1;
            running += 1;
            next_start = now + ATTEMPT_DELAY;
        }
        let until = if next < ordered.len() {
            next_start.min(deadline)
        } else {
            deadline
        };
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(e)) => {
                running = running.saturating_sub(1);
                last = e;
                if running == 0 && next >= ordered.len() {
                    return Err(last);
                }
                // a failure starts the next one straight away
                next_start = Instant::now();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(last),
        }
    }
}

/// Looks up `host`'s addresses, giving up after `limit` (the system's look-up has no limit of its own, so it runs on
/// a thread of its own and is left to finish).
pub fn resolve(host: &str, port: u16, limit: Duration) -> Result<Vec<SocketAddr>, SocketError> {
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<std::net::IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let (tx, rx) = mpsc::channel();
    let name = host.to_string();
    std::thread::spawn(move || {
        let r: Option<Vec<SocketAddr>> = (name.as_str(), port)
            .to_socket_addrs()
            .ok()
            .map(|i| i.collect());
        let _ = tx.send(r);
    });
    match rx.recv_timeout(limit) {
        Ok(Some(a)) if !a.is_empty() => Ok(a),
        Ok(_) => Err(SocketError::NoAddress),
        Err(_) => Err(SocketError::TimedOut),
    }
}

/// One plain TCP connection under [`Limits`]. Every read and write keeps to the whole conversation's deadline.
#[derive(Debug)]
pub struct Socket {
    stream: TcpStream,
    read: Duration,
    deadline: Instant,
    kept: Vec<u8>,
}

impl Socket {
    /// Connects to `host` (a name or an address) on `port`. The whole conversation must end within
    /// `limits.total` from now.
    pub fn connect(host: &str, port: u16, limits: Limits) -> Result<Socket, SocketError> {
        let deadline = Instant::now() + limits.total;
        Socket::connect_until(host, port, limits, deadline)
    }

    /// As [`Socket::connect`], keeping to an earlier conversation's deadline (FTP's data connection shares the
    /// control connection's: [`Socket::deadline`]).
    pub fn connect_until(
        host: &str,
        port: u16,
        limits: Limits,
        deadline: Instant,
    ) -> Result<Socket, SocketError> {
        // offline mode stops this too (crate::outside); else noted for What this app sent
        if !crate::outside::may_go(host) {
            return Err(SocketError::Unreachable);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let connect = limits.connect.min(left);
        let start = Instant::now();
        let addrs = resolve(host, port, connect)?;
        let connect = connect.saturating_sub(start.elapsed());
        let stream = race(&addrs, connect)?;
        let _ = stream.set_nodelay(true);
        Ok(Socket {
            stream,
            read: limits.read,
            deadline,
            kept: Vec::new(),
        })
    }

    /// When everything must be done by.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// The address it's connected to.
    pub fn peer(&self) -> Option<SocketAddr> {
        self.stream.peer_addr().ok()
    }

    fn left(&self) -> Result<Duration, SocketError> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            Err(SocketError::TimedOut)
        } else {
            Ok(left)
        }
    }

    /// Sends all of `bytes`.
    pub fn write_all(&mut self, bytes: &[u8]) -> Result<(), SocketError> {
        let left = self.left()?;
        let _ = self.stream.set_write_timeout(Some(self.read.min(left)));
        self.stream
            .write_all(bytes)
            .and_then(|_| self.stream.flush())
            .map_err(|e| SocketError::from_io(&e))
    }

    /// Reads some bytes (0 when the other side has closed), within the read limit and the deadline.
    pub fn read_some(&mut self, buf: &mut [u8]) -> Result<usize, SocketError> {
        if !self.kept.is_empty() {
            let n = self.kept.len().min(buf.len());
            if let (Some(dst), Some(src)) = (buf.get_mut(..n), self.kept.get(..n)) {
                dst.copy_from_slice(src);
            }
            self.kept.drain(..n);
            return Ok(n);
        }
        loop {
            let left = self.left()?;
            let _ = self.stream.set_read_timeout(Some(self.read.min(left)));
            match self.stream.read(buf) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(SocketError::from_io(&e)),
            }
        }
    }

    /// One line, without its `\r\n` (or `\n`); None when the other side closed before any of it. A line longer than
    /// `max` bytes is [`SocketError::TooBig`]. Bytes that aren't UTF-8 are replaced.
    pub fn read_line(&mut self, max: usize) -> Result<Option<String>, SocketError> {
        let mut line: Vec<u8> = Vec::new();
        let mut buf = [0u8; 2048];
        loop {
            if let Some(at) = self.kept.iter().position(|b| *b == b'\n') {
                line.extend(self.kept.drain(..=at));
                break;
            }
            line.append(&mut self.kept);
            if line.len() > max {
                return Err(SocketError::TooBig);
            }
            let left = self.left()?;
            let _ = self.stream.set_read_timeout(Some(self.read.min(left)));
            let n = match self.stream.read(&mut buf) {
                Ok(0) if line.is_empty() => return Ok(None),
                Ok(0) => return Err(SocketError::Closed),
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(SocketError::from_io(&e)),
            };
            self.kept.extend_from_slice(buf.get(..n).unwrap_or(&[]));
        }
        if line.len() > max + 2 {
            return Err(SocketError::TooBig);
        }
        while matches!(line.last(), Some(b'\n' | b'\r')) {
            line.pop();
        }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    }

    /// Everything until the other side closes, up to `max` bytes ([`SocketError::TooBig`] past it).
    pub fn read_to_end(&mut self, max: usize) -> Result<Vec<u8>, SocketError> {
        let mut out = std::mem::take(&mut self.kept);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if out.len() > max {
                return Err(SocketError::TooBig);
            }
            match self.read_some(&mut buf)? {
                0 => break,
                n => out.extend_from_slice(buf.get(..n).unwrap_or(&[])),
            }
        }
        if out.len() > max {
            return Err(SocketError::TooBig);
        }
        Ok(out)
    }

    /// Closes both ways now.
    pub fn close(self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[test]
    fn order_starts_with_the_first_family() {
        let a = [addr("10.0.0.1:1"), addr("[::1]:1"), addr("[::2]:1")];
        assert_eq!(order(&a), vec![a[0], a[1], a[2]]);
        assert!(order(&[]).is_empty());
        let dup = [addr("10.0.0.1:1"), addr("10.0.0.1:1")];
        assert_eq!(order(&dup).len(), 1);
    }

    #[test]
    fn race_finds_the_one_that_answers() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let good = l.local_addr().unwrap();
        // a closed port answers "refused" at once; the good one still wins
        let closed = {
            let t = TcpListener::bind("127.0.0.1:0").unwrap();
            t.local_addr().unwrap()
        };
        let s = race(&[closed, good], Duration::from_secs(5)).unwrap();
        assert_eq!(s.peer_addr().unwrap(), good);
    }

    #[test]
    fn race_says_why_when_none_answers() {
        let closed = {
            let t = TcpListener::bind("127.0.0.1:0").unwrap();
            t.local_addr().unwrap()
        };
        assert_eq!(
            race(&[closed], Duration::from_secs(5)).unwrap_err(),
            SocketError::Unreachable
        );
        assert_eq!(
            race(&[], Duration::from_secs(1)).unwrap_err(),
            SocketError::NoAddress
        );
    }

    #[test]
    fn lines_limits_and_the_end() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            c.write_all(b"220-Welcome\r\n220 ready\r\n").unwrap();
            let mut got = [0u8; 6];
            c.read_exact(&mut got).unwrap();
            assert_eq!(&got, b"QUIT\r\n");
            c.write_all(&[7u8; 100]).unwrap();
        });
        let mut s = Socket::connect("127.0.0.1", port, Limits::seconds(2, 2, 5)).unwrap();
        assert_eq!(s.read_line(100).unwrap().unwrap(), "220-Welcome");
        assert_eq!(s.read_line(100).unwrap().unwrap(), "220 ready");
        s.write_all(b"QUIT\r\n").unwrap();
        server.join().unwrap();
        assert_eq!(s.read_to_end(1000).unwrap().len(), 100);
        assert_eq!(s.read_line(100).unwrap(), None, "closed");
    }

    #[test]
    fn too_big_and_too_slow() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            c.write_all(&[b'x'; 300]).unwrap();
            let (_c2, _) = l.accept().unwrap();
            std::thread::sleep(Duration::from_millis(800));
        });
        let mut s = Socket::connect("127.0.0.1", port, Limits::seconds(2, 2, 5)).unwrap();
        assert_eq!(s.read_to_end(100).unwrap_err(), SocketError::TooBig);
        // the hard limit on the whole thing wins over the read limit
        let limits = Limits {
            connect: Duration::from_secs(2),
            read: Duration::from_secs(10),
            total: Duration::from_millis(300),
        };
        let mut slow = Socket::connect("127.0.0.1", port, limits).unwrap();
        let t = Instant::now();
        assert_eq!(slow.read_line(10).unwrap_err(), SocketError::TimedOut);
        assert!(t.elapsed() < Duration::from_secs(2));
        server.join().unwrap();
    }

    #[test]
    fn a_name_with_no_address() {
        assert!(resolve("no-such-host.invalid", 21, Duration::from_secs(5)).is_err());
        assert_eq!(
            resolve("127.0.0.1", 21, Duration::from_secs(1)).unwrap(),
            vec![addr("127.0.0.1:21")]
        );
    }
}
