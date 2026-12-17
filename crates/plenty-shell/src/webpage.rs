//! Web pages in Android's own browser (WebView), for an app that reads a page the person gave it (Plenty Core branch
//! `pricetracker-core`, Plenty Price Tracker's shops). Two parts, through the shell's small `PlentyWebPage` and
//! `PlentyWebScreen`; the waiting and reading are the app's, in Rust:
//!
//! - **A page out of sight** ([`open`], [`state`], [`run`], [`blank`]): one page at a time, scripts on (shops need
//!   them), pictures, the phone's files, location and Google's Safe Browsing reports off. It stays on the page's own
//!   site: a page that sends it anywhere else is stopped. Some shops turn plain requests away ("are you a robot?")
//!   but let a real browser through once the page's own checks have run. Never on the main thread: [`run`] waits
//!   for the page's answer.
//! - **A page on screen** ([`show`]): the page with a bar saying whose page it is and one pinned button. The person
//!   can tick a shop's "I'm not a robot" box or pick a size, then the button runs the app's script on the page and
//!   hands its answer back. Only pages on the same site, over https; a page asking to open another app stays here.
//!
//! Both use the app's own WebView folder, so cookies a shop set (that the person is a person) are the same in both,
//! and the same as the Kotlin app's before the rewrite.
//!
//! ```
//! use plenty_shell::webpage::PageState;
//! let s = PageState::from_answer("1|404|0|0");
//! assert!(s.finished && s.status == 404 && !s.failed && !s.no_browser);
//! ```

/// What the page out of sight has done so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageState {
    /// It finished loading (or gave up).
    pub finished: bool,
    /// The main page's HTTP status (200 until it says otherwise).
    pub status: u16,
    /// It couldn't be loaded, it tried to leave the site, or the browser stopped.
    pub failed: bool,
    /// Android's browser (Android System WebView) is off or missing on this phone.
    pub no_browser: bool,
}

impl PageState {
    /// Reads `PlentyWebPage.state`'s answer: `finished|status|failed|no browser`, each `1` or `0` but the status.
    pub fn from_answer(s: &str) -> PageState {
        let parts: Vec<&str> = s.split('|').map(str::trim).collect();
        let flag = |i: usize| parts.get(i).is_some_and(|p| *p == "1");
        PageState {
            finished: flag(0),
            status: parts
                .get(1)
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(200),
            failed: flag(2),
            no_browser: flag(3),
        }
    }
}

/// A page on screen, and what its bar and button say.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Screen {
    /// The page (https).
    pub url: String,
    /// The site it may move around on ("harveynorman.com.au"): the page and anything under it.
    pub site: String,
    /// The bar's title (the shop's name).
    pub title: String,
    /// What a screen reader says for the bar's back arrow ("Back").
    pub back: String,
    /// The button's words ("Use the price on this page").
    pub button: String,
    /// What to say when the button is tapped on another site's page ("Go back to Harvey Norman's page first.").
    pub elsewhere: String,
    /// What to say when the phone has no browser.
    pub no_browser: String,
    /// The script the button runs; its answer is handed back.
    pub script: String,
    /// The bar's colour (`0xRRGGBB`).
    pub bar: u32,
    /// The button's colour.
    pub accent: u32,
    /// The words' colour on the button.
    pub on_accent: u32,
    /// Hide the page from screenshots (the app's Hide from screenshots).
    pub secure: bool,
}

/// The answer [`show`] hands back: the script's answer (Android's JSON for it), or None when the person backed out.
pub type Used = Option<String>;

#[cfg(target_os = "android")]
mod android {
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::Mutex;

    use jni::objects::{JClass, JString, JValue};
    use jni::JNIEnv;

    use super::{PageState, Screen, Used};
    use crate::phone::{class, Phone};

    const PAGE: &str = "org.plentysoftware.shell.PlentyWebPage";

    /// Opens `url` out of sight, staying on `site`. Comes back at once: ask [`state`] until it's finished.
    pub fn open(phone: &Phone, url: &str, site: &str) -> Result<(), String> {
        phone.with("the page couldn't be opened", |env, c| {
            let cls = class(env, c, PAGE)?;
            let (u, s) = (env.new_string(url)?, env.new_string(site)?);
            env.call_static_method(
                &cls,
                "open",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&u), JValue::Object(&s)],
            )?;
            Ok(())
        })
    }

    /// What the page out of sight has done so far.
    pub fn state(phone: &Phone) -> PageState {
        phone
            .with("the page couldn't be asked", |env, c| {
                let cls = class(env, c, PAGE)?;
                let s: JString = env
                    .call_static_method(&cls, "state", "()Ljava/lang/String;", &[])?
                    .l()?
                    .into();
                let out: String = env.get_string(&s)?.into();
                Ok(out)
            })
            .map(|s| PageState::from_answer(&s))
            .unwrap_or(PageState {
                finished: true,
                status: 200,
                failed: true,
                no_browser: false,
            })
    }

    /// Runs `script` on the page out of sight and waits up to `seconds` for its answer (Android's JSON for it; ""
    /// when there's none). Never on the main thread.
    pub fn run(phone: &Phone, script: &str, seconds: i32) -> String {
        phone
            .with("the page couldn't be read", |env, c| {
                let cls = class(env, c, PAGE)?;
                let js = env.new_string(script)?;
                let s = env
                    .call_static_method(
                        &cls,
                        "run",
                        "(Ljava/lang/String;I)Ljava/lang/String;",
                        &[JValue::Object(&js), JValue::Int(seconds)],
                    )?
                    .l()?;
                if s.is_null() {
                    return Ok(String::new());
                }
                let out: String = env.get_string(&JString::from(s))?.into();
                Ok(out)
            })
            .unwrap_or_default()
    }

    /// The phone's connection: (online, unmetered). Online: Android checked it reaches the internet; unmetered: Wi-Fi
    /// or another connection not charged by the amount. Both true when it can't be asked.
    pub fn network(phone: &Phone) -> (bool, bool) {
        let s = phone
            .with("the connection couldn't be asked", |env, c| {
                let cls = class(env, c, PAGE)?;
                let s: JString = env
                    .call_static_method(
                        &cls,
                        "network",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?
                    .into();
                let out: String = env.get_string(&s)?.into();
                Ok(out)
            })
            .unwrap_or_else(|_| "1|1".into());
        let mut p = s.split('|');
        (p.next() != Some("0"), p.next() != Some("0"))
    }

    /// Stops the page out of sight and blanks it, so its scripts don't keep running.
    pub fn blank(phone: &Phone) {
        let _ = phone.with("the page couldn't be stopped", |env, c| {
            let cls = class(env, c, PAGE)?;
            env.call_static_method(&cls, "blank", "()V", &[])?;
            Ok(())
        });
    }

    type Answer = Box<dyn FnOnce(Used) + Send>;
    static WAITING: Mutex<Vec<(i32, Answer)>> = Mutex::new(Vec::new());
    static NEXT: AtomicI32 = AtomicI32::new(1);

    /// Shows a page on screen; `then` gets the button's answer, or None when the person backed out. Needs the app
    /// open. `then` runs on Android's main thread: hand anything for the screen to the screen's own.
    pub fn show(
        phone: &Phone,
        s: &Screen,
        then: impl FnOnce(Used) + Send + 'static,
    ) -> Result<(), String> {
        let request = NEXT.fetch_add(1, Ordering::Relaxed);
        WAITING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((request, Box::new(then)));
        let out = phone.with_screen("the page couldn't be shown", |env, a| {
            let cls = class(env, a, "org.plentysoftware.shell.PlentyWebScreen")?;
            let i = env.new_object(
                "android/content/Intent",
                "(Landroid/content/Context;Ljava/lang/Class;)V",
                &[JValue::Object(a), JValue::Object(&cls)],
            )?;
            for (k, v) in [
                ("url", &s.url),
                ("site", &s.site),
                ("title", &s.title),
                ("button", &s.button),
                ("back", &s.back),
                ("elsewhere", &s.elsewhere),
                ("nobrowser", &s.no_browser),
                ("script", &s.script),
            ] {
                let (k, v) = (env.new_string(k)?, env.new_string(v)?);
                env.call_method(
                    &i,
                    "putExtra",
                    "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                    &[JValue::Object(&k), JValue::Object(&v)],
                )?;
            }
            for (k, v) in [
                ("request", request),
                ("bar", s.bar as i32),
                ("accent", s.accent as i32),
                ("onaccent", s.on_accent as i32),
                ("secure", i32::from(s.secure)),
            ] {
                let k = env.new_string(k)?;
                env.call_method(
                    &i,
                    "putExtra",
                    "(Ljava/lang/String;I)Landroid/content/Intent;",
                    &[JValue::Object(&k), JValue::Int(v)],
                )?;
            }
            env.call_method(
                a,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&i)],
            )?;
            Ok(())
        });
        if out.is_err() {
            WAITING
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|(r, _)| *r != request);
        }
        out
    }

    /// Called by `PlentyWebScreen` with the button's answer (null: the person backed out).
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyWebScreen.used"): only reads what JNI hands it.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyWebScreen_used<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        request: i32,
        answer: JString<'a>,
    ) {
        let answer: Used = if answer.is_null() {
            None
        } else {
            env.get_string(&answer).ok().map(Into::into)
        };
        let found = {
            let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
            w.iter()
                .position(|(r, _)| *r == request)
                .map(|i| w.remove(i).1)
        };
        if let Some(then) = found {
            then(answer);
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{blank, network, open, run, show, state};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn states_read_as_the_java_writes_them() {
        assert_eq!(
            PageState::from_answer("0|200|0|0"),
            PageState {
                finished: false,
                status: 200,
                failed: false,
                no_browser: false
            }
        );
        let gone = PageState::from_answer("1|0|1|1");
        assert!(gone.finished && gone.failed && gone.no_browser);
        assert_eq!(PageState::from_answer("").status, 200);
        assert_eq!(PageState::from_answer("1|x|0|0").status, 200);
    }
}
