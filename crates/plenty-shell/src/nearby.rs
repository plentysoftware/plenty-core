//! Finding your other phone on the Wi-Fi for Other ways to sync (docs/SHELL.md "Nearby"): this phone's Wi-Fi address
//! ([`crate::net::local_address`]) and Android's network service discovery (`PlentyNsd`, with the Wi-Fi's multicast
//! lock while a round listens), as `plenty_sync::phone::runner`'s [`Nearby`].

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
