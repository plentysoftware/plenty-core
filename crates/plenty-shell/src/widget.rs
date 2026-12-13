//! Home-screen widgets, the Quick Settings tile and launcher shortcuts (docs/SHELL.md "Widgets, the tile and
//! shortcuts").
//!
//! A widget is the app's own layout file (Android draws widgets only from layouts) and the shell's `PlentyWidget`.
//! Each time Android asks for the widget, and each time a key on it is tapped, the shell asks the app's Rust
//! (`plenty_widget`, from [`crate::app_hooks!`]) for a [`WidgetView`]: what each text says, its colours, and what
//! each button does (a key back to Rust, or opening the app at a place). The shell only draws that.
//!
//! The tile (`PlentyTile`) and the app's shortcuts (its `res/xml/shortcuts.xml`) open the app with a place to go;
//! the app reads it with [`opened_at`] when it starts.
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

    /// Where the app was asked to open (a widget's button, the tile or a shortcut), or None for a plain open.
    pub fn opened_at(phone: &Phone) -> Option<String> {
        phone
            .with_screen("the opening place couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok(None);
                }
                let k = env.new_string(OPEN_EXTRA)?;
                let v = env
                    .call_method(
                        &intent,
                        "getStringExtra",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        &[(&k).into()],
                    )?
                    .l()?;
                Ok(string(env, &v))
            })
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
    }
}

#[cfg(target_os = "android")]
pub use android::opened_at;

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
}
