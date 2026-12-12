//! Notifications (docs/SHELL.md "Notify"): channels, showing one (a tap opens the app), taking it away, and whether
//! the person allows them. Android's own `Notification.Builder`, which R8 never renames, over JNI.

use jni::objects::{JClass, JObject, JString, JValue};
use jni::JNIEnv;

use crate::phone::{class, Phone};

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

/// Shows a notification; tapping it opens the app.
pub fn show(phone: &Phone, note: &Note) -> Result<(), String> {
    phone.with("the notification couldn't be shown", |env, c| {
        let nm = manager(env, c)?;
        let ch = env.new_string(&note.channel)?;
        let b = env.new_object("android/app/Notification$Builder", "(Landroid/content/Context;Ljava/lang/String;)V", &[JValue::Object(c), JValue::Object(&ch)])?;
        let small = icon(env, c)?;
        let ret = "Landroid/app/Notification$Builder;";
        env.call_method(&b, "setSmallIcon", format!("(I){ret}"), &[JValue::Int(small)])?;
        let (title, text) = (env.new_string(&note.title)?, env.new_string(&note.text)?);
        env.call_method(&b, "setContentTitle", format!("(Ljava/lang/CharSequence;){ret}"), &[JValue::Object(&title)])?;
        env.call_method(&b, "setContentText", format!("(Ljava/lang/CharSequence;){ret}"), &[JValue::Object(&text)])?;
        let style = env.new_object("android/app/Notification$BigTextStyle", "()V", &[])?;
        env.call_method(&style, "bigText", "(Ljava/lang/CharSequence;)Landroid/app/Notification$BigTextStyle;", &[JValue::Object(&text)])?;
        env.call_method(&b, "setStyle", format!("(Landroid/app/Notification$Style;){ret}"), &[JValue::Object(&style)])?;
        env.call_method(&b, "setAutoCancel", format!("(Z){ret}"), &[JValue::Bool(1)])?;
        // a tap opens the app
        let pm = env.call_method(c, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let pkg = env.call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
        let launch = env.call_method(&pm, "getLaunchIntentForPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&pkg)])?.l()?;
        if !launch.is_null() {
            // PendingIntent.FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT
            let flags = 0x0400_0000 | 0x0800_0000;
            let pi = env
                .call_static_method("android/app/PendingIntent", "getActivity", "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;", &[JValue::Object(c), JValue::Int(note.id), JValue::Object(&launch), JValue::Int(flags)])?
                .l()?;
            env.call_method(&b, "setContentIntent", format!("(Landroid/app/PendingIntent;){ret}"), &[JValue::Object(&pi)])?;
        }

        // the buttons: each a broadcast to the shell's PlentyNotice, told apart by its action string
        for (i, (id, words)) in (0..).zip(note.actions.iter().take(3)) {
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
            let action = env.call_method(&ab, "build", "()Landroid/app/Notification$Action;", &[])?.l()?;
            env.call_method(&b, "addAction", format!("(Landroid/app/Notification$Action;){ret}"), &[JValue::Object(&action)])?;
        }
        let n = env.call_method(&b, "build", "()Landroid/app/Notification;", &[])?.l()?;
        env.call_method(&nm, "notify", "(ILandroid/app/Notification;)V", &[JValue::Int(note.id), JValue::Object(&n)])?;
        Ok(())
    })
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
