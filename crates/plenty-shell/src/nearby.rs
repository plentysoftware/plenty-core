//! Finding your other phone on the Wi-Fi for Other ways to sync (docs/SHELL.md "Nearby"): this phone's Wi-Fi address
//! ([`crate::net::local_address`]) and Android's network service discovery (`PlentyNsd`, with the Wi-Fi's multicast
//! lock while a round listens), as `plenty_sync::phone::runner`'s [`Nearby`]. And words sent to a phone nearby
//! without a server ([`send_text`], Plenty Core 0.33.0: Plenty Bookmarks' Send to a device nearby).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use jni::objects::{JObject, JObjectArray, JString, JValue};
use plenty_sync::phone::runner::Nearby;

use crate::phone::{class, Phone};

const CLASS: &str = "org.plentysoftware.shell.PlentyNsd";

/// The phone's Wi-Fi, for a round or pairing.
pub struct Wifi {
    phone: Phone,
}

impl Wifi {
    /// For this phone (its screen isn't needed).
    pub fn new(phone: &Phone) -> Result<Wifi, String> {
        Ok(Wifi {
            phone: phone.without_screen()?,
        })
    }
}

/// Stops listening under the names when dropped.
struct Advertised {
    phone: Phone,
    handle: i32,
}

impl Drop for Advertised {
    fn drop(&mut self) {
        let h = self.handle;
        let _ = self.phone.with("discovery couldn't be stopped", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "stop",
                "(Landroid/content/Context;I)V",
                &[JValue::Object(c), JValue::Int(h)],
            )?;
            Ok(())
        });
    }
}

/// The Wi-Fi's multicast lock, held until dropped (Plenty Core 0.35.1): Android drops mDNS answers to an app that
/// doesn't hold it, so `plenty_cast::Caster::find` holds one while it looks for TVs. The app's manifest declares
/// `android.permission.CHANGE_WIFI_MULTICAST_STATE` (a normal permission, as for Other ways to sync).
pub struct Multicast {
    phone: Phone,
    handle: i32,
}

impl Multicast {
    /// Takes the lock, tagged `tag` (Android's own list shows it); none when the phone has no Wi-Fi or refused.
    pub fn hold(phone: &Phone, tag: &str) -> Option<Multicast> {
        let handle = phone
            .with("the multicast lock couldn't be taken", |env, c| {
                let cls = class(env, c, CLASS)?;
                let t = env.new_string(tag)?;
                env.call_static_method(
                    &cls,
                    "holdMulticast",
                    "(Landroid/content/Context;Ljava/lang/String;)I",
                    &[JValue::Object(c), JValue::Object(&t)],
                )?
                .i()
            })
            .unwrap_or(0);
        let phone = phone.without_screen().ok()?;
        (handle > 0).then_some(Multicast { phone, handle })
    }
}

impl Drop for Multicast {
    fn drop(&mut self) {
        let h = self.handle;
        let _ = self
            .phone
            .with("the multicast lock couldn't be let go", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(&cls, "releaseMulticast", "(I)V", &[JValue::Int(h)])?;
                Ok(())
            });
    }
}

fn names_array<'a>(
    env: &mut jni::JNIEnv<'a>,
    names: &[String],
) -> jni::errors::Result<JObjectArray<'a>> {
    let arr = env.new_object_array(
        i32::try_from(names.len()).unwrap_or(0),
        "java/lang/String",
        JObject::null(),
    )?;
    for (i, n) in (0..).zip(names) {
        let s = env.new_string(n)?;
        env.set_object_array_element(&arr, i, &s)?;
    }
    Ok(arr)
}

impl Nearby for Wifi {
    fn local_address(&self) -> Option<Ipv4Addr> {
        match crate::net::local_address(&self.phone)? {
            IpAddr::V4(v4) => Some(v4),
            IpAddr::V6(_) => None,
        }
    }

    fn advertise(&self, names: &[String], port: u16) -> Box<dyn Send> {
        let handle = self
            .phone
            .with("discovery couldn't start", |env, c| {
                let cls = class(env, c, CLASS)?;
                let arr = names_array(env, names)?;
                env.call_static_method(
                    &cls,
                    "advertise",
                    "(Landroid/content/Context;[Ljava/lang/String;I)I",
                    &[
                        JValue::Object(c),
                        JValue::Object(&arr),
                        JValue::Int(i32::from(port)),
                    ],
                )?
                .i()
            })
            .unwrap_or(0);
        match (handle, self.phone.without_screen()) {
            (h, Ok(phone)) if h > 0 => Box::new(Advertised { phone, handle: h }),
            _ => Box::new(()),
        }
    }

    fn look(&self, names: &[String], wait_ms: i64) -> Vec<(String, SocketAddr)> {
        let found = self
            .phone
            .with("discovery couldn't look", |env, c| {
                let cls = class(env, c, CLASS)?;
                let arr = names_array(env, names)?;
                let got = env
                    .call_static_method(
                        &cls,
                        "look",
                        "(Landroid/content/Context;[Ljava/lang/String;J)[Ljava/lang/String;",
                        &[
                            JValue::Object(c),
                            JValue::Object(&arr),
                            JValue::Long(wait_ms),
                        ],
                    )?
                    .l()?;
                let mut out = Vec::new();
                if got.is_null() {
                    return Ok(out);
                }
                let got = JObjectArray::from(got);
                let n = env.get_array_length(&got)?;
                for i in 0..n {
                    let o = env.get_object_array_element(&got, i)?;
                    let s: String = env.get_string(&JString::from(o))?.into();
                    out.push(s);
                }
                Ok(out)
            })
            .unwrap_or_default();
        found
            .iter()
            .filter_map(|line| {
                let mut p = line.split('\n');
                let (name, host, port) = (p.next()?, p.next()?, p.next()?);
                let ip: IpAddr = host.parse().ok()?;
                Some((name.to_string(), SocketAddr::new(ip, port.parse().ok()?)))
            })
            .collect()
    }
}

/// Words on their way to a phone nearby ([`send_text`]): what the Send once dialog shows, and the Wi-Fi sender when
/// the words were too long for the QR code itself.
pub struct SentText {
    /// The Send once dialog: its title, the QR code's text, the line under it, and its two buttons ("Bluetooth or
    /// another app" is Android's share sheet, where the phone's own Quick Share shows when it has one).
    pub plan: plenty_ui::send_once::SendOnce,
    sender: Option<std::thread::JoinHandle<bool>>,
}

impl SentText {
    /// Whether the words go over the Wi-Fi (keep the dialog open until the other phone has them).
    pub fn over_wifi(&self) -> bool {
        self.sender.is_some()
    }

    /// Waits for the Wi-Fi sender (off the screen's thread): true once the other phone had the words; false when
    /// nobody fetched them in ten minutes, or they went in the QR code itself.
    pub fn fetched(self) -> bool {
        self.sender.and_then(|s| s.join().ok()).unwrap_or(false)
    }
}

/// Sends words (a link, a short note) to a phone nearby, with no server (Plenty Core 0.33.0: Plenty Bookmarks' Send
/// to a device nearby): the words go in a QR code any phone's camera reads (a link opens straight in its browser);
/// too long for that, the code holds a one-time Wi-Fi link and key that another Plenty app fetches from this phone,
/// encrypted ([`receive_text`]). Show `plan` in Plenty Core's Send once dialog; its "Bluetooth or another app" is
/// [`crate::files::share_text`] with the same words. `app` is the app's package.
pub fn send_text(phone: &Phone, app: &str, title: &str, text: &str) -> SentText {
    let mut sender = None;
    let plan = plenty_ui::send_once::plan(title, text, || {
        let host = crate::net::local_address(phone)?.to_string();
        let (offer, s) =
            plenty_backup::lan::send(&host, app, title, text.as_bytes().to_vec()).ok()?;
        sender = Some(s);
        Some(offer.link())
    });
    SentText { plan, sender }
}

/// The words another phone offered with [`send_text`] over the Wi-Fi, from its QR code's link (fetched and opened
/// here; run off the screen's thread). None when the code isn't such a link; the problem in plain words when it
/// couldn't be fetched.
pub fn receive_text(link: &str) -> Option<Result<String, String>> {
    let offer = plenty_backup::lan::Offer::parse(link)?;
    let mut got = Vec::new();
    Some(
        plenty_backup::lan::receive(&offer, &mut got)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                String::from_utf8(got).map_err(|_| "What arrived wasn't words.".to_string())
            }),
    )
}
