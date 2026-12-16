//! Calendar's reminder sounds as the Kotlin Calendar (Fossify) made them (Plenty Calendar design handover 1.0.0
//! §8.1, branch `calendar-core`): each calendar's channel plays Android's notification sound on the stream the person
//! chose in "Plays as" (alarm, ringtone, notifications or system), through Do Not Disturb, with or without vibration;
//! "Keep ringing" makes a shown reminder repeat its sound until it's dismissed (Android's insistent flag); and the
//! channels of older choices are tidied away. Only Android's own notification classes are used (no Java of ours).

/// Android's `AudioManager.STREAM_SYSTEM`.
pub const STREAM_SYSTEM: i64 = 1;
/// `AudioManager.STREAM_RING`.
pub const STREAM_RING: i64 = 2;
/// `AudioManager.STREAM_ALARM`.
pub const STREAM_ALARM: i64 = 4;
/// `AudioManager.STREAM_NOTIFICATION`.
pub const STREAM_NOTIFICATION: i64 = 5;

/// The sound's use (Android's `AudioAttributes.USAGE_*`) for a stream, as Fossify's `getUsageAttributeForStreamType`.
///
/// ```
/// use plenty_shell::calnotify::{usage_of, STREAM_ALARM, STREAM_NOTIFICATION};
/// assert_eq!(usage_of(STREAM_ALARM), 4);
/// assert_eq!(usage_of(STREAM_NOTIFICATION), 5);
/// assert_eq!(usage_of(99), 5);
/// ```
pub fn usage_of(stream: i64) -> i32 {
    match stream {
        STREAM_ALARM => 4,   // USAGE_ALARM
        STREAM_SYSTEM => 13, // USAGE_ASSISTANCE_SONIFICATION
        STREAM_RING => 6,    // USAGE_NOTIFICATION_RINGTONE
        _ => 5,              // USAGE_NOTIFICATION
    }
}

/// One calendar's reminder channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderChannel {
    /// Its id (Calendar keeps 0.20.4's `simple_calendar_<n>_<stream>_<calendar>`).
    pub id: String,
    /// Its name in Android's settings (the calendar's).
    pub name: String,
    /// The stream it plays on ([`STREAM_ALARM`] and the others).
    pub stream: i64,
    /// It vibrates.
    pub vibrate: bool,
    /// The light's colour (0xAARRGGBB), where the phone has one.
    pub colour: i32,
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JString, JValue};
    use jni::JNIEnv;

    use super::{usage_of, ReminderChannel};
    use crate::phone::Phone;

    /// `Notification.FLAG_INSISTENT`.
    const FLAG_INSISTENT: i32 = 4;
    /// `Notification.FLAG_ONLY_ALERT_ONCE`.
    const FLAG_ONLY_ALERT_ONCE: i32 = 8;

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

    /// Makes (or renames) a calendar's reminder channel: high, through Do Not Disturb, Android's notification sound
    /// on the chosen stream, vibrating or not. Android keeps a channel's sound as first made, so a new choice takes a
    /// new id (as 0.20.4 did).
    pub fn reminder_channel(phone: &Phone, ch: &ReminderChannel) -> Result<(), String> {
        phone.with("the reminder channel couldn't be made", |env, c| {
            let nm = manager(env, c)?;
            let (i, n) = (env.new_string(&ch.id)?, env.new_string(&ch.name)?);
            let nc = env.new_object(
                "android/app/NotificationChannel",
                "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
                &[JValue::Object(&i), JValue::Object(&n), JValue::Int(4)],
            )?;
            env.call_method(&nc, "setBypassDnd", "(Z)V", &[JValue::Bool(1)])?;
            env.call_method(&nc, "enableLights", "(Z)V", &[JValue::Bool(1)])?;
            env.call_method(&nc, "setLightColor", "(I)V", &[JValue::Int(ch.colour)])?;
            env.call_method(
                &nc,
                "enableVibration",
                "(Z)V",
                &[JValue::Bool(u8::from(ch.vibrate))],
            )?;
            let uri = env
                .get_static_field(
                    "android/provider/Settings$System",
                    "DEFAULT_NOTIFICATION_URI",
                    "Landroid/net/Uri;",
                )?
                .l()?;
            let b = env.new_object("android/media/AudioAttributes$Builder", "()V", &[])?;
            env.call_method(
                &b,
                "setUsage",
                "(I)Landroid/media/AudioAttributes$Builder;",
                &[JValue::Int(usage_of(ch.stream))],
            )?;
            // CONTENT_TYPE_SONIFICATION
            env.call_method(
                &b,
                "setContentType",
                "(I)Landroid/media/AudioAttributes$Builder;",
                &[JValue::Int(4)],
            )?;
            let attrs = env
                .call_method(&b, "build", "()Landroid/media/AudioAttributes;", &[])?
                .l()?;
            env.call_method(
                &nc,
                "setSound",
                "(Landroid/net/Uri;Landroid/media/AudioAttributes;)V",
                &[JValue::Object(&uri), JValue::Object(&attrs)],
            )?;
            env.call_method(
                &nm,
                "createNotificationChannel",
                "(Landroid/app/NotificationChannel;)V",
                &[JValue::Object(&nc)],
            )?;
            Ok(())
        })
    }

    /// Takes away the channels whose ids start with `prefix` and aren't in `keep` (an older "Plays as" or
    /// vibration choice, a deleted calendar).
    pub fn tidy_channels(phone: &Phone, prefix: &str, keep: &[String]) -> Result<usize, String> {
        phone.with("the old reminder channels couldn't be tidied", |env, c| {
            let nm = manager(env, c)?;
            let list = env
                .call_method(&nm, "getNotificationChannels", "()Ljava/util/List;", &[])?
                .l()?;
            let n = env.call_method(&list, "size", "()I", &[])?.i()?;
            let mut gone = Vec::new();
            for i in 0..n {
                let ch = env
                    .call_method(&list, "get", "(I)Ljava/lang/Object;", &[JValue::Int(i)])?
                    .l()?;
                let id = env
                    .call_method(&ch, "getId", "()Ljava/lang/String;", &[])?
                    .l()?;
                let id: String = env.get_string(&JString::from(id))?.into();
                if id.starts_with(prefix) && !keep.contains(&id) {
                    gone.push(id);
                }
            }
            for id in &gone {
                let j = env.new_string(id)?;
                env.call_method(
                    &nm,
                    "deleteNotificationChannel",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&j)],
                )?;
            }
            Ok(gone.len())
        })
    }

    /// Keep ringing: the reminder showing as notification `note` sounds again and keeps sounding until it's
    /// dismissed (shown again with Android's insistent flag, as 0.20.4 built it). False when it isn't showing.
    pub fn insist(phone: &Phone, note: i32) -> Result<bool, String> {
        phone.with("the reminder couldn't keep ringing", |env, c| {
            let nm = manager(env, c)?;
            let arr = env
                .call_method(
                    &nm,
                    "getActiveNotifications",
                    "()[Landroid/service/notification/StatusBarNotification;",
                    &[],
                )?
                .l()?;
            let arr = jni::objects::JObjectArray::from(arr);
            let len = env.get_array_length(&arr)?;
            for i in 0..len {
                let sbn = env.get_object_array_element(&arr, i)?;
                let id = env.call_method(&sbn, "getId", "()I", &[])?.i()?;
                if id != note {
                    continue;
                }
                let tag = env
                    .call_method(&sbn, "getTag", "()Ljava/lang/String;", &[])?
                    .l()?;
                let n = env
                    .call_method(&sbn, "getNotification", "()Landroid/app/Notification;", &[])?
                    .l()?;
                let flags = env.get_field(&n, "flags", "I")?.i()?;
                let flags = (flags | FLAG_INSISTENT) & !FLAG_ONLY_ALERT_ONCE;
                env.set_field(&n, "flags", "I", JValue::Int(flags))?;
                env.call_method(
                    &nm,
                    "notify",
                    "(Ljava/lang/String;ILandroid/app/Notification;)V",
                    &[JValue::Object(&tag), JValue::Int(note), JValue::Object(&n)],
                )?;
                return Ok(true);
            }
            Ok(false)
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{insist, reminder_channel, tidy_channels};
