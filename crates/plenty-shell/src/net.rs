//! This phone's address on the Wi-Fi (the Kotlin `PlentyLan.localAddress`), for pairing, Move and Send once: Wi-Fi
//! first, then the phone's own hotspot, then anything else that's up; only a private IPv4 address. And a link's
//! preview card ([`preview`], Plenty Core 0.35.3, Talk's T3), fetched only when the person taps to load it.
//!
//! ```
//! use plenty_shell::net::pick;
//! let found = vec![
//!     ("rmnet0".to_string(), vec!["10.20.30.40".parse().unwrap()]),
//!     ("wlan0".to_string(), vec!["fe80::1".parse().unwrap(), "192.168.1.7".parse().unwrap()]),
//! ];
//! assert_eq!(pick(&found), Some("192.168.1.7".parse().unwrap()));
//! ```

use std::net::IpAddr;

mod link_preview;
pub use link_preview::{
    check_address, next_address, picture_kind, preview, preview_in_background, read_page, Picture,
    PictureKind, Preview, PreviewError, LINE_MOST, MOST_REDIRECTS, PAGE_MOST, PAGE_TIME,
    PICTURE_MOST, PICTURE_TIME, SITE_MOST, TITLE_MOST,
};

/// The address to offer, from each interface that's up (not loopback or virtual) with its addresses.
pub fn pick(interfaces: &[(String, Vec<IpAddr>)]) -> Option<IpAddr> {
    let rank = |name: &str| {
        if name.starts_with("wlan") {
            0
        } else if name.starts_with("ap") || name.starts_with("swlan") {
            1
        } else {
            2
        }
    };
    let mut sorted: Vec<&(String, Vec<IpAddr>)> = interfaces.iter().collect();
    sorted.sort_by_key(|(n, _)| rank(n));
    sorted
        .iter()
        .flat_map(|(_, a)| a.iter())
        .find(|a| matches!(a, IpAddr::V4(v4) if v4.is_private()))
        .copied()
}

/// This phone's address on the Wi-Fi, or none (not on Wi-Fi).
#[cfg(target_os = "android")]
pub fn local_address(phone: &crate::phone::Phone) -> Option<IpAddr> {
    use jni::objects::{JObject, JString};
    let found = phone
        .with("the phone's addresses couldn't be read", |env, _| {
            let mut out: Vec<(String, Vec<IpAddr>)> = Vec::new();
            let list = env
                .call_static_method(
                    "java/net/NetworkInterface",
                    "getNetworkInterfaces",
                    "()Ljava/util/Enumeration;",
                    &[],
                )?
                .l()?;
            if list.is_null() {
                return Ok(out);
            }
            while env.call_method(&list, "hasMoreElements", "()Z", &[])?.z()? {
                let ni = env
                    .call_method(&list, "nextElement", "()Ljava/lang/Object;", &[])?
                    .l()?;
                let up = env.call_method(&ni, "isUp", "()Z", &[])?.z()?;
                let lo = env.call_method(&ni, "isLoopback", "()Z", &[])?.z()?;
                let virt = env.call_method(&ni, "isVirtual", "()Z", &[])?.z()?;
                if !up || lo || virt {
                    continue;
                }
                let n: JString = env
                    .call_method(&ni, "getName", "()Ljava/lang/String;", &[])?
                    .l()?
                    .into();
                let name: String = env.get_string(&n)?.into();
                let addrs = env
                    .call_method(&ni, "getInetAddresses", "()Ljava/util/Enumeration;", &[])?
                    .l()?;
                let mut ips = Vec::new();
                while env
                    .call_method(&addrs, "hasMoreElements", "()Z", &[])?
                    .z()?
                {
                    let a: JObject = env
                        .call_method(&addrs, "nextElement", "()Ljava/lang/Object;", &[])?
                        .l()?;
                    let h: JString = env
                        .call_method(&a, "getHostAddress", "()Ljava/lang/String;", &[])?
                        .l()?
                        .into();
                    let host: String = env.get_string(&h)?.into();
                    // an IPv6 address may carry its interface after a %
                    if let Ok(ip) = host.split('%').next().unwrap_or("").parse::<IpAddr>() {
                        ips.push(ip);
                    }
                }
                out.push((name, ips));
            }
            Ok(out)
        })
        .ok()?;
    pick(&found)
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

    #[test]
    fn wifi_then_hotspot_then_anything_private_v4_only() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert_eq!(
            pick(&[
                ("swlan0".into(), vec![ip("192.168.43.1")]),
                ("eth0".into(), vec![ip("10.0.0.2")])
            ]),
            Some(ip("192.168.43.1"))
        );
        assert_eq!(
            pick(&[("rmnet_data0".into(), vec![ip("100.64.1.2")])]),
            None
        );
        assert_eq!(
            pick(&[
                ("wlan0".into(), vec![ip("8.8.8.8")]),
                ("eth0".into(), vec![ip("172.16.0.9")])
            ]),
            Some(ip("172.16.0.9"))
        );
        assert_eq!(pick(&[]), None);
    }
}
