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
/// what it says, its colours, and what tapping it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetView {
    layout: String,
    lines: Vec<String>,
}

impl WidgetView {
    /// A widget drawn from the app's layout `layout` (`res/layout/<layout>.xml`).
    pub fn new(layout: &str) -> WidgetView {
        WidgetView {
            layout: clean(layout),
            lines: Vec::new(),
        }
    }

    fn add(mut self, kind: &str, view: &str, value: &str) -> WidgetView {
        self.lines.push(format!(
            "{kind}{SEP}{}{SEP}{}",
            clean(view),
            value.replace(SEP, " ")
        ));
        self
    }

    /// The time zone a `TextClock` shows (an IANA name: a world clock).
    pub fn zone(self, view: &str, zone: &str) -> WidgetView {
        self.add("zone", view, zone)
    }

    /// Shows or hides a view (a row with nothing in it).
    pub fn shown(self, view: &str, shown: bool) -> WidgetView {
        self.add("shown", view, if shown { "1" } else { "0" })
    }

    /// What a text view says.
    pub fn text(self, view: &str, value: &str) -> WidgetView {
        self.add("text", view, value)
    }

    /// What a text view says for screen readers.
    pub fn spoken(self, view: &str, value: &str) -> WidgetView {
        self.add("spoken", view, value)
    }

    /// A text view's colour (0xAARRGGBB).
    pub fn text_colour(self, view: &str, argb: u32) -> WidgetView {
        self.add("colour", view, &argb.to_string())
    }

    /// A view's background colour (0xAARRGGBB). On a rounded background drawable this tints it.
    pub fn background(self, view: &str, argb: u32) -> WidgetView {
        self.add("back", view, &argb.to_string())
    }

    /// A view's background from one of the app's own drawables (`res/drawable/<name>.xml`): a rounded card in a
    /// fixed colour, which a plain background colour can't give.
    pub fn background_drawable(self, view: &str, name: &str) -> WidgetView {
        let name = clean(name);
        self.add("backres", view, &name)
    }

    /// Tapping `view` sends `key` back to the app's Rust, which answers with the widget's new view.
    pub fn tap(self, view: &str, key: &str) -> WidgetView {
        self.add("tap", view, key)
    }

    /// Tapping `view` opens the app at `place` ([`opened_at`] says it); "" opens it as it was.
    pub fn open(self, view: &str, place: &str) -> WidgetView {
        self.add("open", view, place)
    }

    /// The form the shell's Java reads: the layout, then one line per instruction.
    pub fn encode(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.lines.len() + 1);
        out.push(self.layout.clone());
        out.extend(self.lines.iter().cloned());
        out
    }
}

/// A view or layout name as Android's resources allow it (letters, digits, `_`).
fn clean(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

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
pub use android::{opened_at, opened_link, provider_of, refresh, set_shortcuts, set_tile};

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
    }
}
