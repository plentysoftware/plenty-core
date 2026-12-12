//! Notifications (docs/SHELL.md "Notify"): channels, showing one (a tap opens the app), taking it away, and whether
//! the person allows them. Android's own `Notification.Builder`, which R8 never renames, over JNI.

use jni::objects::{JObject, JValue};
use jni::JNIEnv;

use crate::phone::Phone;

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
