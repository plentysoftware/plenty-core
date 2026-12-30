//! Notifications (docs/SHELL.md "Notify"): channels, showing one (a tap opens the app), taking it away, and whether
//! the person allows them. Android's own `Notification.Builder`, which R8 never renames, over JNI.

use jni::objects::{JClass, JObject, JString, JValue};
use jni::JNIEnv;

use crate::phone::{class, Phone};

pub use crate::conversation::{Line, Message, Person};

extern "Rust" {
    /// The app's answer to a button on one of its notifications: `action` is the button's id, `note` the
    /// notification's number.
    fn plenty_notification_action(action: &str, note: i32, phone: &Phone);
}

/// One notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// The app's own number for it: showing the same number again replaces it.
    pub id: i32,
    /// The channel it belongs to (made first with [`channel`]).
    pub channel: String,
    /// Its title.
    pub title: String,
    /// Its words (shown in full when opened out).
    pub text: String,
    /// Up to three buttons, each (its id, its words): a tap comes back to the app's `plenty_notification_action`.
    pub actions: Vec<(String, String)>,
}

fn manager<'a>(env: &mut JNIEnv<'a>, c: &JObject<'_>) -> jni::errors::Result<JObject<'a>> {
    let name = env.new_string("notification")?;
    env.call_method(
        c,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[JValue::Object(&name)],
    )?
    .l()
}

/// Makes (or renames) a channel, the group the person turns on and off in Android's settings. `loud` channels make a
/// sound and show at the top of the screen.
pub fn channel(phone: &Phone, id: &str, name: &str, loud: bool) -> Result<(), String> {
    phone.with("the notification channel couldn't be made", |env, c| {
        let nm = manager(env, c)?;
        let (i, n) = (env.new_string(id)?, env.new_string(name)?);
        // NotificationManager.IMPORTANCE_HIGH and IMPORTANCE_DEFAULT
        let importance = if loud { 4 } else { 3 };
        let ch = env.new_object(
            "android/app/NotificationChannel",
            "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
            &[
                JValue::Object(&i),
                JValue::Object(&n),
                JValue::Int(importance),
            ],
        )?;
        env.call_method(
            &nm,
            "createNotificationChannel",
            "(Landroid/app/NotificationChannel;)V",
            &[JValue::Object(&ch)],
        )?;
        Ok(())
    })
}

/// The small icon: the app's `plenty_notification` drawable, else its own icon, else Android's information icon.
fn icon(env: &mut JNIEnv<'_>, c: &JObject<'_>) -> jni::errors::Result<i32> {
    let res = env
        .call_method(c, "getResources", "()Landroid/content/res/Resources;", &[])?
        .l()?;
    let pkg = env
        .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?;
    let (n, t) = (
        env.new_string("plenty_notification")?,
        env.new_string("drawable")?,
    );
    let own = env
        .call_method(
            &res,
            "getIdentifier",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
            &[JValue::Object(&n), JValue::Object(&t), JValue::Object(&pkg)],
        )?
        .i()?;
    if own != 0 {
        return Ok(own);
    }
    let info = env
        .call_method(
            c,
            "getApplicationInfo",
            "()Landroid/content/pm/ApplicationInfo;",
            &[],
        )?
        .l()?;
    let app = env.get_field(&info, "icon", "I")?.i()?;
    if app != 0 {
        return Ok(app);
    }
    env.get_static_field("android/R$drawable", "ic_dialog_info", "I")?
        .i()
}

/// A notification with more to it than a [`Note`] (Plenty Clock's timers, stopwatch and "Are you awake?"): it can stay
/// until taken away, count down or up by itself, open the app at a place, go by itself after a while, fill the screen
/// (a full-screen notification, for something that can't wait), and stay quiet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notice {
    /// The app's own number for it: showing the same number again replaces it.
    pub id: i32,
    /// Its channel.
    pub channel: String,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// Up to three buttons, each (its id, its words), coming back to the app's `plenty_notification_action`.
    pub actions: Vec<(String, String)>,
    /// It stays until the app takes it away (a timer running); else a tap takes it away.
    pub ongoing: bool,
    /// A clock in it that keeps time by itself: (the moment, in ms since 1970, counting down to it if `true`, else
    /// up from it).
    pub clock: Option<(i64, bool)>,
    /// The place in the app a tap opens (`plenty_open`, as a widget's): empty for the app as it was.
    pub open: String,
    /// It goes by itself after this many ms (0: it stays).
    pub timeout_ms: i64,
    /// It fills the screen, over the lock screen too, opening the app at `open` (a full-screen notification).
    pub full_screen: bool,
    /// No sound or buzz, even on a channel that has them.
    pub silent: bool,
    /// Every button asks for the phone's own unlock before it does anything (Plenty Core 0.35.2; "I'm OK", X13:
    /// never answered from over the lock screen, and never in the way of unlocking). On Android 12 and later Android
    /// asks for the unlock, then the button comes back to the app as usual; before that, each button opens the app
    /// at `open` instead, which Android only does once the phone is unlocked. Say so in the words ("You'll unlock
    /// your phone first").
    pub unlock_first: bool,
}

impl From<&Note> for Notice {
    fn from(n: &Note) -> Notice {
        Notice {
            id: n.id,
            channel: n.channel.clone(),
            title: n.title.clone(),
            text: n.text.clone(),
            actions: n.actions.clone(),
            ..Notice::default()
        }
    }
}

/// Shows a notification; tapping it opens the app.
pub fn show(phone: &Phone, note: &Note) -> Result<(), String> {
    show_notice(phone, &Notice::from(note))
}

/// An intent that opens the app at `place` (read with `widget::opened_at`), told apart by `tag` so Android keeps each
/// button's own.
fn open_intent<'a>(
    env: &mut JNIEnv<'a>,
    c: &JObject<'_>,
    place: Option<&str>,
    tag: &str,
) -> jni::errors::Result<JObject<'a>> {
    let pm = env
        .call_method(
            c,
            "getPackageManager",
            "()Landroid/content/pm/PackageManager;",
            &[],
        )?
        .l()?;
    let pkg = env
        .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?;
    let launch = env
        .call_method(
            &pm,
            "getLaunchIntentForPackage",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&pkg)],
        )?
        .l()?;
    if launch.is_null() {
        return Ok(launch);
    }
    if let Some(place) = place {
        let (k, v) = (
            env.new_string(crate::widget::OPEN_EXTRA)?,
            env.new_string(place)?,
        );
        env.call_method(
            &launch,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Object(&v)],
        )?;
        // a fresh screen, so the app reads where to open (Intent.FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_CLEAR_TASK)
        env.call_method(
            &launch,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(0x1000_0000 | 0x0000_8000)],
        )?;
        let u = env.new_string(format!("plenty-open://note/{tag}"))?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&u)],
            )?
            .l()?;
        env.call_method(
            &launch,
            "setData",
            "(Landroid/net/Uri;)Landroid/content/Intent;",
            &[JValue::Object(&uri)],
        )?;
    }
    Ok(launch)
}

/// Shows a notification whose tap opens the app at `tap` (a tab and a place, as the app names them; None: the app
/// as it was), with its `note.actions` buttons coming back to Rust and then `opens`, buttons that open the app at a
/// place straight away ((words, place): Weather's Read the warning and Open radar). Three buttons at most in all.
/// Android doesn't let a button's broadcast open a screen, so these open it directly (Plenty Core branch
/// `weather-core`).
pub fn show_at(
    phone: &Phone,
    note: &Note,
    tap: Option<&str>,
    opens: &[(&str, &str)],
) -> Result<(), String> {
    let mut notice = Notice::from(note);
    notice.open = tap.unwrap_or_default().to_string();
    show_with(phone, &notice, opens, true, None, None, None)
}

/// Shows a [`Notice`].
pub fn show_notice(phone: &Phone, note: &Notice) -> Result<(), String> {
    show_with(phone, note, &[], false, None, None, None)
}

/// A Reply button on a notification: the words typed (or a choice tapped) right in the notification, without
/// opening the app (Android's `RemoteInput`), as Plenty Talk 0.20.4's texts had.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reply {
    /// The button's id: what's typed comes back to the app's `plenty_notification_action` as `<id>\n<the words>`.
    pub id: String,
    /// The button's words, and the hint in the box ("Reply").
    pub label: String,
    /// Ready answers offered as one tap each (a person's quick replies); Android shows up to five.
    pub choices: Vec<String>,
}

/// The key the typed words are kept under in the button's intent (read by the shell's `PlentyNotice`).
pub const REPLY_KEY: &str = "plenty_reply";

/// Shows a [`Notice`] whose first button is a [`Reply`] (up to two of `note.actions` after it). After the reply
/// comes back, the app shows the notification again or takes it away (Android shows a spinner until then).
pub fn show_with_reply(phone: &Phone, note: &Notice, reply: &Reply) -> Result<(), String> {
    show_with(phone, note, &[], false, None, Some(reply), None)
}

/// Shows a [`Notice`] with a progress bar, `done` of `total` (Plenty Music's downloads: "Downloading 12 of 40").
/// `total` 0 shows a bar that only moves (how much is left isn't known).
pub fn show_progress(phone: &Phone, note: &Notice, done: i32, total: i32) -> Result<(), String> {
    show_with(
        phone,
        note,
        &[],
        false,
        Some((done.max(0), total.max(0))),
        None,
        None,
    )
}

/// Shows a [`Notice`] with `opens` buttons (see [`show_at`]); with `fresh`, a tap at a place opens the app afresh
/// there (Weather's way), else at its place in the screen it was on (Clock's and To Do's way).
fn show_with(
    phone: &Phone,
    note: &Notice,
    opens: &[(&str, &str)],
    fresh: bool,
    progress: Option<(i32, i32)>,
    reply: Option<&Reply>,
    message: Option<&Message>,
) -> Result<(), String> {
    let sdk = crate::phone::sdk(phone);
    phone.with("the notification couldn't be shown", |env, c| {
        let nm = manager(env, c)?;
        let ch = env.new_string(&note.channel)?;
        let b = env.new_object("android/app/Notification$Builder", "(Landroid/content/Context;Ljava/lang/String;)V", &[JValue::Object(c), JValue::Object(&ch)])?;
        let small = icon(env, c)?;
        let ret = "Landroid/app/Notification$Builder;";
        env.call_method(&b, "setSmallIcon", format!("(I){ret}"), &[JValue::Int(small)])?;
        // private notifications: the app's plain words instead (crate::lockscreen)
        let (title, text, private) = crate::lockscreen::shown(&note.channel, &note.title, &note.text);
        let (title, text) = (env.new_string(&title)?, env.new_string(&text)?);
        if private {
            // Notification.VISIBILITY_PRIVATE, so the lock screen follows the person's own setting too
            env.call_method(&b, "setVisibility", format!("(I){ret}"), &[JValue::Int(0)])?;
        }
        // the lock screen (crate::lockscreen::LockScreen): the app's plain words when it's locked, or nothing
        match crate::lockscreen::lock_screen() {
            crate::lockscreen::LockScreen::Words(lt, lx) if !private => {
                let pb = env.new_object("android/app/Notification$Builder", "(Landroid/content/Context;Ljava/lang/String;)V", &[JValue::Object(c), JValue::Object(&ch)])?;
                env.call_method(&pb, "setSmallIcon", format!("(I){ret}"), &[JValue::Int(small)])?;
                let (lt, lx) = (env.new_string(&lt)?, env.new_string(&lx)?);
                env.call_method(&pb, "setContentTitle", format!("(Ljava/lang/CharSequence;){ret}"), &[JValue::Object(&lt)])?;
                env.call_method(&pb, "setContentText", format!("(Ljava/lang/CharSequence;){ret}"), &[JValue::Object(&lx)])?;
                let public = env.call_method(&pb, "build", "()Landroid/app/Notification;", &[])?.l()?;
                // Notification.VISIBILITY_PRIVATE, with these words shown instead when locked
                env.call_method(&b, "setVisibility", format!("(I){ret}"), &[JValue::Int(0)])?;
                env.call_method(&b, "setPublicVersion", format!("(Landroid/app/Notification;){ret}"), &[JValue::Object(&public)])?;
            }
            // Notification.VISIBILITY_SECRET: not on the lock screen at all
            crate::lockscreen::LockScreen::Nothing => {
                env.call_method(&b, "setVisibility", format!("(I){ret}"), &[JValue::Int(-1)])?;
            }
            _ => {}
        }
        env.call_method(&b, "setContentTitle", format!("(Ljava/lang/CharSequence;){ret}"), &[JValue::Object(&title)])?;
        env.call_method(&b, "setContentText", format!("(Ljava/lang/CharSequence;){ret}"), &[JValue::Object(&text)])?;
        if let Some(m) = message {
            // a message (Plenty Core 0.34.5): MessagingStyle, CATEGORY_MESSAGE and the sender as a Person, so Do Not
            // Disturb's "messages from contacts / starred contacts" and Android's conversations know it; private
            // notifications show only the plain words, the sender's address kept for Do Not Disturb
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX)).unwrap_or(0);
            let (pt, px, _) = crate::lockscreen::shown(&note.channel, &note.title, &note.text);
            let shown = if private { m.private(&pt, &px, now) } else { m.clone() };
            message_style(env, c, &b, note.id, &shown.to_json(&note.text, now, &note.open))?;
        } else {
            let style = env.new_object("android/app/Notification$BigTextStyle", "()V", &[])?;
            env.call_method(&style, "bigText", "(Ljava/lang/CharSequence;)Landroid/app/Notification$BigTextStyle;", &[JValue::Object(&text)])?;
            env.call_method(&b, "setStyle", format!("(Landroid/app/Notification$Style;){ret}"), &[JValue::Object(&style)])?;
        }
        env.call_method(&b, "setAutoCancel", format!("(Z){ret}"), &[JValue::Bool(u8::from(!note.ongoing))])?;
        if note.ongoing {
            env.call_method(&b, "setOngoing", format!("(Z){ret}"), &[JValue::Bool(1)])?;
        }
        if note.silent {
            // quiet: it alerts once at most, and its channel is a low one (Notification.Builder has no public
            // setSilent: calling it failed the whole notice on Android 16)
            env.call_method(&b, "setOnlyAlertOnce", format!("(Z){ret}"), &[JValue::Bool(1)])?;
        }
        if let Some((at, down)) = note.clock {
            env.call_method(&b, "setWhen", format!("(J){ret}"), &[JValue::Long(at)])?;
            env.call_method(&b, "setShowWhen", format!("(Z){ret}"), &[JValue::Bool(1)])?;
            env.call_method(&b, "setUsesChronometer", format!("(Z){ret}"), &[JValue::Bool(1)])?;
            if down && sdk >= 24 {
                env.call_method(&b, "setChronometerCountDown", format!("(Z){ret}"), &[JValue::Bool(1)])?;
            }
        }
        if let Some((done, total)) = progress {
            env.call_method(&b, "setProgress", format!("(IIZ){ret}"), &[JValue::Int(total), JValue::Int(done.min(total)), JValue::Bool(u8::from(total == 0))])?;
        }
        if note.timeout_ms > 0 {
            env.call_method(&b, "setTimeoutAfter", format!("(J){ret}"), &[JValue::Long(note.timeout_ms)])?;
        }
        // a tap opens the app (at its place)
        let launch = if fresh {
            let place = (!note.open.is_empty()).then_some(note.open.as_str());
            open_intent(env, c, place, &format!("{}/tap", note.id))?
        } else {
            let pm = env.call_method(c, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
            let pkg = env.call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
            env.call_method(&pm, "getLaunchIntentForPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&pkg)])?.l()?
        };
        if !launch.is_null() {
            if !fresh && !note.open.is_empty() {
                let (k, v) = (env.new_string(crate::widget::OPEN_EXTRA)?, env.new_string(&note.open)?);
                env.call_method(&launch, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&k), JValue::Object(&v)])?;
                // FLAG_ACTIVITY_NEW_TASK
                env.call_method(&launch, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?;
            }
            // PendingIntent.FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT
            let flags = 0x0400_0000 | 0x0800_0000;
            let pi = env
                .call_static_method("android/app/PendingIntent", "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[JValue::Object(c), JValue::Int(note.id), JValue::Object(&launch), JValue::Int(flags)])?
                .l()?;
            env.call_method(&b, "setContentIntent", format!("(Landroid/app/PendingIntent;){ret}"), &[JValue::Object(&pi)])?;
            if note.full_screen {
                env.call_method(&b, "setFullScreenIntent", format!("(Landroid/app/PendingIntent;Z){ret}"), &[JValue::Object(&pi), JValue::Bool(1)])?;
                let cat = env.new_string("alarm")?;
                env.call_method(&b, "setCategory", format!("(Ljava/lang/String;){ret}"), &[JValue::Object(&cat)])?;
                // Notification.VISIBILITY_PUBLIC
                env.call_method(&b, "setVisibility", format!("(I){ret}"), &[JValue::Int(1)])?;
            }
        }

        // a Reply button first: the words typed come back through the shell's PlentyNotice with the button's id
        if let Some(r) = reply {
            let receiver = class(env, c, "org.plentysoftware.shell.PlentyNotice")?;
            let intent = env.new_object("android/content/Intent", "(Landroid/content/Context;Ljava/lang/Class;)V", &[JValue::Object(c), JValue::Object(&receiver)])?;
            let tag = env.new_string(format!("org.plentysoftware.shell.NOTICE.{}.{}", note.id, r.id))?;
            env.call_method(&intent, "setAction", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&tag)])?;
            let (k, v) = (env.new_string("action")?, env.new_string(&r.id)?);
            env.call_method(&intent, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&k), JValue::Object(&v)])?;
            let k = env.new_string("note")?;
            env.call_method(&intent, "putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;", &[JValue::Object(&k), JValue::Int(note.id)])?;
            // the typed words go into the intent, so it must stay changeable: PendingIntent.FLAG_MUTABLE (Android 12
            // and later) | FLAG_UPDATE_CURRENT
            let flags = if sdk >= 31 { 0x0200_0000 | 0x0800_0000 } else { 0x0800_0000 };
            let request = note.id.wrapping_mul(8).wrapping_add(7);
            let pi = env
                .call_static_method("android/app/PendingIntent", "getBroadcast", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[JValue::Object(c), JValue::Int(request), JValue::Object(&intent), JValue::Int(flags)])?
                .l()?;
            let key = env.new_string(REPLY_KEY)?;
            let rb = env.new_object("android/app/RemoteInput$Builder", "(Ljava/lang/String;)V", &[JValue::Object(&key)])?;
            let label = env.new_string(&r.label)?;
            env.call_method(&rb, "setLabel", "(Ljava/lang/CharSequence;)Landroid/app/RemoteInput$Builder;", &[JValue::Object(&label)])?;
            let choices: Vec<&String> = r.choices.iter().filter(|x| !x.trim().is_empty()).take(5).collect();
            if !choices.is_empty() {
                let arr = env.new_object_array(choices.len() as i32, "java/lang/CharSequence", JObject::null())?;
                for (n, words) in (0..).zip(choices) {
                    let s = env.new_string(words)?;
                    env.set_object_array_element(&arr, n, &s)?;
                }
                env.call_method(&rb, "setChoices", "([Ljava/lang/CharSequence;)Landroid/app/RemoteInput$Builder;", &[JValue::Object(&arr)])?;
            }
            let input = env.call_method(&rb, "build", "()Landroid/app/RemoteInput;", &[])?.l()?;
            let icon = env.call_static_method("android/graphics/drawable/Icon", "createWithResource", "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;", &[JValue::Object(c), JValue::Int(small)])?.l()?;
            let ab = env.new_object("android/app/Notification$Action$Builder", "(Landroid/graphics/drawable/Icon;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V", &[JValue::Object(&icon), JValue::Object(&label), JValue::Object(&pi)])?;
            env.call_method(&ab, "addRemoteInput", "(Landroid/app/RemoteInput;)Landroid/app/Notification$Action$Builder;", &[JValue::Object(&input)])?;
            let action = env.call_method(&ab, "build", "()Landroid/app/Notification$Action;", &[])?.l()?;
            env.call_method(&b, "addAction", format!("(Landroid/app/Notification$Action;){ret}"), &[JValue::Object(&action)])?;
        }
        // the buttons: each a broadcast to the shell's PlentyNotice, told apart by its action string
        let buttons = 3 - usize::from(reply.is_some());
        for (i, (id, words)) in (0..).zip(note.actions.iter().take(buttons)) {
            if note.unlock_first && sdk < 31 {
                // Android 11 and earlier can't ask for the unlock on a button: it opens the app at its place, which
                // Android only shows once the phone is unlocked
                let place = (!note.open.is_empty()).then_some(note.open.as_str());
                let intent = open_intent(env, c, place, &format!("{}/u{i}", note.id))?;
                if intent.is_null() {
                    continue;
                }
                // PendingIntent.FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT
                let flags = 0x0400_0000 | 0x0800_0000;
                let request = note.id.wrapping_mul(8).wrapping_add(i);
                let pi = env
                    .call_static_method("android/app/PendingIntent", "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[JValue::Object(c), JValue::Int(request), JValue::Object(&intent), JValue::Int(flags)])?
                    .l()?;
                let label = env.new_string(words)?;
                let icon = env.call_static_method("android/graphics/drawable/Icon", "createWithResource", "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;", &[JValue::Object(c), JValue::Int(small)])?.l()?;
                let ab = env.new_object("android/app/Notification$Action$Builder", "(Landroid/graphics/drawable/Icon;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V", &[JValue::Object(&icon), JValue::Object(&label), JValue::Object(&pi)])?;
                let action = env.call_method(&ab, "build", "()Landroid/app/Notification$Action;", &[])?.l()?;
                env.call_method(&b, "addAction", format!("(Landroid/app/Notification$Action;){ret}"), &[JValue::Object(&action)])?;
                continue;
            }
            let receiver = class(env, c, "org.plentysoftware.shell.PlentyNotice")?;
            let intent = env.new_object("android/content/Intent", "(Landroid/content/Context;Ljava/lang/Class;)V", &[JValue::Object(c), JValue::Object(&receiver)])?;
            let tag = env.new_string(format!("org.plentysoftware.shell.NOTICE.{}.{id}", note.id))?;
            env.call_method(&intent, "setAction", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&tag)])?;
            let (k, v) = (env.new_string("action")?, env.new_string(id)?);
            env.call_method(&intent, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&k), JValue::Object(&v)])?;
            let k = env.new_string("note")?;
            env.call_method(&intent, "putExtra", "(Ljava/lang/String;I)Landroid/content/Intent;", &[JValue::Object(&k), JValue::Int(note.id)])?;
            // PendingIntent.FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT
            let flags = 0x0400_0000 | 0x0800_0000;
            let request = note.id.wrapping_mul(8).wrapping_add(i);
            let pi = env
                .call_static_method("android/app/PendingIntent", "getBroadcast", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[JValue::Object(c), JValue::Int(request), JValue::Object(&intent), JValue::Int(flags)])?
                .l()?;
            let label = env.new_string(words)?;
            let icon = env.call_static_method("android/graphics/drawable/Icon", "createWithResource", "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;", &[JValue::Object(c), JValue::Int(small)])?.l()?;
            let ab = env.new_object("android/app/Notification$Action$Builder", "(Landroid/graphics/drawable/Icon;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V", &[JValue::Object(&icon), JValue::Object(&label), JValue::Object(&pi)])?;
            if note.unlock_first {
                // Android 12 and later: the phone's unlock is asked for before the button does anything
                env.call_method(&ab, "setAuthenticationRequired", "(Z)Landroid/app/Notification$Action$Builder;", &[JValue::Bool(1)])?;
            }
            let action = env.call_method(&ab, "build", "()Landroid/app/Notification$Action;", &[])?.l()?;
            env.call_method(&b, "addAction", format!("(Landroid/app/Notification$Action;){ret}"), &[JValue::Object(&action)])?;
        }
        // the buttons that open the app at a place
        let room = buttons.saturating_sub(note.actions.len().min(buttons));
        for (i, (words, place)) in (3..).zip(opens.iter().take(room)) {
            let intent = open_intent(env, c, Some(place), &format!("{}/{i}", note.id))?;
            if intent.is_null() {
                continue;
            }
            // PendingIntent.FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT
            let flags = 0x0400_0000 | 0x0800_0000;
            let request = note.id.wrapping_mul(8).wrapping_add(i);
            let pi = env
                .call_static_method("android/app/PendingIntent", "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[JValue::Object(c), JValue::Int(request), JValue::Object(&intent), JValue::Int(flags)])?
                .l()?;
            let label = env.new_string(words)?;
            let icon = env.call_static_method("android/graphics/drawable/Icon", "createWithResource", "(Landroid/content/Context;I)Landroid/graphics/drawable/Icon;", &[JValue::Object(c), JValue::Int(small)])?.l()?;
            let ab = env.new_object("android/app/Notification$Action$Builder", "(Landroid/graphics/drawable/Icon;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V", &[JValue::Object(&icon), JValue::Object(&label), JValue::Object(&pi)])?;
            let action = env.call_method(&ab, "build", "()Landroid/app/Notification$Action;", &[])?.l()?;
            env.call_method(&b, "addAction", format!("(Landroid/app/Notification$Action;){ret}"), &[JValue::Object(&action)])?;
        }
        let n = env.call_method(&b, "build", "()Landroid/app/Notification;", &[])?.l()?;
        env.call_method(&nm, "notify", "(ILandroid/app/Notification;)V", &[JValue::Int(note.id), JValue::Object(&n)])?;
        Ok(())
    })
}

/// Shows a [`Notice`] as a message (Plenty Core 0.34.5): Android's `MessagingStyle` with `message`'s lines,
/// `CATEGORY_MESSAGE`, the sender as a `Person` (the contact's lookup address, else `tel:` and the number, and
/// whether they're starred), everyone in it added to the notice, and the conversation's shortcut id. Do Not Disturb
/// and Bedtime's "messages from contacts" and "from starred contacts" then match the sender, and Android 11 and
/// later show it with the conversations. With `reply`, the Reply button comes first, as [`show_with_reply`]'s (up to
/// two of `note.actions` after it). Private notifications ([`crate::lockscreen`]) show only the app's plain words.
/// An app chooses this per notice; [`show_notice`] and [`show_with_reply`] stay as they were. Give each thread its
/// own `note.id` and [`Message::shortcut`]; with [`Message::keep_earlier`] a second text adds to the notice. A
/// sender whose address has letters gets no Reply ([`Message::can_reply`]).
///
/// If Android refuses the message style (an older phone missing part of it), the notice is shown the usual way
/// instead, so a text never goes without one.
pub fn show_message(
    phone: &Phone,
    note: &Notice,
    message: &Message,
    reply: Option<&Reply>,
) -> Result<(), String> {
    // no Reply for a sender whose address has letters: it can't take one
    let reply = reply.filter(|_| message.can_reply());
    show_with(phone, note, &[], false, None, reply, Some(message))
        .or_else(|e| show_with(phone, note, &[], false, None, reply, None).map_err(|_| e))
}

/// The message style on `b` for notice `id` (see [`show_message`]), through the shell's `PlentyMessages.style`.
fn message_style(
    env: &mut JNIEnv<'_>,
    c: &JObject<'_>,
    b: &JObject<'_>,
    id: i32,
    json: &str,
) -> jni::errors::Result<()> {
    let cls = class(env, c, "org.plentysoftware.shell.PlentyMessages")?;
    let j = env.new_string(json)?;
    let sig = "(Landroid/content/Context;Landroid/app/Notification$Builder;ILjava/lang/String;)V";
    let args = [
        JValue::Object(c),
        JValue::Object(b),
        JValue::Int(id),
        JValue::Object(&j),
    ];
    env.call_static_method(&cls, "style", sig, &args)?;
    Ok(())
}

/// Takes a notification away.
pub fn cancel(phone: &Phone, id: i32) -> Result<(), String> {
    phone.with("the notification couldn't be taken away", |env, c| {
        let nm = manager(env, c)?;
        env.call_method(&nm, "cancel", "(I)V", &[JValue::Int(id)])?;
        Ok(())
    })
}

/// Whether the person allows this app's notifications (from Android 13 a permission; before, Android's switch).
pub fn allowed(phone: &Phone) -> bool {
    phone
        .with("notifications couldn't be checked", |env, c| {
            let nm = manager(env, c)?;
            env.call_method(&nm, "areNotificationsEnabled", "()Z", &[])?
                .z()
        })
        .unwrap_or(false)
}

/// How much a channel interrupts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Importance {
    /// Only in the list, no icon in the status bar.
    Min,
    /// In the status bar, no sound.
    Low,
    /// A sound (if the channel has one).
    Default,
    /// A sound and at the top of the screen (ringing alarms: with a full-screen notification, over the lock screen).
    High,
}

impl Importance {
    /// Android's number (`NotificationManager.IMPORTANCE_MIN` and the others).
    pub fn android(self) -> i32 {
        match self {
            Importance::Min => 1,
            Importance::Low => 2,
            Importance::Default => 3,
            Importance::High => 4,
        }
    }
}

/// A notification channel, made with [`make_channel`]. Keep a rewritten app's channel ids (Clock: `ringing`,
/// `timers`, `upcoming`, `bedtime`, `missed`, `intervals`, `readout`), so the choices people made in Android's
/// settings carry across. Android keeps a channel's sound, vibration and importance as first made: later changes
/// only rename it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// Its id.
    pub id: String,
    /// Its name in Android's settings.
    pub name: String,
    /// How much it interrupts.
    pub importance: Importance,
    /// Android's own notification sound (off for ringing, which plays its own on the alarm stream).
    pub sound: bool,
    /// Android's own vibration (off for ringing, which vibrates its own pattern).
    pub vibrate: bool,
    /// Asks to come through Do Not Disturb (Android lets the person decide).
    pub bypass_dnd: bool,
    /// Shows in full on the lock screen.
    pub public: bool,
    /// A dot on the app's icon.
    pub badge: bool,
}

impl Channel {
    /// A channel with Android's usual sound and vibration, private on the lock screen, with a dot.
    pub fn new(id: &str, name: &str, importance: Importance) -> Channel {
        Channel {
            id: id.into(),
            name: name.into(),
            importance,
            sound: true,
            vibrate: true,
            bypass_dnd: false,
            public: false,
            badge: true,
        }
    }

    /// The ringing channel as the Kotlin Clock made it: high, silent and still (the ringing service plays and
    /// vibrates itself), through Do Not Disturb, shown in full on the lock screen.
    pub fn ringing(id: &str, name: &str) -> Channel {
        Channel {
            sound: false,
            vibrate: false,
            bypass_dnd: true,
            public: true,
            badge: false,
            ..Channel::new(id, name, Importance::High)
        }
    }
}

/// Makes (or renames) a channel with all its settings.
pub fn make_channel(phone: &Phone, ch: &Channel) -> Result<(), String> {
    make_channel_sounding(phone, ch, None)
}

/// Makes a channel that plays its own sound (Talk's sound for a person or a contact group, as 0.20.4 made one channel
/// per sound): `sound` is the sound's address, "" for a silent channel. Android keeps a channel's sound as first
/// made, so a new sound needs a new channel id.
pub fn make_channel_with_sound(phone: &Phone, ch: &Channel, sound: &str) -> Result<(), String> {
    make_channel_sounding(phone, ch, Some(sound))
}

fn make_channel_sounding(phone: &Phone, ch: &Channel, own: Option<&str>) -> Result<(), String> {
    phone.with("the notification channel couldn't be made", |env, c| {
        let nm = manager(env, c)?;
        let (i, n) = (env.new_string(&ch.id)?, env.new_string(&ch.name)?);
        let nc = env.new_object(
            "android/app/NotificationChannel",
            "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
            &[
                JValue::Object(&i),
                JValue::Object(&n),
                JValue::Int(ch.importance.android()),
            ],
        )?;
        if let Some(address) = own.filter(|a| !a.is_empty() && ch.sound) {
            let u = env.new_string(address)?;
            let uri = env
                .call_static_method(
                    "android/net/Uri",
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&u)],
                )?
                .l()?;
            let b = env.new_object("android/media/AudioAttributes$Builder", "()V", &[])?;
            // AudioAttributes.USAGE_NOTIFICATION and CONTENT_TYPE_SONIFICATION
            let b = env
                .call_method(
                    &b,
                    "setUsage",
                    "(I)Landroid/media/AudioAttributes$Builder;",
                    &[JValue::Int(5)],
                )?
                .l()?;
            let b = env
                .call_method(
                    &b,
                    "setContentType",
                    "(I)Landroid/media/AudioAttributes$Builder;",
                    &[JValue::Int(4)],
                )?
                .l()?;
            let attrs = env
                .call_method(&b, "build", "()Landroid/media/AudioAttributes;", &[])?
                .l()?;
            env.call_method(
                &nc,
                "setSound",
                "(Landroid/net/Uri;Landroid/media/AudioAttributes;)V",
                &[JValue::Object(&uri), JValue::Object(&attrs)],
            )?;
        } else if !ch.sound || own == Some("") {
            env.call_method(
                &nc,
                "setSound",
                "(Landroid/net/Uri;Landroid/media/AudioAttributes;)V",
                &[
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                ],
            )?;
        }
        env.call_method(
            &nc,
            "enableVibration",
            "(Z)V",
            &[JValue::Bool(u8::from(ch.vibrate))],
        )?;
        env.call_method(
            &nc,
            "setBypassDnd",
            "(Z)V",
            &[JValue::Bool(u8::from(ch.bypass_dnd))],
        )?;
        env.call_method(
            &nc,
            "setShowBadge",
            "(Z)V",
            &[JValue::Bool(u8::from(ch.badge))],
        )?;
        // Notification.VISIBILITY_PUBLIC and VISIBILITY_PRIVATE
        let vis = i32::from(ch.public);
        env.call_method(&nc, "setLockscreenVisibility", "(I)V", &[JValue::Int(vis)])?;
        env.call_method(
            &nm,
            "createNotificationChannel",
            "(Landroid/app/NotificationChannel;)V",
            &[JValue::Object(&nc)],
        )?;
        Ok(())
    })
}

/// Whether the person has blocked this channel in Android's settings, or its group, or all the app's notifications
/// (for Clock's warning card). A channel not made yet isn't blocked.
pub fn channel_blocked(phone: &Phone, id: &str) -> bool {
    if !allowed(phone) {
        return true;
    }
    phone
        .with("the notification channel couldn't be checked", |env, c| {
            let nm = manager(env, c)?;
            let i = env.new_string(id)?;
            let ch = env
                .call_method(
                    &nm,
                    "getNotificationChannel",
                    "(Ljava/lang/String;)Landroid/app/NotificationChannel;",
                    &[JValue::Object(&i)],
                )?
                .l()?;
            if ch.is_null() {
                return Ok(false);
            }
            // NotificationManager.IMPORTANCE_NONE
            if env.call_method(&ch, "getImportance", "()I", &[])?.i()? == 0 {
                return Ok(true);
            }
            let group = env
                .call_method(&ch, "getGroup", "()Ljava/lang/String;", &[])?
                .l()?;
            if group.is_null() {
                return Ok(false);
            }
            let g = env
                .call_method(
                    &nm,
                    "getNotificationChannelGroup",
                    "(Ljava/lang/String;)Landroid/app/NotificationChannelGroup;",
                    &[JValue::Object(&group)],
                )?
                .l()?;
            if g.is_null() {
                return Ok(false);
            }
            env.call_method(&g, "isBlocked", "()Z", &[])?.z()
        })
        .unwrap_or(false)
}

/// The alarm volume: (now, most), in the phone's volume steps (`AudioManager` on the alarm stream). 0 means alarms
/// would ring silently (Clock's warning card).
pub fn alarm_volume(phone: &Phone) -> (i32, i32) {
    phone
        .with("the alarm volume couldn't be read", |env, c| {
            let name = env.new_string("audio")?;
            let am = env
                .call_method(
                    c,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            // AudioManager.STREAM_ALARM
            let now = env
                .call_method(&am, "getStreamVolume", "(I)I", &[JValue::Int(4)])?
                .i()?;
            let most = env
                .call_method(&am, "getStreamMaxVolume", "(I)I", &[JValue::Int(4)])?
                .i()?;
            Ok((now, most))
        })
        .unwrap_or((0, 0))
}

/// Turns the alarm volume one step up or down, showing Android's volume bar (what the volume keys do while an alarm
/// rings and the app's Volume buttons setting is "Change the volume").
pub fn step_alarm_volume(phone: &Phone, up: bool) {
    let _ = phone.with("the alarm volume couldn't be changed", |env, c| {
        let name = env.new_string("audio")?;
        let am = env
            .call_method(
                c,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        // AudioManager.STREAM_ALARM, ADJUST_RAISE (1) or ADJUST_LOWER (-1), FLAG_SHOW_UI (1)
        env.call_method(
            &am,
            "adjustStreamVolume",
            "(III)V",
            &[
                JValue::Int(4),
                JValue::Int(if up { 1 } else { -1 }),
                JValue::Int(1),
            ],
        )?;
        Ok(())
    });
}

/// Whether battery saving may hold the app back (it isn't on Android's "unrestricted" list).
pub fn battery_restricted(phone: &Phone) -> bool {
    phone
        .with("battery saving couldn't be checked", |env, c| {
            let name = env.new_string("power")?;
            let pm = env
                .call_method(
                    c,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let pkg = env
                .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
                .l()?;
            Ok(!env
                .call_method(
                    &pm,
                    "isIgnoringBatteryOptimizations",
                    "(Ljava/lang/String;)Z",
                    &[JValue::Object(&pkg)],
                )?
                .z()?)
        })
        .unwrap_or(false)
}

/// Asks Android to let the app run unrestricted by battery saving (its own question, when the app declares
/// `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`; else Android's battery list). Needs the app open.
pub fn open_battery_page(phone: &Phone) -> Result<(), String> {
    crate::files::open_system(phone, "battery")
}

/// Opens Android's settings for one of the app's channels. Needs the app open.
pub fn open_channel_page(phone: &Phone, id: &str) -> Result<(), String> {
    crate::files::open_system(phone, &format!("channel:{id}"))
}

/// Called by `PlentyNotice` when a button is tapped: hands it to the app.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyNotice.action"): only reads what JNI hands it, and
// calls the app's handler, which its generated stub defines with exactly this signature.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyNotice_action<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    context: JObject<'a>,
    action: JString<'a>,
    note: i32,
) {
    if action.is_null() {
        return;
    }
    let Ok(action) = env.get_string(&action).map(String::from) else {
        return;
    };
    let Ok(phone) = Phone::from_context(&mut env, &context) else {
        return;
    };
    // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
    unsafe { plenty_notification_action(&action, note, &phone) };
}

/// Whether the app may sound through Do Not Disturb (Android's "Do Not Disturb access",
/// `NotificationManager.isNotificationPolicyAccessGranted`). A channel made with `bypass_dnd` only sounds through it
/// with this. The app declares `ACCESS_NOTIFICATION_POLICY` (docs/SHELL.md); the person turns it on in
/// [`open_policy_page`] (Plenty Core branch `weather-core`, for Weather's emergency warnings).
pub fn policy_access(phone: &Phone) -> bool {
    phone
        .with("Do Not Disturb access couldn't be checked", |env, c| {
            let nm = manager(env, c)?;
            env.call_method(&nm, "isNotificationPolicyAccessGranted", "()Z", &[])?
                .z()
        })
        .unwrap_or(false)
}

/// Opens Android's list of apps that may sound through Do Not Disturb.
pub fn open_policy_page(phone: &Phone) -> Result<(), String> {
    crate::files::open_system(phone, "notification_policy")
}

/// A channel that may sound through Do Not Disturb (Weather's emergency warnings): high, with sound and the
/// status bar's pop-up, `bypass_dnd` on. It only sounds through once [`policy_access`] is given.
pub fn through_dnd(id: &str, name: &str) -> Channel {
    Channel {
        bypass_dnd: true,
        ..Channel::new(id, name, Importance::High)
    }
}
