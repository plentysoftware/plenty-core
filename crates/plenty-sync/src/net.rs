//! Where plain (unencrypted) http is allowed (the Kotlin `PlentyNet`): only to addresses on your own network (a
//! server at home, a Tailscale address). Everything going out to the internet must be https.
//!
//! Rust reads addresses a little more strictly than Java: a short IPv4 form like `10.1` and an address with a
//! `user@` part are never "on your own network" here (Java would read `10.1` as `10.0.0.1`). Stricter only ever means
//! "use https".
//!
//! ```
//! use plenty_sync::net::{is_local, safe_to_use};
//! assert!(is_local("192.168.1.20"));
//! assert!(is_local("nas.local"));
//! assert!(!is_local("example.com"));
//! assert!(safe_to_use("http://192.168.1.20:8787"));
//! assert!(!safe_to_use("http://example.com"));
//! ```

use std::net::{IpAddr, ToSocketAddrs};

/// A web address in parts: scheme (lower case), host (without `[]`), port, and the rest (path and query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    /// `http` or `https` (or anything else, lower case).
    pub scheme: String,
    /// The host, without IPv6 brackets.
    pub host: String,
    /// The port, if given.
    pub port: Option<u16>,
    /// Everything after the host: path and query, possibly empty.
    pub rest: String,
}

/// Reads `scheme://host[:port][/rest]`, or `None`. No spaces, no `user@`.
///
/// ```
/// let u = plenty_sync::net::parse_url("http://[fd00::1]:8787/api").unwrap();
/// assert_eq!((u.host.as_str(), u.port, u.rest.as_str()), ("fd00::1", Some(8787), "/api"));
/// ```
pub fn parse_url(text: &str) -> Option<Url> {
    let text = text.trim();
    if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme, after) = text.split_once("://")?;
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
    {
        return None;
    }
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let (authority, rest) = after.split_at(end);
    if authority.contains('@') {
        return None;
    }
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, tail) = v6.split_once(']')?;
        let port = match tail {
            "" => None,
            t => Some(t.strip_prefix(':')?.parse::<u16>().ok()?),
        };
        (h.to_string(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() => (h.to_string(), Some(p.parse::<u16>().ok()?)),
            Some((h, _)) => (h.to_string(), None),
            None => (authority.to_string(), None),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(Url {
        scheme: scheme.to_ascii_lowercase(),
        host,
        port,
        rest: rest.to_string(),
    })
}

fn is_literal(h: &str) -> bool {
    (!h.is_empty() && h.bytes().all(|b| b.is_ascii_digit() || b == b'.')) || h.contains(':')
}

/// An address on your own network: private, link-local, loopback, Tailscale, or a local name.
pub fn is_local(host: &str) -> bool {
    let h = host
        .trim()
        .trim_matches(|c| c == '[' || c == ']')
        .to_ascii_lowercase();
    let h = h.trim_end_matches('.');
    if h.is_empty() {
        return false;
    }
    if h == "localhost"
        || [
            ".local",
            ".lan",
            ".home.arpa",
            ".internal",
            ".home",
            ".ts.net",
        ]
        .iter()
        .any(|s| h.ends_with(s))
    {
        return true;
    }
    if !is_literal(h) {
        // a single-label name ("nas") only works at home
        return !h.contains('.');
    }
    h.parse::<IpAddr>().map(is_local_ip).unwrap_or(false)
}

/// An IP address on your own network (as Java's `InetAddress` checks, plus Tailscale's 100.64.0.0/10 and fc00::/7).
///
/// ```
/// use plenty_sync::net::is_local_ip;
/// assert!(is_local_ip("100.101.102.103".parse().unwrap()));
/// assert!(!is_local_ip("8.8.8.8".parse().unwrap()));
/// ```
pub fn is_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_link_local()
                || v4.is_private()
                || (o[0] == 100 && (o[1] & 0xC0) == 64)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_local_ip(IpAddr::V4(v4));
            }
            let s = v6.segments();
            v6.is_loopback()
                || (s[0] & 0xffc0) == 0xfe80 // link-local
                || (s[0] & 0xffc0) == 0xfec0 // site-local (old)
                || (s[0] & 0xfe00) == 0xfc00 // unique local
        }
    }
}

/// An IP address out on the internet (Plenty Core 0.35.3): not one of [`is_local_ip`]'s, and none of the addresses
/// that aren't really anyone's: "this network" (`0.0.0.0/8`, which reaches the phone itself), multicast, broadcast,
/// the documentation, benchmarking and reserved ranges, and IPv6 forms that carry an IPv4 address inside (IPv4-mapped
/// and -compatible, NAT64's `64:ff9b::/96`, 6to4's `2002::/16`), judged by that address; Teredo (`2001::/32`) and
/// the discard range (`100::/64`) never. What an outside fetch ([`crate::http::fetch_outside`]) connects to.
///
/// ```
/// use plenty_sync::net::is_public_ip;
/// assert!(is_public_ip("93.184.216.34".parse().unwrap()));
/// assert!(!is_public_ip("0.0.0.0".parse().unwrap()));
/// assert!(!is_public_ip("64:ff9b::a00:1".parse().unwrap()));
/// ```
pub fn is_public_ip(ip: IpAddr) -> bool {
    if is_local_ip(ip) {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            let nobodys = a == 0
                || a >= 224 // multicast, the reserved 240/4 and broadcast
                || (a == 192 && b == 0 && (c == 0 || c == 2)) // IETF protocol, TEST-NET-1
                || (a == 198 && (b & 0xfe) == 18) // benchmarking
                || (a == 198 && b == 51 && c == 100) // TEST-NET-2
                || (a == 203 && b == 0 && c == 113); // TEST-NET-3
            !nobodys
        }
        IpAddr::V6(v6) => {
            let [s0, s1, s2, s3, s4, s5, s6, s7] = v6.segments();
            let inner = |hi: u16, lo: u16| {
                let [a, b] = hi.to_be_bytes();
                let [c, d] = lo.to_be_bytes();
                IpAddr::V4(std::net::Ipv4Addr::new(a, b, c, d))
            };
            if v6.is_unspecified() || (s0 & 0xff00) == 0xff00 {
                return false; // nothing, or multicast
            }
            if s0 == 0 && s1 == 0 && s2 == 0 && s3 == 0 && s4 == 0 && s5 == 0 {
                return is_public_ip(inner(s6, s7)); // IPv4-compatible (the old form)
            }
            if s0 == 0x64 && s1 == 0xff9b && s2 == 0 && s3 == 0 && s4 == 0 && s5 == 0 {
                return is_public_ip(inner(s6, s7)); // NAT64
            }
            if s0 == 0x2002 {
                return is_public_ip(inner(s1, s2)); // 6to4
            }
            let nobodys = (s0 == 0x2001 && s1 == 0) // Teredo
                || (s0 == 0x2001 && s1 == 0x0db8) // documentation
                || (s0 == 0x0100 && s1 == 0 && s2 == 0 && s3 == 0); // discard
            !nobodys
        }
    }
}

/// A host written as a number rather than a name (Plenty Core 0.35.3): an IPv4 or IPv6 address, with or without
/// brackets, and the short and odd forms a name look-up still reads as one (`127.1`, `2130706433`, `0x7f.1`,
/// `0177.0.0.1`). Link previews only go to names.
///
/// ```
/// use plenty_sync::net::is_ip_literal;
/// assert!(is_ip_literal("[2606:4700::1]"));
/// assert!(is_ip_literal("0x7f.1"));
/// assert!(!is_ip_literal("example.org"));
/// ```
pub fn is_ip_literal(host: &str) -> bool {
    let h = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if h.is_empty() {
        return false;
    }
    if h.contains(':') || h.parse::<IpAddr>().is_ok() {
        return true;
    }
    // inet_aton's forms: every part a decimal, octal (0…) or hex (0x…) number
    h.split('.').all(|part| {
        let digits = part.strip_prefix("0x").unwrap_or(part);
        !part.is_empty()
            && if part.starts_with("0x") {
                digits.bytes().all(|b| b.is_ascii_hexdigit())
            } else {
                part.bytes().all(|b| b.is_ascii_digit())
            }
    })
}

/// True for https, and for http to an address on your own network.
pub fn safe_to_use(url: &str) -> bool {
    match parse_url(url) {
        Some(u) if u.scheme == "https" => true,
        Some(u) if u.scheme == "http" => is_local(&u.host),
        _ => false,
    }
}

/// Looks a name up: every address it has.
pub type Resolver = dyn Fn(&str) -> Option<Vec<IpAddr>> + Send + Sync;

/// The phone's own name lookup.
pub fn system_resolve(host: &str) -> Option<Vec<IpAddr>> {
    (host, 0u16)
        .to_socket_addrs()
        .ok()
        .map(|a| a.map(|s| s.ip()).collect())
}

/// Like [safe_to_use], but for plain http to a name ("nas.lan", "server") every address the name has must be on your
/// own network: a name only sounds local, and a search domain or a bad DNS answer can point it at the internet.
/// Numbers need no lookup. Does a lookup: never on the screen's thread.
///
/// ```
/// use plenty_sync::net::safe_to_connect;
/// let to_internet = |_: &str| Some(vec!["8.8.8.8".parse().unwrap()]);
/// assert!(!safe_to_connect("http://nas.lan:8787/", &to_internet));
/// assert!(safe_to_connect("http://192.168.1.2/", &to_internet));
/// ```
pub fn safe_to_connect(url: &str, resolve: &Resolver) -> bool {
    if !safe_to_use(url) {
        return false;
    }
    let Some(u) = parse_url(url) else {
        return false;
    };
    if u.scheme == "https" || is_literal(&u.host) {
        return true;
    }
    match resolve(&u.host) {
        Some(found) => !found.is_empty() && found.into_iter().all(is_local_ip),
        None => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn public_addresses_only() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        for public in [
            "93.184.216.34",
            "1.1.1.1",
            "2606:4700::1111",
            "2002:5db8:d822::1",
            "64:ff9b::5db8:d822",
        ] {
            assert!(is_public_ip(ip(public)), "{public}");
        }
        for not in [
            "0.0.0.0",
            "0.1.2.3",
            "127.0.0.1",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "192.0.0.8",
            "192.0.2.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:c0a8:101::1",
            "2001::1",
            "2001:db8::1",
            "100::1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
        ] {
            assert!(!is_public_ip(ip(not)), "{not}");
        }
    }

    #[test]
    fn numbers_written_as_hosts() {
        for literal in [
            "93.184.216.34",
            "[2606:4700::1]",
            "2606:4700::1",
            "127.1",
            "2130706433",
            "0x7f.1",
            "0x7F000001",
            "0177.0.0.1",
            "10.0.0.1.",
        ] {
            assert!(is_ip_literal(literal), "{literal}");
        }
        for name in [
            "example.org",
            "1password.com",
            "x.0x",
            "123.example",
            "a1.b2",
            "",
        ] {
            assert!(!is_ip_literal(name), "{name}");
        }
    }

    #[test]
    fn local_and_not() {
        for h in [
            "localhost",
            "nas",
            "nas.lan",
            "x.home.arpa",
            "box.ts.net",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.0.1",
            "169.254.1.1",
            "127.0.0.1",
            "100.64.0.1",
            "::1",
            "fd12::1",
            "fe80::1",
            "::ffff:192.168.1.1",
            "[fd00::2]",
            "NAS.LOCAL.",
        ] {
            assert!(is_local(h), "{h}");
        }
        for h in [
            "",
            "example.com",
            "8.8.8.8",
            "100.128.0.1",
            "172.32.0.1",
            "2001:db8::1",
            "999.1.1.1",
            "10.1",
            "0.0.0.0",
        ] {
            assert!(!is_local(h), "{h}");
        }
    }

    #[test]
    fn urls() {
        assert!(parse_url("https://a b").is_none());
        assert!(parse_url("http://user@nas.lan/").is_none());
        assert!(parse_url("http://:80/").is_none());
        assert!(parse_url("http://nas:99999/").is_none());
        assert_eq!(parse_url("HTTPS://Example.com").unwrap().scheme, "https");
    }
}
