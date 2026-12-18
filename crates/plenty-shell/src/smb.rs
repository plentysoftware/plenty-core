//! One SMB client for the family (Plenty Core 0.33.0): Plenty Files' and Plenty Music's network folders (a TrueNAS or
//! Synology share, a PC's shared folder). SMB 2 and 3 only, never the unsafe SMB 1, through smbj (the client the Kotlin
//! Plenty Files used) in the shell's own small library `android-smb` (`PlentySmb`), which an app that reaches SMB
//! shares adds to its Gradle build.
//!
//! The choosing is plain Rust, tested on the computer: reading a share's address ([`Address`]), whether it must be
//! encrypted (a share away from home must: [`must_encrypt`]), what the shell answered ([`Item`], [`Problem`]). The
//! calls are [`Share`]'s on the phone.

use serde::Deserialize;

/// The SMB port.
pub const PORT: u16 = 445;

/// A share's address: `smb://[user@]host[:port]/share[/folder…]`, or `\\host\share\folder` as Windows writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// The server's name or address.
    pub host: String,
    /// Its port ([`PORT`] unless given).
    pub port: u16,
    /// The share's name.
    pub share: String,
    /// The folder inside the share ("" for its top), with "/" between folders.
    pub folder: String,
    /// The user written in the address ("" when none: the app asks, or logs on as a guest).
    pub user: String,
}

impl Address {
    /// Reads an address as a person types it; None when there's no server or share.
    ///
    /// ```
    /// use plenty_shell::smb::Address;
    /// let a = Address::parse("smb://sam@nas.local:4455/media/Music/2026").unwrap();
    /// assert_eq!((a.host.as_str(), a.port, a.share.as_str(), a.folder.as_str(), a.user.as_str()),
    ///     ("nas.local", 4455, "media", "Music/2026", "sam"));
    /// let w = Address::parse(r"\\192.168.1.5\photos\Summer").unwrap();
    /// assert_eq!((w.host.as_str(), w.port, w.share.as_str(), w.folder.as_str()), ("192.168.1.5", 445, "photos", "Summer"));
    /// assert!(Address::parse("smb://nas.local").is_none());
    /// ```
    pub fn parse(text: &str) -> Option<Address> {
        let t = text.trim();
        let rest = if let Some(r) = t.strip_prefix("smb://") {
            r.to_string()
        } else if let Some(r) = t.strip_prefix(r"\\") {
            r.replace('\\', "/")
        } else {
            t.to_string()
        };
        let (server, path) = rest.split_once('/')?;
        let (user, hostport) = match server.rsplit_once('@') {
            Some((u, h)) => (u.to_string(), h),
            None => (String::new(), server),
        };
        // an IPv6 address in brackets keeps its colons
        let (host, port) = if let Some(v6) = hostport.strip_prefix('[') {
            let (h, after) = v6.split_once(']')?;
            let port = after.strip_prefix(':').and_then(|p| p.parse().ok());
            (h.to_string(), port.unwrap_or(PORT))
        } else {
            match hostport.rsplit_once(':') {
                Some((h, p)) => (h.to_string(), p.parse().ok()?),
                None => (hostport.to_string(), PORT),
            }
        };
        let mut parts = path.split('/').filter(|p| !p.is_empty());
        let share = parts.next()?.to_string();
        let folder = parts.collect::<Vec<_>>().join("/");
        if host.is_empty() || share.is_empty() {
            return None;
        }
        Some(Address {
            host,
            port,
            share,
            folder,
            user,
        })
    }

    /// The address written out (`smb://host/share/folder`, the port only when it isn't 445, never the user).
    pub fn text(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let port = if self.port == PORT {
            String::new()
        } else {
            format!(":{}", self.port)
        };
        let folder = if self.folder.is_empty() {
            String::new()
        } else {
            format!("/{}", self.folder)
        };
        format!("smb://{host}{port}/{}{folder}", self.share)
    }
}

/// Whether a share at `host` must be encrypted (SMB 3's encryption and signing): yes away from home, where most home
/// shares' plain SMB would cross the internet; no for a home network's names and addresses (192.168.x.x, 10.x.x.x,
/// 172.16 to 31, 100.64/10 as Tailscale gives, `.local`, `.lan`, `.home.arpa`, a name with no dots, IPv6's own
/// local ones).
///
/// ```
/// use plenty_shell::smb::must_encrypt;
/// assert!(!must_encrypt("192.168.1.5"));
/// assert!(!must_encrypt("truenas.local"));
/// assert!(!must_encrypt("nas"));
/// assert!(must_encrypt("files.example.com"));
/// assert!(must_encrypt("8.8.8.8"));
/// ```
pub fn must_encrypt(host: &str) -> bool {
    let h = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                let [a, b, ..] = v4.octets();
                !(v4.is_private()
                    || v4.is_loopback()
                    || v4.is_link_local()
                    || (a == 100 && (64..128).contains(&b)))
            }
            std::net::IpAddr::V6(v6) => {
                let first = v6.segments().first().copied().unwrap_or(0);
                !(v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80)
            }
        };
    }
    let local = !h.contains('.')
        || [
            ".local",
            ".lan",
            ".home",
            ".home.arpa",
            ".internal",
            ".ts.net",
        ]
        .iter()
        .any(|s| h.ends_with(s));
    !local
}

/// A file or folder on a share, as the shell lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Item {
    /// Its path inside the share, with "/" between folders.
    pub path: String,
    /// Its name.
    pub name: String,
    /// A folder.
    pub folder: bool,
    /// Its size in bytes (0 for a folder).
    #[serde(default)]
    pub size: u64,
    /// When it last changed (ms since 1970).
    #[serde(default)]
    pub modified: i64,
}

/// What went wrong, in words the app turns into its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The username or password wasn't accepted.
    Logon,
    /// There's no share by that name.
    NoShare,
    /// This account isn't allowed in there.
    Denied,
    /// The server didn't answer (off, or not on this network).
    Unreachable,
    /// No file or folder by that name.
    NotFound,
    /// Something by that name is there already.
    Exists,
    /// The share isn't a folder share (a printer).
    NotDisk,
    /// The share was closed.
    Closed,
    /// Anything else.
    Failed,
}

impl Problem {
    /// From the shell's word.
    ///
    /// ```
    /// use plenty_shell::smb::Problem;
    /// assert_eq!(Problem::from_word("logon"), Problem::Logon);
    /// assert_eq!(Problem::from_word("what"), Problem::Failed);
    /// ```
    pub fn from_word(word: &str) -> Problem {
        match word.trim() {
            "logon" => Problem::Logon,
            "noshare" => Problem::NoShare,
            "denied" => Problem::Denied,
            "unreachable" => Problem::Unreachable,
            "notfound" => Problem::NotFound,
            "exists" => Problem::Exists,
            "notdisk" => Problem::NotDisk,
            "closed" => Problem::Closed,
            _ => Problem::Failed,
        }
    }

    /// Plain English for it (apps with their own words use theirs).
    pub fn words(self) -> &'static str {
        match self {
            Problem::Logon => "The username or password wasn't accepted.",
            Problem::NoShare => "There's no share by that name.",
            Problem::Denied => "This account isn't allowed in there.",
            Problem::Unreachable => "The server didn't answer. Is it on, and on this network?",
            Problem::NotFound => "It isn't there any more.",
            Problem::Exists => "There's already one by that name.",
            Problem::NotDisk => "That share isn't a folder.",
            Problem::Closed => "The connection was closed. Try again.",
            Problem::Failed => "The share couldn't be reached.",
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.words())
    }
}

/// The shell's answer to a list: the items, or the problem.
///
/// ```
/// use plenty_shell::smb::{list_answer, Problem};
/// let l = list_answer(r#"[{"path":"Music/a.flac","name":"a.flac","folder":false,"size":5,"modified":1}]"#).unwrap();
/// assert_eq!(l[0].name, "a.flac");
/// assert_eq!(list_answer(r#"{"error":"denied"}"#), Err(Problem::Denied));
/// ```
pub fn list_answer(json: &str) -> Result<Vec<Item>, Problem> {
    if let Some(p) = error_of(json) {
        return Err(p);
    }
    serde_json::from_str::<Vec<serde_json::Value>>(json)
        .map(|v| {
            v.into_iter()
                .filter_map(|i| serde_json::from_value(i).ok())
                .collect()
        })
        .map_err(|_| Problem::Failed)
}

/// The shell's answer to a stat: the item, or the problem.
pub fn item_answer(json: &str) -> Result<Item, Problem> {
    if let Some(p) = error_of(json) {
        return Err(p);
    }
    serde_json::from_str(json).map_err(|_| Problem::Failed)
}

fn error_of(json: &str) -> Option<Problem> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("error")
        .and_then(|e| e.as_str())
        .map(Problem::from_word)
}

/// The shell's answer to an open: the share's number, or the problem.
pub fn open_answer(json: &str) -> Result<i32, Problem> {
    if let Some(p) = error_of(json) {
        return Err(p);
    }
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v.get("handle").and_then(serde_json::Value::as_i64))
        .and_then(|h| i32::try_from(h).ok())
        .ok_or(Problem::Failed)
}

/// The shell's answer to a change (copy, make, delete, rename): done, or the problem.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn done(word: &str) -> Result<(), Problem> {
    if word.is_empty() {
        Ok(())
    } else {
        Err(Problem::from_word(word))
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JByteArray, JObject, JString, JValue};

    use super::{
        done, item_answer, list_answer, must_encrypt, open_answer, Address, Item, Problem,
    };
    use crate::phone::{class, Phone};

    const SMB: &str = "org.plentysoftware.shell.smb.PlentySmb";

    /// An open share. Its calls block on the network: make them off the screen's thread. Closed when dropped.
    pub struct Share<'a> {
        phone: &'a Phone,
        handle: i32,
    }

    fn text(env: &mut jni::JNIEnv<'_>, o: JObject<'_>) -> jni::errors::Result<String> {
        if o.is_null() {
            return Ok(String::new());
        }
        Ok(env.get_string(&JString::from(o))?.into())
    }

    impl<'a> Share<'a> {
        /// Logs on to the share at `address` as `user` ("DOMAIN\name" for a domain; "" as a guest). Encrypted when
        /// [`must_encrypt`] says so, or when `encrypt` asks.
        pub fn open(
            phone: &'a Phone,
            address: &Address,
            user: &str,
            password: &str,
            encrypt: bool,
        ) -> Result<Share<'a>, Problem> {
            let encrypt = encrypt || must_encrypt(&address.host);
            let json = phone
                .with("the share couldn't be opened", |env, c| {
                    let cls = class(env, c, SMB)?;
                    let h = env.new_string(&address.host)?;
                    let u = env.new_string(user)?;
                    let p = env.new_string(password)?;
                    let s = env.new_string(&address.share)?;
                    let o = env
                        .call_static_method(
                            &cls,
                            "open",
                            "(Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)Ljava/lang/String;",
                            &[
                                JValue::Object(&h),
                                JValue::Int(i32::from(address.port)),
                                JValue::Object(&u),
                                JValue::Object(&p),
                                JValue::Object(&s),
                                JValue::Bool(u8::from(encrypt)),
                            ],
                        )?
                        .l()?;
                    text(env, o)
                })
                .map_err(|_| Problem::Failed)?;
            let handle = open_answer(&json)?;
            Ok(Share { phone, handle })
        }

        fn call(
            &self,
            method: &str,
            sig: &str,
            args: &[&str],
            flag: Option<bool>,
        ) -> Result<String, Problem> {
            self.phone
                .with("the share couldn't be reached", |env, c| {
                    let cls = class(env, c, SMB)?;
                    let mut strings = Vec::with_capacity(args.len());
                    for a in args {
                        strings.push(env.new_string(a)?);
                    }
                    let mut values: Vec<JValue<'_, '_>> = vec![JValue::Int(self.handle)];
                    values.extend(strings.iter().map(|s| JValue::Object(s)));
                    if let Some(f) = flag {
                        values.push(JValue::Bool(u8::from(f)));
                    }
                    let o = env.call_static_method(&cls, method, sig, &values)?.l()?;
                    text(env, o)
                })
                .map_err(|_| Problem::Failed)
        }

        /// A folder's contents ("" for the share's top).
        pub fn list(&self, folder: &str) -> Result<Vec<Item>, Problem> {
            list_answer(&self.call(
                "list",
                "(ILjava/lang/String;)Ljava/lang/String;",
                &[folder],
                None,
            )?)
        }

        /// One file or folder.
        pub fn stat(&self, path: &str) -> Result<Item, Problem> {
            item_answer(&self.call(
                "stat",
                "(ILjava/lang/String;)Ljava/lang/String;",
                &[path],
                None,
            )?)
        }

        /// Up to `length` bytes of a file from `offset` (fewer at its end): Plenty Music plays as it reads.
        pub fn read(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, Problem> {
            self.phone
                .with("the file couldn't be read", |env, c| {
                    let cls = class(env, c, SMB)?;
                    let p = env.new_string(path)?;
                    let o = env
                        .call_static_method(
                            &cls,
                            "read",
                            "(ILjava/lang/String;JI)[B",
                            &[
                                JValue::Int(self.handle),
                                JValue::Object(&p),
                                JValue::Long(i64::try_from(offset).unwrap_or(i64::MAX)),
                                JValue::Int(i32::try_from(length).unwrap_or(i32::MAX)),
                            ],
                        )?
                        .l()?;
                    if o.is_null() {
                        return Ok(None);
                    }
                    Ok(Some(env.convert_byte_array(JByteArray::from(o))?))
                })
                .ok()
                .flatten()
                .ok_or(Problem::Failed)
        }

        /// Copies a file from the share into a file on the phone (any size, streamed).
        pub fn download(&self, path: &str, local: &std::path::Path) -> Result<(), Problem> {
            let local = local.to_string_lossy();
            done(&self.call(
                "download",
                "(ILjava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[path, &local],
                None,
            )?)
        }

        /// Copies a file on the phone to the share at `path`, over anything there.
        pub fn upload(&self, local: &std::path::Path, path: &str) -> Result<(), Problem> {
            let local = local.to_string_lossy();
            done(&self.call(
                "upload",
                "(ILjava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[&local, path],
                None,
            )?)
        }

        /// Makes a folder.
        pub fn make_folder(&self, path: &str) -> Result<(), Problem> {
            done(&self.call(
                "mkdir",
                "(ILjava/lang/String;)Ljava/lang/String;",
                &[path],
                None,
            )?)
        }

        /// Deletes a file, or a folder with everything in it.
        pub fn delete(&self, path: &str, folder: bool) -> Result<(), Problem> {
            done(&self.call(
                "delete",
                "(ILjava/lang/String;Z)Ljava/lang/String;",
                &[path],
                Some(folder),
            )?)
        }

        /// Renames or moves a file or folder inside the share.
        pub fn rename(&self, from: &str, to: &str, folder: bool) -> Result<(), Problem> {
            done(&self.call(
                "rename",
                "(ILjava/lang/String;Ljava/lang/String;Z)Ljava/lang/String;",
                &[from, to],
                Some(folder),
            )?)
        }
    }

    impl Drop for Share<'_> {
        fn drop(&mut self) {
            let _ = self.phone.with("the share couldn't be closed", |env, c| {
                let cls = class(env, c, SMB)?;
                env.call_static_method(&cls, "close", "(I)V", &[JValue::Int(self.handle)])?;
                Ok(())
            });
        }
    }
}

#[cfg(target_os = "android")]
pub use android::Share;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn addresses_read_and_write_back() {
        let a = Address::parse(" smb://nas/media/ ").unwrap();
        assert_eq!(a.folder, "");
        assert_eq!(a.text(), "smb://nas/media");
        let b = Address::parse("smb://ann@[fd00::5]:446/share/a/b").unwrap();
        assert_eq!(b.host, "fd00::5");
        assert_eq!(b.port, 446);
        assert_eq!(b.text(), "smb://[fd00::5]:446/share/a/b", "never the user");
        assert!(Address::parse("smb://nas:notaport/media").is_none());
        assert!(Address::parse("").is_none());
    }

    #[test]
    fn home_shares_may_be_plain_and_others_are_encrypted() {
        for home in [
            "10.0.0.2",
            "172.20.1.1",
            "100.100.1.1",
            "fe80::1",
            "fd12::1",
            "nas.lan",
            "box.home.arpa",
        ] {
            assert!(!must_encrypt(home), "{home}");
        }
        for away in [
            "172.32.0.1",
            "100.128.0.1",
            "2001:db8::1",
            "smb.example.org",
        ] {
            assert!(must_encrypt(away), "{away}");
        }
    }

    #[test]
    fn answers() {
        assert_eq!(open_answer(r#"{"handle":3}"#), Ok(3));
        assert_eq!(open_answer(r#"{"error":"logon"}"#), Err(Problem::Logon));
        assert_eq!(open_answer("junk"), Err(Problem::Failed));
        let i = item_answer(r#"{"path":"a","name":"a","folder":true}"#).unwrap();
        assert!(i.folder);
        assert_eq!(i.size, 0);
        assert_eq!(done(""), Ok(()));
        assert_eq!(done("exists"), Err(Problem::Exists));
        assert!(!Problem::Unreachable.words().is_empty());
    }
}
