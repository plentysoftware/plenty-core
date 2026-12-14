//! Sounds (docs/SHELL.md "Sound picker"): Android's own sound picker (alarm, notification or ringtone sounds), or a
//! sound file the person picks, kept readable after the phone restarts; each comes back as its address and its
//! title, ready for [`crate::alarm::Ring::sound`].

/// Which of the phone's sounds the picker lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    /// Alarm sounds.
    Alarm,
    /// Notification sounds (Clock's timer sound).
    Notification,
    /// Ringtones.
    Ringtone,
}

impl SoundKind {
    /// Android's number for it (`RingtoneManager.TYPE_ALARM` and the others).
    pub fn android_type(self) -> i32 {
        match self {
            SoundKind::Ringtone => 1,
            SoundKind::Notification => 2,
            SoundKind::Alarm => 4,
        }
    }
}

/// The picker's answer (the address, a new line, then the title, as the shell's `PlentyPick` hands it) as the address
/// and title; None without an address.
pub fn split_answer(answer: &str) -> Option<(String, String)> {
    let (uri, title) = answer.split_once('\n').unwrap_or((answer, ""));
    let uri = uri.trim();
    if uri.is_empty() {
        return None;
    }
    Some((uri.to_string(), title.trim().to_string()))
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::SoundKind;
    use crate::files::{pick, Pick};
    use crate::phone::Phone;

    /// Opens Android's sound picker, with `current` chosen (the phone's default sound is offered; silence isn't).
    /// `then` gets the address and title picked, or None when the person backed out. Needs the app open. `then` runs
    /// on Android's main thread.
    pub fn pick_sound(
        phone: &Phone,
        kind: SoundKind,
        current: Option<&str>,
        then: impl FnOnce(Option<(String, String)>) + Send + 'static,
    ) -> Result<(), String> {
        pick(
            phone,
            &Pick::Sound(kind, current.map(str::to_string)),
            move |answer| then(answer.as_deref().and_then(super::split_answer)),
        )
    }

    /// Opens Android's file picker for a sound file, kept readable after a restart (once the phone is unlocked: a
    /// file isn't readable before, and the phone's alarm sound plays instead). `then` gets its address and title.
    pub fn pick_sound_file(
        phone: &Phone,
        then: impl FnOnce(Option<(String, String)>) + Send + 'static,
    ) -> Result<(), String> {
        pick(phone, &Pick::SoundFile, move |answer| {
            then(answer.as_deref().and_then(super::split_answer))
        })
    }

    /// A sound's title, as Android names it ("Bright morning"; a file's name for a file).
    pub fn title(phone: &Phone, address: &str) -> Option<String> {
        phone
            .with("the sound's name couldn't be read", |env, c| {
                let u = env.new_string(address)?;
                let uri = env
                    .call_static_method(
                        "android/net/Uri",
                        "parse",
                        "(Ljava/lang/String;)Landroid/net/Uri;",
                        &[JValue::Object(&u)],
                    )?
                    .l()?;
                let r = env
                    .call_static_method(
                        "android/media/RingtoneManager",
                        "getRingtone",
                        "(Landroid/content/Context;Landroid/net/Uri;)Landroid/media/Ringtone;",
                        &[JValue::Object(c), JValue::Object(&uri)],
                    )?
                    .l()?;
                if r.is_null() {
                    return Ok(None);
                }
                let t = env
                    .call_method(
                        &r,
                        "getTitle",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if t.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&JString::from(t))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
            .or_else(|| crate::files::display_name(phone, address))
    }

    /// The address of the phone's own alarm sound (as set in Android's sound settings), if it has one.
    pub fn default_alarm(phone: &Phone) -> Option<String> {
        phone
            .with("the phone's alarm sound couldn't be read", |env, c| {
                let u = env
                    .call_static_method(
                        "android/media/RingtoneManager",
                        "getActualDefaultRingtoneUri",
                        "(Landroid/content/Context;I)Landroid/net/Uri;",
                        &[
                            JValue::Object(c),
                            JValue::Int(SoundKind::Alarm.android_type()),
                        ],
                    )?
                    .l()?;
                if u.is_null() {
                    return Ok(None);
                }
                let s = env
                    .call_method(&u, "toString", "()Ljava/lang/String;", &[])?
                    .l()?;
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
    }
}

#[cfg(target_os = "android")]
pub use android::{default_alarm, pick_sound, pick_sound_file, title};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_numbers() {
        assert_eq!(SoundKind::Alarm.android_type(), 4);
        assert_eq!(SoundKind::Notification.android_type(), 2);
        assert_eq!(SoundKind::Ringtone.android_type(), 1);
    }

    #[test]
    fn answers_from_the_picker() {
        assert_eq!(
            split_answer("content://media/internal/audio/media/12\nBright morning"),
            Some((
                "content://media/internal/audio/media/12".into(),
                "Bright morning".into()
            ))
        );
        assert_eq!(
            split_answer("content://x"),
            Some(("content://x".into(), String::new()))
        );
        assert_eq!(split_answer(""), None);
        assert_eq!(split_answer("\nTitle"), None);
    }
}
