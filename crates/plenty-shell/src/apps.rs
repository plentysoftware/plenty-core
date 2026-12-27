//! Other apps (Plenty Core 0.33.0): opening another app by its package (Plenty Weather's Open Plenty Maps), with its
//! F-Droid page when it isn't installed; and reading what another Plenty app answered a pick-for-result
//! ([`crate::files::Pick::Family`]: Plenty Clock's "Wake up to Plenty Music").
//!
//! The choosing (which page, what an answer says) is plain Rust; opening is Android's.

use std::collections::BTreeMap;

/// The F-Droid apps that show a package's page in the repos the person added (`market://details?id=…`), the main one
/// first. Only these get the link: another store's "market" page wouldn't have a Plenty app.
pub const FDROID_CLIENTS: [&str; 2] = ["org.fdroid.fdroid", "org.fdroid.basic"];

/// Where a Plenty app's page is on the web when F-Droid isn't on the phone: plentysoftware.org's app page, which has
/// the Plenty Apps F-Droid repo's link and the GitHub release.
pub const APPS_PAGE: &str = "https://plentysoftware.org/apps/";

/// What [`open`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// The app itself opened.
    App,
    /// It isn't installed: its page opened in F-Droid.
    Fdroid,
    /// It isn't installed and F-Droid isn't either: its web page opened.
    Web,
}

/// The F-Droid link for a package (the F-Droid app shows it from the repos the person added).
///
/// ```
/// assert_eq!(plenty_shell::apps::fdroid_link("org.plentysoftware.maps"), "market://details?id=org.plentysoftware.maps");
/// ```
pub fn fdroid_link(package: &str) -> String {
    format!("market://details?id={}", package.trim())
}

/// The web page for a Plenty app's package on plentysoftware.org (its name there), or the apps' page for one it
/// doesn't know. A debug build (`.debug`) is the same app.
///
/// ```
/// use plenty_shell::apps::web_page;
/// assert_eq!(web_page("org.plentysoftware.maps"), "https://plentysoftware.org/apps/maps/");
/// assert_eq!(web_page("org.plentysoftware.pricetracker"), "https://plentysoftware.org/apps/price-tracker/");
/// assert_eq!(web_page("org.plentysoftware.todo.debug"), "https://plentysoftware.org/apps/to-do/");
/// assert_eq!(web_page("com.example.other"), "https://plentysoftware.org/apps/");
/// ```
pub fn web_page(package: &str) -> String {
    let p = package.trim();
    let p = p.strip_suffix(".debug").unwrap_or(p);
    let Some(name) = p.strip_prefix("org.plentysoftware.") else {
        return APPS_PAGE.into();
    };
    let slug = match name {
        "todo" => "to-do",
        "recorder" => "voice-recorder",
        "pricetracker" => "price-tracker",
        "codescanner" => "code-scanner",
        "littlejoey" => "little-joey",
        n if !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase()) => n,
        _ => return APPS_PAGE.into(),
    };
    format!("{APPS_PAGE}{slug}/")
}

/// What another Plenty app handed back to a [`crate::files::Pick::Family`]: its extras, by name, as text. None when
/// it said no (or backed out).
///
/// ```
/// use plenty_shell::apps::answer;
/// let a = answer(Some(r#"{"play":"playlist:k1","name":"Morning"}"#)).unwrap();
/// assert_eq!(a.get("play").map(String::as_str), Some("playlist:k1"));
/// assert_eq!(a.get("name").map(String::as_str), Some("Morning"));
/// assert!(answer(None).is_none());
/// assert!(answer(Some("not json")).is_none());
/// ```
pub fn answer(answer: Option<&str>) -> Option<BTreeMap<String, String>> {
    let v: serde_json::Value = serde_json::from_str(answer?).ok()?;
    let o = v.as_object()?;
    Some(
        o.iter()
            .map(|(k, v)| {
                let text = match v {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                (k.clone(), text)
            })
            .collect(),
    )
}

/// What another app opens for this one (Plenty Core 0.34.0, "Open with, and remember": CAM-07, WAL-06, WAR-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenKind {
    /// A photo (Plenty Camera's photo viewer): Plenty Gallery first.
    Photo,
    /// A video: Plenty Gallery first.
    Video,
    /// A PDF: Plenty Files first.
    Pdf,
    /// A web link.
    Web,
    /// A new calendar event (Add to calendar): Plenty Calendar first.
    Calendar,
}

impl OpenKind {
    /// Every kind, for Settings' "Open … with" rows.
    pub const ALL: [OpenKind; 5] = [
        OpenKind::Photo,
        OpenKind::Video,
        OpenKind::Pdf,
        OpenKind::Web,
        OpenKind::Calendar,
    ];

    /// Its name in the kept choices.
    pub fn key(self) -> &'static str {
        match self {
            OpenKind::Photo => "photo",
            OpenKind::Video => "video",
            OpenKind::Pdf => "pdf",
            OpenKind::Web => "web",
            OpenKind::Calendar => "calendar",
        }
    }

    /// Android's action for it.
    pub fn action(self) -> &'static str {
        match self {
            OpenKind::Calendar => "android.intent.action.INSERT",
            _ => "android.intent.action.VIEW",
        }
    }

    /// The kind of file Android is told (its MIME type), or "" for a web link.
    pub fn mime(self) -> &'static str {
        match self {
            OpenKind::Photo => "image/*",
            OpenKind::Video => "video/*",
            OpenKind::Pdf => "application/pdf",
            OpenKind::Web => "",
            OpenKind::Calendar => "vnd.android.cursor.dir/event",
        }
    }

    /// The Plenty apps offered first, in order, when they're installed (a debug build's too).
    pub fn prefer(self) -> &'static [&'static str] {
        match self {
            OpenKind::Photo | OpenKind::Video => &["org.plentysoftware.gallery"],
            OpenKind::Pdf => &["org.plentysoftware.files"],
            OpenKind::Web => &[],
            OpenKind::Calendar => &["org.plentysoftware.calendar"],
        }
    }

    /// Its words for Settings: "Photos", "Calendar events".
    pub fn words(self) -> &'static str {
        plenty_ui::words::word(match self {
            OpenKind::Photo => "plenty_core_open_kind_photos",
            OpenKind::Video => "plenty_core_open_kind_videos",
            OpenKind::Pdf => "plenty_core_open_kind_pdfs",
            OpenKind::Web => "plenty_core_open_kind_web",
            OpenKind::Calendar => "plenty_core_open_kind_calendar",
        })
    }
}

/// An app on the phone that opens something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handler {
    /// Its package.
    pub package: String,
    /// Its name as the phone shows it.
    pub label: String,
}

/// What [`decide`] says to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Open it in this package straight away: the choice kept for this kind, or the only app that opens it.
    Open(String),
    /// Ask with these, the preferred Plenty app first (shown chosen), with Always and Just once
    /// (`plenty_core_open_always`, `plenty_core_open_just_once`).
    Ask(Vec<Handler>),
    /// No app on this phone opens it (`plenty_core_open_none`).
    Nothing,
}

fn same_app(package: &str, preferred: &str) -> bool {
    package == preferred || package.strip_suffix(".debug") == Some(preferred)
}

/// The apps in the order they're offered: the preferred Plenty apps first, in their order, then the rest by name;
/// each package once.
///
/// ```
/// use plenty_shell::apps::{order, Handler};
/// let h = |p: &str, l: &str| Handler { package: p.into(), label: l.into() };
/// let got = order(
///     vec![h("com.other.photos", "Photos"), h("org.plentysoftware.gallery", "Gallery"), h("a.b", "Album")],
///     &["org.plentysoftware.gallery"],
/// );
/// let names: Vec<_> = got.iter().map(|h| h.label.as_str()).collect();
/// assert_eq!(names, ["Gallery", "Album", "Photos"]);
/// ```
pub fn order(handlers: Vec<Handler>, prefer: &[&str]) -> Vec<Handler> {
    let mut seen: Vec<String> = Vec::new();
    let mut all: Vec<Handler> = handlers
        .into_iter()
        .filter(|h| {
            if seen.contains(&h.package) {
                false
            } else {
                seen.push(h.package.clone());
                true
            }
        })
        .collect();
    let rank = |h: &Handler| {
        prefer
            .iter()
            .position(|p| same_app(&h.package, p))
            .unwrap_or(prefer.len())
    };
    all.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });
    all
}

/// What to do: the kept choice when that app is still here; the only app when there's one; else ask, the preferred
/// Plenty app first.
///
/// ```
/// use plenty_shell::apps::{decide, Choice, Handler};
/// let h = |p: &str| Handler { package: p.into(), label: p.into() };
/// let both = vec![h("com.other"), h("org.plentysoftware.gallery")];
/// assert_eq!(decide(Some("com.other"), both.clone(), &[]), Choice::Open("com.other".into()));
/// assert!(matches!(decide(Some("gone.app"), both.clone(), &[]), Choice::Ask(_)));
/// assert_eq!(decide(None, vec![h("only.one")], &[]), Choice::Open("only.one".into()));
/// assert_eq!(decide(None, vec![], &[]), Choice::Nothing);
/// ```
pub fn decide(kept: Option<&str>, handlers: Vec<Handler>, prefer: &[&str]) -> Choice {
    if let Some(k) = kept {
        if handlers.iter().any(|h| h.package == k) {
            return Choice::Open(k.to_string());
        }
    }
    let mut all = order(handlers, prefer);
    if all.len() > 1 {
        return Choice::Ask(all);
    }
    match all.pop() {
        Some(one) => Choice::Open(one.package),
        None => Choice::Nothing,
    }
}

/// Reads the apps from the shell's JSON (`[{"package","label"}]`).
pub fn read_handlers(json: &str) -> Vec<Handler> {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|o| {
            let package = o.get("package")?.as_str()?.trim().to_string();
            if package.is_empty() {
                return None;
            }
            let label = o
                .get("label")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(&package)
                .to_string();
            Some(Handler { package, label })
        })
        .collect()
}

/// The choices kept for each kind ("Always"), in Core's small file in the app's folder (`plenty-open-with.json`);
/// changeable in Settings ("Open photos with": an app, or Ask each time).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kept(BTreeMap<String, String>);

/// The kept choices' file name, in the app's own folder.
pub const KEPT_FILE: &str = "plenty-open-with.json";

impl Kept {
    /// From the file at `path` (none kept when it isn't there or can't be read).
    pub fn load(path: &std::path::Path) -> Kept {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<BTreeMap<String, String>>(&t).ok())
            .map(Kept)
            .unwrap_or_default()
    }

    /// Writes them to `path` (a new file put in place, so a half-written one is never read).
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.0).map_err(std::io::Error::other)?;
        let part = path.with_extension("json.part");
        std::fs::write(&part, text)?;
        std::fs::rename(&part, path)
    }

    /// The app kept for `kind`.
    pub fn get(&self, kind: OpenKind) -> Option<&str> {
        self.0.get(kind.key()).map(String::as_str)
    }

    /// Keeps `package` for `kind` ("Always").
    pub fn set(&mut self, kind: OpenKind, package: &str) {
        self.0.insert(kind.key().to_string(), package.to_string());
    }

    /// Asks each time for `kind` again.
    pub fn forget(&mut self, kind: OpenKind) {
        self.0.remove(kind.key());
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JValue};
    use jni::JNIEnv;

    use super::{fdroid_link, web_page, Opened, FDROID_CLIENTS};
    use crate::phone::Phone;

    fn package_manager<'a>(
        env: &mut JNIEnv<'a>,
        c: &JObject<'_>,
    ) -> jni::errors::Result<JObject<'a>> {
        env.call_method(
            c,
            "getPackageManager",
            "()Landroid/content/pm/PackageManager;",
            &[],
        )?
        .l()
    }

    /// Whether `package` is installed and has a screen to open (needs it in the shell's `<queries>`: every Plenty
    /// app and F-Droid are).
    pub fn installed(phone: &Phone, package: &str) -> bool {
        phone
            .with("the app couldn't be looked for", |env, c| {
                let pm = package_manager(env, c)?;
                let p = env.new_string(package)?;
                let i = env
                    .call_method(
                        &pm,
                        "getLaunchIntentForPackage",
                        "(Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&p)],
                    )?
                    .l()?;
                Ok(!i.is_null())
            })
            .unwrap_or(false)
    }

    /// Whether `package` has a screen for `action` (a [`crate::files::Pick::Family`] it can answer).
    pub fn can_answer(phone: &Phone, package: &str, action: &str) -> bool {
        phone
            .with("the app couldn't be looked for", |env, c| {
                let a = env.new_string(action)?;
                let i = env.new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&a)],
                )?;
                let p = env.new_string(package)?;
                env.call_method(
                    &i,
                    "setPackage",
                    "(Ljava/lang/String;)Landroid/content/Intent;",
                    &[JValue::Object(&p)],
                )?;
                let pm = package_manager(env, c)?;
                let r = env
                    .call_method(
                        &i,
                        "resolveActivity",
                        "(Landroid/content/pm/PackageManager;)Landroid/content/ComponentName;",
                        &[JValue::Object(&pm)],
                    )?
                    .l()?;
                Ok(!r.is_null())
            })
            .unwrap_or(false)
    }

    /// Opens `link` (in `package` when given), from the app with a new task.
    fn start(phone: &Phone, link: &str, package: Option<&str>) -> Result<(), String> {
        phone.with("it couldn't be opened", |env, c| {
            let s = env.new_string(link)?;
            let uri = env
                .call_static_method(
                    "android/net/Uri",
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&s)],
                )?
                .l()?;
            let view = env.new_string("android.intent.action.VIEW")?;
            let i = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;Landroid/net/Uri;)V",
                &[JValue::Object(&view), JValue::Object(&uri)],
            )?;
            if let Some(p) = package {
                let p = env.new_string(p)?;
                env.call_method(
                    &i,
                    "setPackage",
                    "(Ljava/lang/String;)Landroid/content/Intent;",
                    &[JValue::Object(&p)],
                )?;
            }
            // FLAG_ACTIVITY_NEW_TASK: started from the app's context
            env.call_method(
                &i,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(0x1000_0000)],
            )?;
            env.call_method(
                c,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&i)],
            )?;
            Ok(())
        })
    }

    /// Opens another app by its package (Plenty Weather's Open Plenty Maps), at `place` when given (its
    /// `plenty_open`, as a widget's or a notification's tap). When it isn't installed: its page in F-Droid, or, without
    /// F-Droid, its page on plentysoftware.org. An error only when nothing could open.
    pub fn open(phone: &Phone, package: &str, place: Option<&str>) -> Result<Opened, String> {
        if installed(phone, package) {
            phone.with("the app couldn't be opened", |env, c| {
                let pm = package_manager(env, c)?;
                let p = env.new_string(package)?;
                let i = env
                    .call_method(
                        &pm,
                        "getLaunchIntentForPackage",
                        "(Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&p)],
                    )?
                    .l()?;
                if i.is_null() {
                    return Err(jni::errors::Error::NullPtr("getLaunchIntentForPackage"));
                }
                if let Some(place) = place {
                    let k = env.new_string("plenty_open")?;
                    let v = env.new_string(place)?;
                    env.call_method(
                        &i,
                        "putExtra",
                        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&k), JValue::Object(&v)],
                    )?;
                }
                env.call_method(
                    &i,
                    "addFlags",
                    "(I)Landroid/content/Intent;",
                    &[JValue::Int(0x1000_0000)],
                )?;
                env.call_method(
                    c,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                    &[JValue::Object(&i)],
                )?;
                Ok(())
            })?;
            return Ok(Opened::App);
        }
        for client in FDROID_CLIENTS {
            if installed(phone, client) && start(phone, &fdroid_link(package), Some(client)).is_ok()
            {
                return Ok(Opened::Fdroid);
            }
        }
        start(phone, &web_page(package), None).map(|()| Opened::Web)
    }
}

#[cfg(target_os = "android")]
pub use android::{can_answer, installed, open};

#[cfg(target_os = "android")]
mod open_with {
    use super::{decide, read_handlers, Choice, Handler, Kept, OpenKind, KEPT_FILE};
    use crate::jcall::{self, Arg};
    use crate::phone::{class, Phone};
    use jni::objects::JValue;

    const OPEN_WITH: &str = "org.plentysoftware.shell.PlentyOpenWith";

    fn kept_path(phone: &Phone) -> Option<std::path::PathBuf> {
        phone.files().map(|d| d.join(KEPT_FILE))
    }

    /// The choices kept on this phone for this app.
    pub fn kept(phone: &Phone) -> Kept {
        kept_path(phone).map(|p| Kept::load(&p)).unwrap_or_default()
    }

    /// Keeps `package` for `kind` ("Always"), or asks each time again with None (Settings' "Ask each time").
    pub fn keep(phone: &Phone, kind: OpenKind, package: Option<&str>) -> Result<(), String> {
        let path = kept_path(phone).ok_or("the app's folder couldn't be found")?;
        let mut k = Kept::load(&path);
        match package {
            Some(p) => k.set(kind, p),
            None => k.forget(kind),
        }
        k.save(&path)
            .map_err(|e| format!("the choice couldn't be kept ({e})"))
    }

    /// The apps on the phone that open `address` (a `content://` address, a file of the app's own, a web link; ""
    /// for a new calendar event) as `kind`, this app left out.
    pub fn handlers(phone: &Phone, kind: OpenKind, address: &str) -> Vec<Handler> {
        let json = jcall::text(
            phone,
            OPEN_WITH,
            "handlers",
            true,
            &[Arg::S(kind.action()), Arg::S(address), Arg::S(kind.mime())],
        )
        .unwrap_or_default();
        read_handlers(&json)
    }

    /// Opens `address` as `kind` in `package`, keeping the choice when `always`. False when it couldn't open.
    pub fn open_in(
        phone: &Phone,
        kind: OpenKind,
        address: &str,
        package: &str,
        always: bool,
    ) -> bool {
        let opened = phone
            .with_screen("it couldn't be opened", |env, a| {
                let cls = class(env, a, OPEN_WITH)?;
                let (act, addr, mime, pkg) = (
                    env.new_string(kind.action())?,
                    env.new_string(address)?,
                    env.new_string(kind.mime())?,
                    env.new_string(package)?,
                );
                env.call_static_method(
                    &cls,
                    "open",
                    "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
                    &[
                        JValue::Object(a),
                        JValue::Object(&act),
                        JValue::Object(&addr),
                        JValue::Object(&mime),
                        JValue::Object(&pkg),
                    ],
                )?
                .z()
            })
            .unwrap_or(false);
        if opened && always {
            let _ = keep(phone, kind, Some(package));
        }
        opened
    }

    /// "Open with, and remember" (plan 2.10): opens `address` as `kind` straight away in the app kept for it (or the
    /// only one that opens it), and answers [`Choice::Open`]; else answers [`Choice::Ask`] with the apps, the
    /// preferred Plenty app first (Plenty Gallery for photos), for the app's centred menu with Always and Just once,
    /// whose tap calls [`open_in`]; or [`Choice::Nothing`]. `prefer` adds Plenty apps ahead of the kind's own.
    pub fn choose(phone: &Phone, kind: OpenKind, address: &str, prefer: &[&str]) -> Choice {
        let mut first: Vec<&str> = prefer.to_vec();
        first.extend(
            kind.prefer()
                .iter()
                .copied()
                .filter(|p| !prefer.contains(p)),
        );
        let k = kept(phone);
        match decide(k.get(kind), handlers(phone, kind, address), &first) {
            Choice::Open(p) => {
                if open_in(phone, kind, address, &p, false) {
                    Choice::Open(p)
                } else {
                    Choice::Ask(super::order(handlers(phone, kind, address), &first))
                }
            }
            other => other,
        }
    }
}

#[cfg(target_os = "android")]
pub use open_with::{choose, handlers, keep, kept, open_in};

/// What [`hand_to`] did (Plenty Core 0.35.0: a shortcut into another app falls back to whatever app Android offers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    /// A preferred Plenty app took it.
    Plenty,
    /// Android's chooser opened, with every app that answers.
    Chooser,
    /// Nothing could open it.
    Nothing,
}

impl Handed {
    /// From the shell's answer (1, 2, anything else).
    pub fn from_code(code: i32) -> Handed {
        match code {
            1 => Handed::Plenty,
            2 => Handed::Chooser,
            _ => Handed::Nothing,
        }
    }
}

/// Hands something to another app: the first of `prefer` (Plenty packages; their debug builds too) that's on the
/// phone and answers `action` on `uri` (and `mime`; either may be ""); otherwise Android's chooser, titled `title`
/// (`plenty_core_open_with`).
#[cfg(target_os = "android")]
pub fn hand_to(
    phone: &crate::phone::Phone,
    prefer: &[&str],
    action: &str,
    uri: &str,
    mime: &str,
    title: &str,
) -> Handed {
    let mut all: Vec<String> = Vec::new();
    for p in prefer {
        all.push((*p).to_string());
        if !p.ends_with(".debug") {
            all.push(format!("{p}.debug"));
        }
    }
    let list = all.join(",");
    let code = match crate::jcall::call(
        phone,
        "hand_to",
        "org.plentysoftware.shell.PlentyHandTo",
        "open",
        true,
        &[
            crate::jcall::Arg::S(&list),
            crate::jcall::Arg::S(action),
            crate::jcall::Arg::S(uri),
            crate::jcall::Arg::S(mime),
            crate::jcall::Arg::S(title),
        ],
        "I",
    ) {
        Ok(crate::jcall::Ret::I(c)) => c,
        _ => 0,
    };
    Handed::from_code(code)
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::{web_page, APPS_PAGE};
    use plenty_sync::family::FAMILY;

    #[test]
    fn the_kept_choice_is_kept_and_forgotten() {
        use super::{Kept, OpenKind};
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let path = dir.path().join(super::KEPT_FILE);
        assert_eq!(Kept::load(&path), Kept::default());
        let mut k = Kept::default();
        k.set(OpenKind::Photo, "org.plentysoftware.gallery");
        k.set(OpenKind::Calendar, "com.example.calendar");
        assert!(k.save(&path).is_ok());
        let mut back = Kept::load(&path);
        assert_eq!(
            back.get(OpenKind::Photo),
            Some("org.plentysoftware.gallery")
        );
        back.forget(OpenKind::Photo);
        assert_eq!(back.get(OpenKind::Photo), None);
        assert_eq!(back.get(OpenKind::Calendar), Some("com.example.calendar"));
        for kind in OpenKind::ALL {
            assert!(!kind.words().starts_with("plenty_core_"), "{kind:?}");
        }
    }

    #[test]
    fn plenty_gallery_comes_first_when_it_is_here() {
        use super::{decide, read_handlers, Choice, OpenKind};
        let hs = read_handlers(
            r#"[{"package":"com.google.android.apps.photos","label":"Photos"},
                {"package":"org.plentysoftware.gallery.debug","label":"Gallery"},
                {"package":""},{"label":"no package"}]"#,
        );
        assert_eq!(hs.len(), 2);
        match decide(None, hs, OpenKind::Photo.prefer()) {
            Choice::Ask(list) => {
                assert_eq!(
                    list.first().map(|h| h.package.as_str()),
                    Some("org.plentysoftware.gallery.debug")
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_family_app_has_its_web_page() {
        for a in FAMILY {
            assert_eq!(
                web_page(a.package),
                format!("{APPS_PAGE}{}/", a.slug),
                "{}",
                a.package
            );
        }
    }

    #[test]
    fn the_manifest_lists_the_family_as_family_toml_says() {
        let manifest = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("android/src/main/AndroidManifest.xml"),
        )
        .unwrap_or_default();
        let block = manifest
            .split_once("family.toml's apps: written by tools/family.py")
            .and_then(|(_, rest)| rest.split_once("end of family.toml's apps"))
            .map(|(block, _)| block)
            .unwrap_or_default();
        let listed: Vec<&str> = block
            .split("<package android:name=\"")
            .skip(1)
            .filter_map(|p| p.split_once('"').map(|(name, _)| name))
            .collect();
        let want: Vec<String> = FAMILY
            .iter()
            .flat_map(|a| [a.package.to_string(), format!("{}.debug", a.package)])
            .collect();
        assert_eq!(listed, want, "run tools/family.py");
    }

    #[test]
    fn a_hand_off_says_what_opened() {
        use super::Handed;
        assert_eq!(Handed::from_code(1), Handed::Plenty);
        assert_eq!(Handed::from_code(2), Handed::Chooser);
        assert_eq!(Handed::from_code(0), Handed::Nothing);
        assert_eq!(Handed::from_code(-3), Handed::Nothing);
    }
}
