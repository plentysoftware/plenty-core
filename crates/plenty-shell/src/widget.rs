//! Home-screen widgets, the Quick Settings tile and launcher shortcuts (docs/SHELL.md "Widgets, the tile and
//! shortcuts").
//!
//! A widget is the app's own layout file (Android draws widgets only from layouts) and the shell's `PlentyWidget`.
//! Each time Android asks for the widget, and each time a key on it is tapped, the shell asks the app's Rust
//! (`plenty_widget`, from [`crate::app_hooks!`]) for a [`WidgetView`]: what each text says, its colours, and what
//! each button does (a key back to Rust, or opening the app at a place). The shell only draws that.
//!
//! The tile (`PlentyTile`) and the app's shortcuts (`set_shortcuts`, from code as the Kotlin apps do, keeping their ids)
//! open the app with a place to go; the app reads it with `opened_at` when it starts.
//!
//! **Keeping a rewritten app's widgets, tile and shortcuts:** Android forgets a placed widget or an added tile whose
//! class name disappears, and pinned shortcuts keep the intent they were made with. So the Rust app keeps the Kotlin
//! app's class names (a one-line stub `class CalcWidget extends PlentyWidget {}`, the same for the tile, and an
//! `activity-alias` with the old main activity's name), keeps the shortcut ids, and reads the old extra name in
//! `opened_at`.
//!
//! ```
//! use plenty_shell::widget::WidgetView;
//! let v = WidgetView::new("calculator_widget")
//!     .text("display", "1,234")
//!     .tap("key_7", "7")
//!     .open("display", "basic");
//! assert_eq!(v.encode()[0], "calculator_widget");
//! ```

/// The extra an opening intent carries: where in the app to open ("gst", "converter").
pub const OPEN_EXTRA: &str = "plenty_open";

const SEP: char = '\u{1f}';

/// What a widget shows: its layout (the name of the app's layout file) and, by each view's id name in that layout,
/// what it says, its colours, and what tapping it does. A widget with a scrolling list also has its rows
/// ([`WidgetView::rows`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetView {
    layout: String,
    lines: Vec<String>,
    rows: Option<(String, String, Vec<WidgetRow>)>,
}

/// One row of a widget's scrolling list (Plenty Core 0.12.0; To Do's to-dos with their ticks), drawn from the app's
/// row layout: the same instructions as a widget's own views. A row's [`WidgetRow::tap`] comes back to Rust as the
/// widget's tap (a tick), its [`WidgetRow::open`] opens the app at a place (the to-do).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WidgetRow {
    lines: Vec<String>,
}

fn line(kind: &str, view: &str, value: &str) -> String {
    format!("{kind}{SEP}{}{SEP}{}", clean(view), value.replace(SEP, " "))
}

// The instructions a widget and each of its rows share.
macro_rules! instructions {
    ($t:ty) => {
        impl $t {
            fn add(mut self, kind: &str, view: &str, value: &str) -> $t {
                self.lines.push(line(kind, view, value));
                self
            }

            /// What a text view says.
            pub fn text(self, view: &str, value: &str) -> $t {
                self.add("text", view, value)
            }

            /// What a view says for screen readers.
            pub fn spoken(self, view: &str, value: &str) -> $t {
                self.add("spoken", view, value)
            }

            /// A text view's colour (0xAARRGGBB).
            pub fn text_colour(self, view: &str, argb: u32) -> $t {
                self.add("colour", view, &argb.to_string())
            }

            /// A view's background colour (0xAARRGGBB). On a rounded background drawable this tints it.
            pub fn background(self, view: &str, argb: u32) -> $t {
                self.add("back", view, &argb.to_string())
            }

            /// A view's background that keeps its rounded shape (its drawable tinted, Android 12 and newer; a plain
            /// colour before): see-through, dark, light or the app colour ([`Backdrop`]; branch `weather-core`).
            pub fn backdrop(self, view: &str, backdrop: Backdrop) -> $t {
                self.add("round", view, &backdrop.background().to_string())
            }

            /// An image view's tint (0xAARRGGBB): a tick circle in the accent (Plenty Core 0.12.0).
            pub fn tint(self, view: &str, argb: u32) -> $t {
                self.add("tint", view, &argb.to_string())
            }

            /// An image view's picture: one of the app's drawables by name (an empty or ticked circle).
            pub fn image(self, view: &str, drawable: &str) -> $t {
                self.add("image", view, &clean(drawable))
            }

            /// An image view's picture from a photo file on the phone, made small (Plenty Gallery's folder widget).
            pub fn photo(self, view: &str, path: &str) -> $t {
                self.add("photo", view, path)
            }

            /// The time zone a `TextClock` shows (an IANA name: a world clock).
            pub fn zone(self, view: &str, zone: &str) -> $t {
                self.add("zone", view, zone)
            }

            /// A view's background from one of the app's own drawables (`res/drawable/<name>.xml`): a rounded card
            /// in a fixed colour, which a plain background colour can't give.
            pub fn background_drawable(self, view: &str, name: &str) -> $t {
                self.add("backres", view, &clean(name))
            }

            /// A `ProgressBar`'s fill, 0 to 1000 (Budget's bar under Left to spend; branch `budget-core`).
            pub fn progress(self, view: &str, permille: i32) -> $t {
                self.add("progress", view, &permille.clamp(0, 1000).to_string())
            }

            /// A `Chronometer` that counts up by itself from `since_ms` (ms since 1970: when the recording started,
            /// less any time paused), so a widget's time moves every second without the app waking (Voice Recorder's
            /// Record and Quick record widgets while recording; Android limits a widget's own updates). Not
            /// `running`: it stands still at the time it shows (paused).
            pub fn live_clock(self, view: &str, since_ms: i64, running: bool) -> $t {
                self.add(
                    "chrono",
                    view,
                    &format!("{since_ms},{}", if running { 1 } else { 0 }),
                )
            }

            /// Shows or hides a view (hidden takes no room).
            pub fn shown(self, view: &str, shown: bool) -> $t {
                self.add("shown", view, if shown { "1" } else { "0" })
            }

            /// Crosses a text view's words out (a done to-do), or not.
            pub fn crossed_out(self, view: &str, crossed: bool) -> $t {
                self.add("strike", view, if crossed { "1" } else { "0" })
            }

            /// Tapping `view` sends `key` back to the app's Rust, which answers with the widget's new view.
            pub fn tap(self, view: &str, key: &str) -> $t {
                self.add("tap", view, key)
            }

            /// Tapping `view` opens the app at `place` ([`opened_at`] says it); "" opens it as it was.
            pub fn open(self, view: &str, place: &str) -> $t {
                self.add("open", view, place)
            }
        }
    };
}

instructions!(WidgetView);
instructions!(WidgetRow);

impl WidgetRow {
    /// A row (its instructions follow).
    pub fn new() -> WidgetRow {
        WidgetRow::default()
    }
}

impl WidgetView {
    /// A widget drawn from the app's layout `layout` (`res/layout/<layout>.xml`).
    pub fn new(layout: &str) -> WidgetView {
        WidgetView {
            layout: clean(layout),
            lines: Vec::new(),
            rows: None,
        }
    }

    /// The rows of the layout's scrolling list `list` (a `ListView` id), each drawn from the app's layout
    /// `row_layout`. The app declares the shell's `PlentyWidgetRows` and `PlentyWidgetTap` (docs/SHELL.md).
    pub fn rows(mut self, list: &str, row_layout: &str, rows: Vec<WidgetRow>) -> WidgetView {
        self.rows = Some((clean(list), clean(row_layout), rows));
        self
    }

    /// The view shown instead of the list `list` while it has no rows ("Nothing due today.").
    pub fn empty(self, list: &str, view: &str) -> WidgetView {
        self.add("empty", list, &clean(view))
    }

    /// The form the shell's Java reads: the layout, then one line per instruction; then, for a list, a `rows` line
    /// and each row's instructions after a `row` line.
    pub fn encode(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.lines.len() + 1);
        out.push(self.layout.clone());
        out.extend(self.lines.iter().cloned());
        if let Some((list, layout, rows)) = &self.rows {
            out.push(format!("rows{SEP}{list}{SEP}{layout}"));
            for r in rows {
                out.push(format!("row{SEP}{SEP}"));
                out.extend(r.lines.iter().cloned());
            }
        }
        out
    }
}

/// A widget's background (Plenty Core branch `weather-core`; Weather handover §7.6, the Kotlin Weather's colours
/// exactly): the app colour, dark, light, or see-through, which lets the wallpaper show behind a light veil so white
/// words still read.
///
/// ```
/// use plenty_shell::widget::Backdrop;
/// assert_eq!(Backdrop::SeeThrough.background(), 0x5500_0000);
/// assert_eq!(Backdrop::Light.text(), 0xFF16_1A1F);
/// assert_eq!(Backdrop::from_word("clear", 0x0B4F6C), Backdrop::SeeThrough);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// The app colour (0xRRGGBB), solid.
    App(u32),
    /// Nearly solid dark.
    Dark,
    /// Nearly solid light.
    Light,
    /// See-through: the wallpaper shows.
    SeeThrough,
}

impl Backdrop {
    /// From the Kotlin Weather's stored words (`app`, `dark`, `light`, `clear`); anything else is the app colour.
    pub fn from_word(word: &str, app: u32) -> Backdrop {
        match word {
            "dark" => Backdrop::Dark,
            "light" => Backdrop::Light,
            "clear" | "see_through" => Backdrop::SeeThrough,
            _ => Backdrop::App(app),
        }
    }

    /// The background (0xAARRGGBB).
    pub fn background(self) -> u32 {
        match self {
            Backdrop::App(rgb) => 0xFF00_0000 | (rgb & 0xFF_FFFF),
            Backdrop::Dark => 0xF016_1A1F,
            Backdrop::Light => 0xF5FF_FFFF,
            Backdrop::SeeThrough => 0x5500_0000,
        }
    }

    /// The words' colour on it (0xAARRGGBB).
    pub fn text(self) -> u32 {
        match self {
            Backdrop::Light => 0xFF16_1A1F,
            Backdrop::App(rgb) if luminance(rgb) > 0.5 => 0xFF16_1A1F,
            _ => 0xFFFF_FFFF,
        }
    }
}

fn luminance(rgb: u32) -> f64 {
    let ch = |shift: u32| {
        let c = f64::from((rgb >> shift) & 0xFF) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
}

/// A view or layout name as Android's resources allow it (letters, digits, `_`).
fn clean(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// The action Android's app-settings button opens an app with (its "App settings" or cog on the app's info page),
/// as `widget::opened_action` reads it (Android only): an app opens its Settings for it.
pub const SETTINGS_ACTION: &str = "android.intent.action.APPLICATION_PREFERENCES";

/// The widget being set up, from the place the app was opened at (`widget_setup:<id>`, from the shell's
/// `PlentyWidgetSetup`).
///
/// ```
/// assert_eq!(plenty_shell::widget::setting_up("widget_setup:42"), Some(42));
/// assert_eq!(plenty_shell::widget::setting_up("today"), None);
/// ```
pub fn setting_up(place: &str) -> Option<i32> {
    place.strip_prefix("widget_setup:")?.parse().ok()
}

/// Android's answer to `request_tile` (Plenty Core 0.33.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileAnswer {
    /// The tile was added.
    Added,
    /// It was there already.
    AlreadyAdded,
    /// The person said no.
    NotAdded,
    /// Android 12 or older (or no status bar to ask): the person adds it by editing Quick Settings; say how.
    Unsupported,
    /// Android couldn't ask (another question was showing, or the app wasn't in front), or `request_tile_named`'s
    /// name isn't one of the app's tiles.
    Failed,
}

impl TileAnswer {
    /// From the shell's word.
    ///
    /// ```
    /// use plenty_shell::widget::TileAnswer;
    /// assert_eq!(TileAnswer::from_word(Some("added")), TileAnswer::Added);
    /// assert_eq!(TileAnswer::from_word(Some("unsupported")), TileAnswer::Unsupported);
    /// assert_eq!(TileAnswer::from_word(None), TileAnswer::Failed);
    /// ```
    pub fn from_word(word: Option<&str>) -> TileAnswer {
        match word {
            Some("added") => TileAnswer::Added,
            Some("already") => TileAnswer::AlreadyAdded,
            Some("no") => TileAnswer::NotAdded,
            Some("unsupported") => TileAnswer::Unsupported,
            _ => TileAnswer::Failed,
        }
    }

    /// The tile is in Quick Settings now.
    pub fn there(self) -> bool {
        matches!(self, TileAnswer::Added | TileAnswer::AlreadyAdded)
    }
}

/// The widget number the hook gets for a tap on a Quick Settings tile that acts (the manifest's
/// `org.plentysoftware.tile_tap` meta-data, branch `health-core`): the hook does the job and sets the tile's line; the
/// view it returns is ignored.
pub const TILE: i32 = -1;

/// For an app with no widget ([`crate::app_hooks!`] uses this when `widget:` is left out).
pub fn none<T>(_widget: i32, _tap: Option<&str>, _phone: &T) -> Option<WidgetView> {
    None
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::{jint, jobjectArray};
    use jni::JNIEnv;

    use super::{WidgetView, OPEN_EXTRA};
    use crate::phone::Phone;

    extern "Rust" {
        // Defined by the app, through `plenty_shell::app_hooks!`.
        fn plenty_widget(widget: i32, tap: Option<&str>, phone: &Phone) -> Option<WidgetView>;
    }

    fn string(env: &mut JNIEnv<'_>, o: &JObject<'_>) -> Option<String> {
        if o.is_null() {
            return None;
        }
        let s = JString::from(env.new_local_ref(o).ok()?);
        let out: String = env.get_string(&s).ok()?.into();
        Some(out)
    }

    /// `PlentyWidget.draw`: the app's view for widget `id`, after `tap` (null when Android only asks to draw it).
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyWidget.draw"): only reads what JNI hands it,
    // and calls the app's widget hook, which app_hooks! defines with exactly this signature.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyWidget_draw<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
        id: jint,
        tap: JString<'a>,
    ) -> jobjectArray {
        let none = std::ptr::null_mut();
        let tap = string(&mut env, &tap);
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return none;
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature (app_hooks!).
        #[allow(unsafe_code)]
        let Some(view) = (unsafe { plenty_widget(id, tap.as_deref(), &phone) }) else {
            return none;
        };
        let lines = view.encode();
        let out = (|| -> jni::errors::Result<jobjectArray> {
            let n = i32::try_from(lines.len()).unwrap_or(0);
            let arr = env.new_object_array(n, "java/lang/String", JObject::null())?;
            for (i, l) in (0..n).zip(lines.iter()) {
                let s = env.new_string(l)?;
                env.set_object_array_element(&arr, i, s)?;
            }
            Ok(arr.into_raw())
        })();
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        out.unwrap_or(none)
    }

    /// Where the app was asked to open (a widget's button, the tile or a shortcut), or None for a plain open. `older`
    /// are the old Kotlin app's extra names for the same thing (pinned shortcuts keep the intent they were made with),
    /// read when [`OPEN_EXTRA`] isn't there.
    pub fn opened_at(phone: &Phone, older: &[&str]) -> Option<String> {
        phone
            .with_screen("the opening place couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                for name in std::iter::once(OPEN_EXTRA).chain(older.iter().copied()) {
                    let k = env.new_string(name)?;
                    let v = env
                        .call_method(
                            &intent,
                            "getStringExtra",
                            "(Ljava/lang/String;)Ljava/lang/String;",
                            &[(&k).into()],
                        )?
                        .l()?;
                    if let Some(s) = string(env, &v).filter(|s| !s.is_empty()) {
                        return Ok(Some(s));
                    }
                }
                Ok(None)
            })
            .ok()
            .flatten()
    }

    /// The action of the intent that opened the app's screen (`android.intent.action.MAIN` from the launcher;
    /// [`SETTINGS_ACTION`] from Android's app-settings button, through the app's settings alias), or None.
    pub fn opened_action(phone: &Phone) -> Option<String> {
        phone
            .with_screen("the opening action couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                let action = env
                    .call_method(&intent, "getAction", "()Ljava/lang/String;", &[])?
                    .l()?;
                Ok(string(env, &action))
            })
            .ok()
            .flatten()
    }

    /// The link the app was opened with (the intent's data, as an `<intent-filter>` with a `<data android:scheme>`
    /// hands it: Plenty Connect's `plentyconnect://join?…`), when its scheme is `scheme`; None for a plain open or a
    /// link of any other scheme, so an app only ever reads the links it asked for.
    pub fn opened_link(phone: &Phone, scheme: &str) -> Option<String> {
        phone
            .with_screen("the opening link couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                let uri = env
                    .call_method(&intent, "getData", "()Landroid/net/Uri;", &[])?
                    .l()?;
                if uri.is_null() {
                    return Ok(None);
                }
                let text = env
                    .call_method(&uri, "toString", "()Ljava/lang/String;", &[])?
                    .l()?;
                Ok(string(env, &text).filter(|s| {
                    s.split_once(':')
                        .is_some_and(|(s, _)| s.eq_ignore_ascii_case(scheme))
                }))
            })
            .ok()
            .flatten()
    }

    /// Draws every one of the app's widgets again, of every kind it declares (after a change, after a sync, at
    /// midnight), each asking the app's `plenty_widget` hook (Plenty Core 0.12.0).
    pub fn refresh_all(phone: &Phone) -> Result<(), String> {
        phone.with("the widgets couldn't be drawn again", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyWidget")?;
            env.call_static_method(
                &cls,
                "refreshAll",
                "(Landroid/content/Context;)V",
                &[jni::objects::JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// The widget class (its full name) a placed widget belongs to, for an app with more than one kind of widget.
    pub fn provider_of(phone: &Phone, widget: i32) -> Option<String> {
        phone
            .with("the widget's kind couldn't be read", |env, c| {
                let m = env
                    .call_static_method(
                        "android/appwidget/AppWidgetManager",
                        "getInstance",
                        "(Landroid/content/Context;)Landroid/appwidget/AppWidgetManager;",
                        &[c.into()],
                    )?
                    .l()?;
                let info = env
                    .call_method(
                        &m,
                        "getAppWidgetInfo",
                        "(I)Landroid/appwidget/AppWidgetProviderInfo;",
                        &[widget.into()],
                    )?
                    .l()?;
                if info.is_null() {
                    return Ok(None);
                }
                let p = env
                    .get_field(&info, "provider", "Landroid/content/ComponentName;")?
                    .l()?;
                let n = env
                    .call_method(&p, "getClassName", "()Ljava/lang/String;", &[])?
                    .l()?;
                Ok(string(env, &n))
            })
            .ok()
            .flatten()
    }

    /// Whether the home screen can be asked to place one of the app's widgets (Android 8 and newer, when the home
    /// screen allows it; Plenty Core branch `weather-core`).
    pub fn can_pin(phone: &Phone) -> bool {
        phone
            .with("the home screen couldn't be asked", |env, c| {
                let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyWidget")?;
                env.call_static_method(
                    &cls,
                    "canPin",
                    "(Landroid/content/Context;)Z",
                    &[jni::objects::JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Asks the home screen to place one of the app's widgets of the kind `receiver` (the class name of its
    /// receiver, as `PlentyWidget` or a one-line stub's). Android shows its own question; false when the home screen
    /// can't be asked (the app then shows its how-to). A placed widget with a setup step opens it, as usual.
    pub fn request_pin(phone: &Phone, receiver: &str) -> bool {
        phone
            .with("the home screen couldn't be asked", |env, c| {
                let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyWidget")?;
                let r = env.new_string(receiver)?;
                env.call_static_method(
                    &cls,
                    "pin",
                    "(Landroid/content/Context;Ljava/lang/String;)Z",
                    &[
                        jni::objects::JValue::Object(c),
                        jni::objects::JValue::Object(&r),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Words another app shared to this one (Android's "Share" with plain text, `ACTION_SEND` with `EXTRA_TEXT`:
    /// a map app's place, a link), when the app was opened that way; None otherwise. The app declares the share
    /// target in its manifest (docs/SHELL.md). A `geo:` link comes through [`opened_link`] with the scheme "geo"
    /// (Plenty Core branch `weather-core`).
    pub fn opened_text(phone: &Phone) -> Option<String> {
        shared_extra(phone, "android.intent.extra.TEXT", 4000)
    }

    /// The address of a file another app shared to this one (Android's "Share" with a picture or a file,
    /// `ACTION_SEND` with `EXTRA_STREAM`: a photo to send as a picture message), with its type, when the app was
    /// opened that way; None otherwise. Android lets the app read it for as long as its screen is open: read it with
    /// `rows::read` straight away. The app declares the share target (its `mimeType`s) in its manifest (branch
    /// `talk-core`).
    pub fn opened_stream(phone: &Phone) -> Option<(String, String)> {
        phone
            .with_screen("what was shared couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                let action = env
                    .call_method(&intent, "getAction", "()Ljava/lang/String;", &[])?
                    .l()?;
                if string(env, &action).as_deref() != Some("android.intent.action.SEND") {
                    return Ok(None);
                }
                let k = env.new_string("android.intent.extra.STREAM")?;
                let v = env
                    .call_method(
                        &intent,
                        "getParcelableExtra",
                        "(Ljava/lang/String;)Landroid/os/Parcelable;",
                        &[(&k).into()],
                    )?
                    .l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let uri = env
                    .call_method(&v, "toString", "()Ljava/lang/String;", &[])?
                    .l()?;
                let kind = env
                    .call_method(&intent, "getType", "()Ljava/lang/String;", &[])?
                    .l()?;
                let kind = string(env, &kind).unwrap_or_default();
                Ok(string(env, &uri).map(|u| (u, kind)))
            })
            .ok()
            .flatten()
            .filter(|(u, _)| u.starts_with("content://"))
    }

    /// The subject another app gave with what it shared (`ACTION_SEND` with `EXTRA_SUBJECT`: an email's subject, a
    /// page's title), when the app was opened that way; None otherwise. Plenty Notes titles a shared note with it,
    /// as 0.20.4 did. At most 200 characters, on one line.
    pub fn opened_subject(phone: &Phone) -> Option<String> {
        shared_extra(phone, "android.intent.extra.SUBJECT", 200)
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|t| !t.is_empty())
    }

    /// The screen's name the app was opened through, when it isn't the app's own (an `<activity-alias>`: Plenty
    /// Bookmarks' second share-sheet entry, "Add to reading list"): its full class name, or None (branch
    /// `bookmarks-core`).
    pub fn opened_component(phone: &Phone) -> Option<String> {
        phone
            .with_screen("how the app was opened couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                let c = env
                    .call_method(
                        &intent,
                        "getComponent",
                        "()Landroid/content/ComponentName;",
                        &[],
                    )?
                    .l()?;
                if c.is_null() {
                    return Ok(None);
                }
                let name = env
                    .call_method(&c, "getClassName", "()Ljava/lang/String;", &[])?
                    .l()?;
                Ok(string(env, &name))
            })
            .ok()
            .flatten()
    }

    /// One words extra of the `ACTION_SEND` the app was opened with, at most `cap` characters.
    fn shared_extra(phone: &Phone, key: &str, cap: usize) -> Option<String> {
        phone
            .with_screen("what was shared couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                let action = env
                    .call_method(&intent, "getAction", "()Ljava/lang/String;", &[])?
                    .l()?;
                if string(env, &action).as_deref() != Some("android.intent.action.SEND") {
                    return Ok(None);
                }
                let k = env.new_string(key)?;
                let v = env
                    .call_method(
                        &intent,
                        "getCharSequenceExtra",
                        "(Ljava/lang/String;)Ljava/lang/CharSequence;",
                        &[(&k).into()],
                    )?
                    .l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let text = env
                    .call_method(&v, "toString", "()Ljava/lang/String;", &[])?
                    .l()?;
                // a share is at most a few lines: anything past `cap` characters is left out
                Ok(string(env, &text).map(|t| t.chars().take(cap).collect::<String>()))
            })
            .ok()
            .flatten()
            .filter(|t| !t.trim().is_empty())
    }

    /// Draws every placed widget of the app's widget class `provider` again (its full name, such as
    /// `org.plentysoftware.clock.ClockWidget`), after a change it shows.
    pub fn refresh(phone: &Phone, provider: &str) -> Result<(), String> {
        phone.with("the widgets couldn't be drawn again", |env, c| {
            let w = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyWidget")?;
            let p = crate::phone::class(env, c, provider)?;
            env.call_static_method(
                &w,
                "refresh",
                "(Landroid/content/Context;Ljava/lang/Class;)V",
                &[c.into(), (&p).into()],
            )?;
            Ok(())
        })
    }

    /// Whether Android handed the open screen a new intent since this was last asked (a shop's page or files shared
    /// to the app while it was already open; the app's screen must be `PlentyActivity`, which keeps the new intent):
    /// then [`opened_at`], [`opened_text`] and [`opened_link`] read the new one. Asking forgets it.
    pub fn took_new_intent(phone: &Phone) -> bool {
        phone
            .with("the new intent couldn't be checked", |env, c| {
                let a = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyActivity")?;
                env.call_static_method(&a, "takeFresh", "()Z", &[])?.z()
            })
            .unwrap_or(false)
    }

    /// A widget set up (its note or list picked in the app, after [`setting_up`]): the app steps back so the
    /// person is on the home screen with the new widget again, as the Kotlin apps' setup screens did (the app stayed
    /// open; the Notes Pixel check, 15 Dec 2026). The app's screen stays as it was for next time.
    pub fn done_setting_up(phone: &Phone) {
        let _ = phone.with_screen("the app couldn't step back", |env, a| {
            env.call_method(
                a,
                "moveTaskToBack",
                "(Z)Z",
                &[jni::objects::JValue::Bool(1)],
            )?
            .z()
        });
    }

    /// Asks Android to add the app's Quick Settings tile (Plenty Core 0.33.0: Wallet's, Warranty's and Weather's Add
    /// the tile; `StatusBarManager.requestAddTileService`, Android 13 and newer). Android shows its own small
    /// question; `then` gets the answer, on Android's main thread. `label` names the tile ("" for the manifest's).
    /// Needs the app open.
    pub fn request_tile(
        phone: &Phone,
        label: &str,
        then: impl FnOnce(super::TileAnswer) + Send + 'static,
    ) -> Result<(), String> {
        request_tile_named(phone, "", label, then)
    }

    /// The same for one of the app's tiles, by its class (Plenty Core 0.35.3, for an app with two: Talk's New text
    /// tile): the full name (`org.plentysoftware.talk.NewTextTile`), the name after the package (`.NewTextTile`) or
    /// the bare class name (`NewTextTile`). Only a `PlentyTile` in the app's own manifest counts; another name gets
    /// [`TileAnswer::Failed`]. `""` is the app's first tile, as [`request_tile`].
    pub fn request_tile_named(
        phone: &Phone,
        tile: &str,
        label: &str,
        then: impl FnOnce(super::TileAnswer) + Send + 'static,
    ) -> Result<(), String> {
        let request =
            crate::files::waiting(move |a| then(super::TileAnswer::from_word(a.as_deref())));
        let out = phone.with_screen("the tile couldn't be offered", |env, a| {
            let t = crate::phone::class(env, a, "org.plentysoftware.shell.PlentyTile")?;
            let k = env.new_string(tile)?;
            let l = env.new_string(label)?;
            env.call_static_method(
                &t,
                "requestAdd",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;I)V",
                &[a.into(), (&k).into(), (&l).into(), request.into()],
            )?;
            Ok(())
        });
        if out.is_err() {
            crate::files::forget(request);
        }
        out
    }

    /// The Quick Settings tile's line under its name (Clock: the next alarm; empty for none). Kept, so the tile
    /// shows it whenever it's pulled down.
    pub fn set_tile(phone: &Phone, line: &str) -> Result<(), String> {
        phone.with("the tile couldn't be changed", |env, c| {
            let t = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyTile")?;
            let l = env.new_string(line)?;
            env.call_static_method(
                &t,
                "setLine",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[c.into(), (&l).into()],
            )?;
            Ok(())
        })
    }

    /// Sets the app's launcher shortcuts: each (id, label, the app's drawable name for its icon, place to open). Uses
    /// the same ids as the old app so shortcuts people pinned are updated, not lost.
    pub fn set_shortcuts(
        phone: &Phone,
        shortcuts: &[(&str, &str, &str, &str)],
    ) -> Result<(), String> {
        phone.with("the shortcuts couldn't be set", |env, c| {
            let sm_class = env.find_class("android/content/pm/ShortcutManager")?;
            let sm = env.call_method(c, "getSystemService", "(Ljava/lang/Class;)Ljava/lang/Object;", &[(&sm_class).into()])?.l()?;
            if sm.is_null() {
                return Ok(());
            }
            let pkg = env.call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
            let pm = env.call_method(c, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
            let res = env.call_method(c, "getResources", "()Landroid/content/res/Resources;", &[])?.l()?;
            let list = env.new_object("java/util/ArrayList", "()V", &[])?;
            for (id, label, icon, place) in shortcuts {
                let intent = env
                    .call_method(&pm, "getLaunchIntentForPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[(&pkg).into()])?
                    .l()?;
                if intent.is_null() {
                    continue;
                }
                let view = env.new_string("android.intent.action.VIEW")?;
                env.call_method(&intent, "setAction", "(Ljava/lang/String;)Landroid/content/Intent;", &[(&view).into()])?;
                // FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_CLEAR_TASK
                env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[(0x1000_0000 | 0x0000_8000).into()])?;
                let (k, v) = (env.new_string(OPEN_EXTRA)?, env.new_string(place)?);
                env.call_method(&intent, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[(&k).into(), (&v).into()])?;
                let (jid, jlabel) = (env.new_string(id)?, env.new_string(label)?);
                let b = env.new_object("android/content/pm/ShortcutInfo$Builder", "(Landroid/content/Context;Ljava/lang/String;)V", &[c.into(), (&jid).into()])?;
                env.call_method(&b, "setShortLabel", "(Ljava/lang/CharSequence;)Landroid/content/pm/ShortcutInfo$Builder;", &[(&jlabel).into()])?;
                env.call_method(&b, "setIntent", "(Landroid/content/Intent;)Landroid/content/pm/ShortcutInfo$Builder;", &[(&intent).into()])?;
                let (jicon, kind) = (env.new_string(icon)?, env.new_string("drawable")?);
                let res_id = env
                    .call_method(&res, "getIdentifier", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I", &[(&jicon).into(), (&kind).into(), (&pkg).into()])?
                    .i()?;
                if res_id != 0 {
                    let ic = env
                        .call_static_method("android/graphics/drawable/Icon", "createWithResource", "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;", &[c.into(), res_id.into()])?
                        .l()?;
                    env.call_method(&b, "setIcon", "(Landroid/graphics/drawable/Icon;)Landroid/content/pm/ShortcutInfo$Builder;", &[(&ic).into()])?;
                }
                let info = env.call_method(&b, "build", "()Landroid/content/pm/ShortcutInfo;", &[])?.l()?;
                env.call_method(&list, "add", "(Ljava/lang/Object;)Z", &[(&info).into()])?;
            }
            env.call_method(&sm, "setDynamicShortcuts", "(Ljava/util/List;)Z", &[(&list).into()])?;
            // pinned ones with these ids take the new intent too
            env.call_method(&sm, "updateShortcuts", "(Ljava/util/List;)Z", &[(&list).into()])?;
            Ok(())
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{
    can_pin, done_setting_up, opened_action, opened_at, opened_component, opened_link,
    opened_stream, opened_subject, opened_text, provider_of, refresh, refresh_all, request_pin,
    request_tile, request_tile_named, set_shortcuts, set_tile, took_new_intent,
};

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
    fn encodes_what_the_java_reads() {
        let v = WidgetView::new("calc widget!")
            .text("display", "12\u{1f}3")
            .text_colour("display", 0xFF00_FF00)
            .background("root", 0xFF00_0000)
            .tap("key_plus", "+")
            .open("display", "")
            .spoken("key_plus", "Plus");
        let e = v.encode();
        assert_eq!(e[0], "calcwidget");
        assert_eq!(e[1], "text\u{1f}display\u{1f}12 3");
        assert_eq!(e[2], format!("colour\u{1f}display\u{1f}{}", 0xFF00_FF00u32));
        assert_eq!(e[4], "tap\u{1f}key_plus\u{1f}+");
        assert_eq!(e[5], "open\u{1f}display\u{1f}");
        assert_eq!(e.len(), 7);
        assert_eq!(none(1, None, &()), None);
    }

    #[test]
    fn a_live_clock_as_the_java_reads_it() {
        let e = WidgetView::new("rec")
            .live_clock("time", 1_765_000_000_000, true)
            .live_clock("still", 5, false)
            .encode();
        assert_eq!(e[1], "chrono\u{1f}time\u{1f}1765000000000,1");
        assert_eq!(e[2], "chrono\u{1f}still\u{1f}5,0");
    }

    #[test]
    fn a_list_widget_as_the_java_reads_it() {
        let rows = vec![
            WidgetRow::new()
                .text("title", "Put the bins out")
                .image("tick", "td tick off")
                .tap("tick", "tick:todo-1")
                .open("title", "todo:todo-1")
                .crossed_out("title", false),
            WidgetRow::new()
                .text("title", "Water the garden")
                .crossed_out("title", true)
                .shown("line", false)
                .tint("tick", 0xFFF5_C451),
        ];
        let v = WidgetView::new("todo_today")
            .text("header", "Today")
            .empty("list", "nothing")
            .rows("list", "todo_row", rows);
        let e = v.encode();
        assert_eq!(e[2], "empty\u{1f}list\u{1f}nothing");
        assert_eq!(e[3], "rows\u{1f}list\u{1f}todo_row");
        assert_eq!(e[4], "row\u{1f}\u{1f}");
        assert_eq!(e[6], "image\u{1f}tick\u{1f}tdtickoff");
        assert_eq!(e[9], "strike\u{1f}title\u{1f}0");
        assert_eq!(e[10], "row\u{1f}\u{1f}");
        assert_eq!(e[13], "shown\u{1f}line\u{1f}0");
        assert_eq!(e[14], format!("tint\u{1f}tick\u{1f}{}", 0xFFF5_C451u32));
        assert_eq!(e.len(), 15);
        let z = WidgetView::new("w")
            .zone("clock_1", "Europe/London")
            .shown("row_2", false)
            .encode();
        assert_eq!(z[1], "zone\u{1f}clock_1\u{1f}Europe/London");
        assert_eq!(z[2], "shown\u{1f}row_2\u{1f}0");
        let b = WidgetView::new("w")
            .background_drawable("root", "clk_widget_bg_light!")
            .encode();
        assert_eq!(b[1], "backres\u{1f}root\u{1f}clk_widget_bg_light");
        // a widget with no list is as before
        assert_eq!(WidgetView::new("w").text("a", "b").encode().len(), 2);
    }
}
