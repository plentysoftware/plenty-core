//! Checking a link before it opens, on the phone (Plenty Code Scanner handover §5.4 and §8 "Link checks"): the real
//! site name (the public suffix list), names written to look like another site's (punycode, mixed alphabets,
//! look-alike letters such as "rn" for "m"), number addresses, a sign-in before the name, very long chains of names,
//! plain `http`, links that open an app, and short-link services. And tracking parts taken off, the original kept.
//! Nothing here goes online; [`MAX_HOPS`] and friends are the rules for "Find out where it goes", which the app runs
//! through Plenty Core's network piece only when the person switched it on.
//!
//! ```
//! use plenty_codes::link::{check, Warning};
//! let c = check("http://paypa1.com/login");
//! assert_eq!(c.site, "paypa1.com");
//! assert_eq!(c.warnings.first(), Some(&Warning::LookAlike { real: "paypal.com".into() }));
//! assert!(c.warnings.contains(&Warning::NotSecure));
//! ```

/// "Find out where it goes": the most redirects followed.
pub const MAX_HOPS: usize = 10;
/// "Find out where it goes": seconds before giving up.
pub const TIMEOUT_SECS: u64 = 10;

/// Short-link services: Codes can't see where they go until they open (updated with releases).
pub const SHORTENERS: &[&str] = &[
    "bit.ly",
    "bitly.com",
    "tinyurl.com",
    "t.co",
    "goo.gl",
    "ow.ly",
    "is.gd",
    "buff.ly",
    "rebrand.ly",
    "cutt.ly",
    "shorturl.at",
    "tiny.cc",
    "rb.gy",
    "s.id",
    "lnkd.in",
    "bit.do",
    "t.ly",
    "qrco.de",
    "shorturl.com",
    "v.gd",
    "short.io",
    "tiny.one",
    "surl.li",
    "linktr.ee",
    "trib.al",
    "dlvr.it",
    "fb.me",
    "amzn.to",
    "amzn.eu",
    "youtu.be",
    "spoti.fi",
    "wp.me",
    "bl.ink",
    "clck.ru",
    "u.to",
    "x.co",
    "qr.net",
    "qrs.ly",
    "1url.com",
    "shor.by",
];

/// Well-known sites that look-alike names pretend to be (Australian banks, government and everyday services;
/// updated with releases). Only their registrable names.
pub const KNOWN_SITES: &[&str] = &[
    "commbank.com.au",
    "westpac.com.au",
    "anz.com.au",
    "anz.com",
    "nab.com.au",
    "stgeorge.com.au",
    "bankofmelbourne.com.au",
    "banksa.com.au",
    "ing.com.au",
    "macquarie.com.au",
    "suncorp.com.au",
    "bendigobank.com.au",
    "boq.com.au",
    "ubank.com.au",
    "amp.com.au",
    "mygov.au",
    "my.gov.au",
    "ato.gov.au",
    "servicesaustralia.gov.au",
    "medicare.gov.au",
    "auspost.com.au",
    "australiapost.com.au",
    "linkt.com.au",
    "service.nsw.gov.au",
    "vicroads.vic.gov.au",
    "telstra.com.au",
    "optus.com.au",
    "vodafone.com.au",
    "aussiebroadband.com.au",
    "agl.com.au",
    "originenergy.com.au",
    "woolworths.com.au",
    "coles.com.au",
    "aldi.com.au",
    "bunnings.com.au",
    "kmart.com.au",
    "jbhifi.com.au",
    "paypal.com",
    "google.com",
    "gmail.com",
    "apple.com",
    "icloud.com",
    "microsoft.com",
    "outlook.com",
    "live.com",
    "office.com",
    "amazon.com",
    "amazon.com.au",
    "ebay.com",
    "ebay.com.au",
    "facebook.com",
    "instagram.com",
    "whatsapp.com",
    "netflix.com",
    "spotify.com",
    "youtube.com",
    "linkedin.com",
    "dropbox.com",
    "github.com",
    "afterpay.com",
    "zip.co",
    "binance.com",
    "coinbase.com",
    "dhl.com",
    "fedex.com",
    "ups.com",
    "steamcommunity.com",
    "steampowered.com",
    "roblox.com",
    "x.com",
    "twitter.com",
    "tiktok.com",
    "booking.com",
    "airbnb.com",
    "uber.com",
];

/// Query parts that only track people. Keys starting `utm_` go too; `si` only on YouTube and Spotify.
pub const TRACKING: &[&str] = &[
    "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "mc_cid", "mc_eid", "igshid",
    "ref_src", "_hsenc", "_hsmi", "yclid", "twclid",
];

/// Something wrong with a link, worst first when sorted.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Warning {
    /// "Look-alike name": the name is written to look like `real`.
    LookAlike {
        /// The site it could be pretending to be.
        real: String,
    },
    /// Letters from more than one alphabet in one name (Latin with Cyrillic, say).
    MixedAlphabets,
    /// The name is written in punycode (`xn--`): letters from another alphabet.
    Punycode,
    /// Another well-known site's name sits in front of the real one (`paypal.com.example.net`).
    NameInFront {
        /// The well-known name.
        shown: String,
    },
    /// A sign-in before the name (`user@host`), which hides the real site.
    SignIn,
    /// "A number, not a name".
    NumberAddress,
    /// "Opens an app".
    OpensApp,
    /// "Short link".
    ShortLink,
    /// "Not a secure link".
    NotSecure,
    /// A very long chain of names before the site's.
    LongChain,
}

/// A part of the shown name to mark, in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// The first character.
    pub start: usize,
    /// How many.
    pub len: usize,
}

/// What the check found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Checked {
    /// The link as given.
    pub original: String,
    /// The link with tracking parts taken off (the same as `original` when there were none).
    pub cleaned: String,
    /// How many tracking parts came off.
    pub tracking_removed: usize,
    /// The real site name ("bluegumbank.com.au"), in its own letters ("" for app links).
    pub site: String,
    /// The whole host, in its own letters.
    pub host: String,
    /// `https`, `http`, or the app's scheme.
    pub scheme: String,
    /// Warnings, worst first.
    pub warnings: Vec<Warning>,
    /// Suspicious letters in `site` (the "rn" in "bluegurnbank").
    pub marks: Vec<Mark>,
}

impl Checked {
    /// No warnings.
    pub fn safe(&self) -> bool {
        self.warnings.is_empty()
    }
}

/// Look-alike letter groups and what they pretend to be.
const CONFUSE: &[(&str, &str)] = &[
    ("rn", "m"),
    ("vv", "w"),
    ("cl", "d"),
    ("0", "o"),
    ("1", "l"),
    ("3", "e"),
    ("5", "s"),
    ("а", "a"),
    ("е", "e"),
    ("о", "o"),
    ("р", "p"),
    ("с", "c"),
    ("у", "y"),
    ("х", "x"),
    ("і", "i"),
    ("ј", "j"),
    ("ѕ", "s"),
    ("ԁ", "d"),
    ("һ", "h"),
    ("ӏ", "l"),
    ("ο", "o"),
    ("α", "a"),
    ("ν", "v"),
    ("ρ", "p"),
    ("ɡ", "g"),
    ("ı", "i"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Common,
    Latin,
    Greek,
    Cyrillic,
    Other(u32),
}

fn script(c: char) -> Script {
    let u = c as u32;
    match u {
        0x30..=0x39 | 0x2d | 0x2e | 0x5f => Script::Common,
        0x41..=0x5a | 0x61..=0x7a | 0xc0..=0x24f | 0x1e00..=0x1eff => Script::Latin,
        0x370..=0x3ff | 0x1f00..=0x1fff => Script::Greek,
        0x400..=0x52f | 0x2de0..=0x2dff | 0xa640..=0xa69f => Script::Cyrillic,
        _ => Script::Other(u >> 7),
    }
}

fn mixed(label: &str) -> bool {
    let mut seen: Option<Script> = None;
    for c in label.chars() {
        let s = script(c);
        if s == Script::Common {
            continue;
        }
        match seen {
            None => seen = Some(s),
            Some(x) if x != s => return true,
            _ => {}
        }
    }
    false
}

/// The name with look-alike letters turned into what they pretend to be, and where they were.
fn skeleton(name: &str) -> (String, Vec<Mark>) {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    let mut marks = Vec::new();
    let mut i = 0;
    'outer: while i < chars.len() {
        for (fake, real) in CONFUSE {
            let f: Vec<char> = fake.chars().collect();
            if chars.get(i..i + f.len()) == Some(f.as_slice()) {
                out.push_str(real);
                marks.push(Mark {
                    start: i,
                    len: f.len(),
                });
                i += f.len();
                continue 'outer;
            }
        }
        if let Some(c) = chars.get(i) {
            out.extend(c.to_lowercase());
        }
        i += 1;
    }
    (out, marks)
}

fn registrable(host: &str) -> String {
    psl::domain_str(host).unwrap_or(host).to_string()
}

fn to_unicode(host: &str) -> String {
    let (u, r) = idna::domain_to_unicode(host);
    if r.is_ok() {
        u
    } else {
        host.to_string()
    }
}

/// Checks a link (offline).
pub fn check(link: &str) -> Checked {
    let original = link.trim().to_string();
    let with_scheme = if original.to_ascii_lowercase().starts_with("www.") {
        format!("https://{original}")
    } else {
        original.clone()
    };
    let (cleaned, tracking_removed) = strip_tracking(&original);
    let mut out = Checked {
        original: original.clone(),
        cleaned,
        tracking_removed,
        ..Checked::default()
    };
    let Ok(u) = url::Url::parse(&with_scheme) else {
        out.warnings.push(Warning::OpensApp);
        return out;
    };
    out.scheme = u.scheme().to_ascii_lowercase();
    if out.scheme != "http" && out.scheme != "https" {
        out.warnings.push(Warning::OpensApp);
        return out;
    }
    if out.scheme == "http" {
        out.warnings.push(Warning::NotSecure);
    }
    if !u.username().is_empty() || u.password().is_some() {
        out.warnings.push(Warning::SignIn);
    }
    match u.host() {
        Some(url::Host::Ipv4(_)) | Some(url::Host::Ipv6(_)) => {
            out.host = u.host_str().unwrap_or("").to_string();
            out.site = out.host.clone();
            out.warnings.push(Warning::NumberAddress);
        }
        Some(url::Host::Domain(d)) => {
            let ascii = d.trim_end_matches('.').to_ascii_lowercase();
            let site_ascii = registrable(&ascii);
            out.host = to_unicode(&ascii);
            out.site = to_unicode(&site_ascii);
            names(&mut out, &ascii, &site_ascii);
        }
        None => out.warnings.push(Warning::OpensApp),
    }
    out.warnings.sort();
    out.warnings.dedup();
    out
}

fn names(out: &mut Checked, ascii: &str, site_ascii: &str) {
    if ascii.split('.').any(|l| l.starts_with("xn--")) {
        out.warnings.push(Warning::Punycode);
    }
    if out.site.split('.').any(mixed) {
        out.warnings.push(Warning::MixedAlphabets);
    }
    let site = out.site.clone();
    if !KNOWN_SITES.contains(&site.as_str()) {
        let first = site.split('.').next().unwrap_or("");
        let (skel, marks) = skeleton(first);
        for known in KNOWN_SITES {
            let kfirst = known.split('.').next().unwrap_or("");
            if skel == kfirst && first != kfirst && !marks.is_empty() {
                out.warnings.push(Warning::LookAlike {
                    real: known.to_string(),
                });
                out.marks = marks;
                break;
            }
        }
    }
    let sub = ascii
        .strip_suffix(site_ascii)
        .unwrap_or("")
        .trim_end_matches('.');
    if !sub.is_empty() {
        let sub_u = to_unicode(sub);
        for known in KNOWN_SITES {
            if (sub_u == *known
                || sub_u.ends_with(&format!(".{known}"))
                || sub_u.contains(&format!("{known}.")))
                && *known != site
            {
                out.warnings.push(Warning::NameInFront {
                    shown: known.to_string(),
                });
                break;
            }
        }
        if sub.split('.').count() >= 4 || ascii.len() > 80 {
            out.warnings.push(Warning::LongChain);
        }
    }
    if SHORTENERS.contains(&site.as_str()) || SHORTENERS.contains(&out.host.as_str()) {
        out.warnings.push(Warning::ShortLink);
    }
}

fn is_tracking(key: &str, host: &str) -> bool {
    let k = key.to_ascii_lowercase();
    if k.starts_with("utm_") || TRACKING.contains(&k.as_str()) {
        return true;
    }
    let h = host.trim_start_matches("www.").trim_start_matches("m.");
    k == "si" && (h == "youtube.com" || h == "youtu.be" || h == "open.spotify.com")
}

/// Takes tracking parts off a link, leaving everything else exactly as written. Returns the link and how many came
/// off.
pub fn strip_tracking(link: &str) -> (String, usize) {
    let Some((before, after)) = link.split_once('?') else {
        return (link.to_string(), 0);
    };
    let (query, fragment) = match after.split_once('#') {
        Some((q, f)) => (q, Some(f)),
        None => (after, None),
    };
    let host = url::Url::parse(link)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .unwrap_or_default();
    let mut kept = Vec::new();
    let mut gone = 0;
    for part in query.split('&') {
        let key = part.split('=').next().unwrap_or("");
        if !part.is_empty() && is_tracking(key, &host) {
            gone += 1;
        } else if !part.is_empty() {
            kept.push(part);
        }
    }
    if gone == 0 {
        return (link.to_string(), 0);
    }
    let mut out = before.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(f) = fragment {
        out.push('#');
        out.push_str(f);
    }
    (out, gone)
}

/// Whether "Find out where it goes" may ask this address: `http` or `https` only, never this phone, the local
/// network or a number address in a private range.
pub fn may_ask(address: &str) -> bool {
    let Ok(u) = url::Url::parse(address) else {
        return false;
    };
    if u.scheme() != "https" && u.scheme() != "http" {
        return false;
    }
    match u.host() {
        Some(url::Host::Ipv4(ip)) => {
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified())
        }
        Some(url::Host::Ipv6(ip)) => {
            !(ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00)
        }
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            !(d == "localhost"
                || d.ends_with(".local")
                || d.ends_with(".localhost")
                || d.ends_with(".internal")
                || !d.contains('.'))
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_links_are_safe_and_named() {
        let c = check("https://shop.bunnings.com.au/p/123?utm_source=qr&id=5&fbclid=x#top");
        assert!(c.safe(), "{:?}", c.warnings);
        assert_eq!(c.site, "bunnings.com.au");
        assert_eq!(c.tracking_removed, 2);
        assert_eq!(c.cleaned, "https://shop.bunnings.com.au/p/123?id=5#top");
        assert_eq!(check("www.ato.gov.au").site, "ato.gov.au");
    }

    #[test]
    fn look_alikes_are_caught_and_marked() {
        let c = check("https://cornmbank.com.au/login");
        assert_eq!(
            c.warnings,
            vec![Warning::LookAlike {
                real: "commbank.com.au".into()
            }]
        );
        assert_eq!(c.marks, vec![Mark { start: 2, len: 2 }]);
        assert!(matches!(
            check("https://paypa1.com").warnings[0],
            Warning::LookAlike { .. }
        ));
        assert!(check("https://modern.com.au").safe());
    }

    #[test]
    fn other_alphabets_and_punycode() {
        let c = check("https://pаypal.com"); // Cyrillic а
        assert!(c.warnings.contains(&Warning::Punycode));
        assert!(c.warnings.contains(&Warning::MixedAlphabets));
        assert!(matches!(c.warnings[0], Warning::LookAlike { .. }));
        assert_eq!(c.site, "pаypal.com");
    }

    #[test]
    fn numbers_sign_ins_chains_apps_short_links_http() {
        assert_eq!(
            check("https://203.0.113.9/x").warnings,
            vec![Warning::NumberAddress]
        );
        assert!(check("https://www.google.com@evil.example/")
            .warnings
            .contains(&Warning::SignIn));
        assert_eq!(
            check("https://bit.ly/abc").warnings,
            vec![Warning::ShortLink]
        );
        assert_eq!(
            check("intent://x#Intent;end").warnings,
            vec![Warning::OpensApp]
        );
        assert_eq!(
            check("market://details?id=x").warnings,
            vec![Warning::OpensApp]
        );
        assert_eq!(
            check("http://example.com").warnings,
            vec![Warning::NotSecure]
        );
        let c = check("https://paypal.com.secure.example.net/");
        assert_eq!(c.site, "example.net");
        assert!(c.warnings.contains(&Warning::NameInFront {
            shown: "paypal.com".into()
        }));
        assert!(check("https://a.b.c.d.e.example.com")
            .warnings
            .contains(&Warning::LongChain));
    }

    #[test]
    fn tracking_parts() {
        assert_eq!(strip_tracking("https://x.com/a").1, 0);
        assert_eq!(
            strip_tracking("https://youtu.be/v?si=abc&t=3"),
            ("https://youtu.be/v?t=3".into(), 1)
        );
        assert_eq!(strip_tracking("https://example.com/?si=abc").1, 0);
        assert_eq!(
            strip_tracking("https://x.com/?utm_a=1&UTM_B=2"),
            ("https://x.com/".into(), 2)
        );
    }

    #[test]
    fn find_out_where_it_goes_never_asks_local_addresses() {
        assert!(may_ask("https://bit.ly/x"));
        for a in [
            "http://localhost/",
            "http://192.168.1.1/",
            "http://10.0.0.1/",
            "file:///etc",
            "http://printer.local/",
            "http://[::1]/",
            "http://router/",
        ] {
            assert!(!may_ask(a), "{a}");
        }
    }

    #[test]
    fn junk_never_panics() {
        for l in [
            "",
            "http://",
            "https://.",
            "😀",
            "https://xn--/",
            "https://%zz",
            "a:b",
        ] {
            let _ = check(l);
            let _ = strip_tracking(l);
        }
    }
}
