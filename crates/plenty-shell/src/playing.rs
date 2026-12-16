//! What's playing, for the phone (Plenty Core branch `music-core`, built for Plenty Music): the shell's `PlentyPlaying`
//! holds Android's own MediaSession and MediaBrowserService in one foreground service (the lock screen and
//! notification controls, Bluetooth and headset buttons, Android Auto's browsing and voice search), asks for audio
//! focus and hears headphones unplugged. The app tells it what's playing ([`update`]); every button, browse, focus
//! change and Bluetooth device comes back to the app as an [`Event`] through `app_hooks!`' `media` hook, whose answer
//! is the browse list ([`items_json`]) where Android asks for one. It also reads Android's media library
//! ([`phone_songs`]) and names the output playing ([`output`]).

use serde::{Deserialize, Serialize};

/// What's playing now, as the lock screen, notification and Android Auto show it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    /// The song's id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// Where the queue came from ("Album · Night").
    pub from: String,
    /// Length.
    pub duration_ms: i64,
    /// Where in it.
    pub position_ms: i64,
    /// Playing or paused.
    pub playing: bool,
    /// There's a next song.
    pub can_next: bool,
    /// There's a previous song (or the start of this one).
    pub can_previous: bool,
    /// The queue's titles (up to 200), and which is playing.
    pub queue: Vec<String>,
    /// Which one in `queue` is playing.
    pub queue_at: i64,
    /// No cover (clears the last one).
    pub no_art: bool,
}

/// What came back from the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Play (a button, the lock screen, a headset).
    Play,
    /// Pause.
    Pause,
    /// Stop (the notification swiped away).
    Stop,
    /// Next song.
    Next,
    /// Previous song.
    Previous,
    /// Move to a moment, ms.
    Seek(i64),
    /// Jump to a place in the queue.
    SkipTo(i64),
    /// Play something Android Auto showed (its id).
    PlayId(String),
    /// "Hey Google, play …": what was said ("" for anything).
    Search(String),
    /// Shuffle (0 off, 1 on).
    Shuffle(i64),
    /// Repeat (0 off, 1 this song, 2 all: Android's numbers).
    Repeat(i64),
    /// Android Auto opened a place: answer with its items.
    Browse(String),
    /// Android Auto searched: answer with items.
    Find(String),
    /// Audio focus: "loss", "pause" (a call), "duck" (a short sound) or "gain".
    Focus(String),
    /// Headphones unplugged.
    Noisy,
    /// A Bluetooth device connected (true) or went: its name, and whether it says it's a car.
    Bluetooth {
        /// Its name ("" when Nearby devices isn't allowed).
        name: String,
        /// Connected.
        connected: bool,
        /// It says it's a car (car audio or hands-free).
        car: bool,
    },
    /// The service started or stopped.
    Service(bool),
    /// Another family app (Plenty Clock's alarm) asks for music now: what to play (the app's own value from
    /// [`Event::WakeChoices`]; "stop" or "pause" pause for a snooze) and how many seconds it fades in. Answer
    /// `Some` when something will play.
    Wake {
        /// What to play.
        what: String,
        /// Fade-in seconds (0 to 600).
        fade: i64,
    },
    /// Plenty Clock's alarm was snoozed: pause.
    WakePause,
    /// Plenty Clock asks what an alarm can wake you up to: answer a JSON array of `[value, title, line]` (a first
    /// row with an empty value is the list's heading).
    WakeChoices,
}

impl Event {
    /// From what `PlentyPlaying` sends.
    pub fn from_parts(kind: &str, arg: &str, n: i64) -> Option<Event> {
        Some(match kind {
            "play" => Event::Play,
            "pause" => Event::Pause,
            "stop" => Event::Stop,
            "next" => Event::Next,
            "previous" => Event::Previous,
            "seek" => Event::Seek(n),
            "skip_to" => Event::SkipTo(n),
            "play_id" => Event::PlayId(arg.into()),
            "search" => Event::Search(arg.into()),
            "shuffle" => Event::Shuffle(n),
            "repeat" => Event::Repeat(n),
            "browse" => Event::Browse(arg.into()),
            "find" => Event::Find(arg.into()),
            "focus" => Event::Focus(arg.into()),
            "noisy" => Event::Noisy,
            "bluetooth" => Event::Bluetooth {
                name: arg.into(),
                connected: n & 1 != 0,
                car: n & 2 != 0,
            },
            "service" => Event::Service(arg == "started"),
            "wake" => Event::Wake {
                what: arg.into(),
                fade: n.clamp(0, 600),
            },
            "wake_pause" => Event::WakePause,
            "wake_choices" => Event::WakeChoices,
            _ => return None,
        })
    }
}

/// One thing in Android Auto's lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Item {
    /// Its id (the app's own, kept the same over versions so remembered places work).
    pub id: String,
    /// Title.
    pub title: String,
    /// The line under it.
    pub sub: String,
    /// A picture's address (https, or content: from the phone), or "".
    pub art: String,
    /// It plays.
    pub playable: bool,
    /// It opens.
    pub browsable: bool,
    /// Shown as a grid.
    pub grid: bool,
}

/// The browse answer `PlentyPlaying` reads.
pub fn items_json(items: &[Item]) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".into())
}

/// A song in Android's media library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PhoneSong {
    /// MediaStore's id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Album.
    pub album: String,
    /// Album id.
    pub album_id: String,
    /// Artist id.
    pub artist_id: String,
    /// Length.
    pub duration_ms: i64,
    /// Track number.
    pub track: i64,
    /// Disc.
    pub disc: i64,
    /// Year.
    pub year: i64,
    /// When added, ms.
    pub added: i64,
    /// Its type ("audio/flac").
    pub mime: String,
    /// The file's name.
    pub name: String,
    /// Its content address.
    pub uri: String,
}

/// Reads what `PlentyPlaying.songs` gives.
pub fn phone_songs_from(json: &str) -> Vec<PhoneSong> {
    serde_json::from_str(json).unwrap_or_default()
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::sys::{jlong, jstring};
    use jni::JNIEnv;

    use super::{Event, NowPlaying, PhoneSong};
    use crate::phone::{class, Phone};

    const CLASS: &str = "org.plentysoftware.shell.PlentyPlaying";

    extern "Rust" {
        // Defined by the app, through `plenty_shell::app_hooks!`.
        fn plenty_media_event(event: &Event, phone: &Phone) -> Option<String>;
    }

    /// Tells the phone what's playing (and its cover, when it changed). Starts the service the first time.
    pub fn update(phone: &Phone, now: &NowPlaying, cover: Option<&[u8]>) -> Result<(), String> {
        let json = serde_json::to_string(now).map_err(|e| e.to_string())?;
        phone.with("what's playing couldn't be shown", |env, c| {
            let cls = class(env, c, CLASS)?;
            let j = env.new_string(&json)?;
            let art = match cover {
                Some(b) => JObject::from(env.byte_array_from_slice(b)?),
                None => JObject::null(),
            };
            env.call_static_method(
                &cls,
                "update",
                "(Landroid/content/Context;Ljava/lang/String;[B)V",
                &[JValue::Object(c), JValue::Object(&j), JValue::Object(&art)],
            )?;
            Ok(())
        })
    }

    /// Stops the service and takes the notification away.
    pub fn stop(phone: &Phone) {
        let _ = phone.with("the music service couldn't be stopped", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "stop",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        });
    }

    fn string_call(phone: &Phone, method: &str) -> Option<String> {
        phone
            .with("the phone couldn't be asked", |env, c| {
                let cls = class(env, c, CLASS)?;
                let o = env
                    .call_static_method(
                        &cls,
                        method,
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if o.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&JString::from(o))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
    }

    /// What's playing out of the phone ("This phone", "Headphones", "USB audio", a Bluetooth name).
    pub fn output(phone: &Phone) -> String {
        string_call(phone, "output").unwrap_or_else(|| "This phone".into())
    }

    /// The songs in Android's media library (empty without Music and audio).
    pub fn phone_songs(phone: &Phone) -> Vec<PhoneSong> {
        string_call(phone, "songs")
            .map(|j| super::phone_songs_from(&j))
            .unwrap_or_default()
    }

    /// `PlentyPlaying.event`: a button, a browse, a focus change or a Bluetooth device, to the app.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyPlaying.event"): only reads what JNI hands it, and
    // calls the app's media hook, which app_hooks! defines with exactly this signature.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyPlaying_event<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
        kind: JString<'a>,
        arg: JString<'a>,
        n: jlong,
    ) -> jstring {
        let none = std::ptr::null_mut();
        let get = |env: &mut JNIEnv<'a>, s: &JString<'a>| -> String {
            if s.is_null() {
                return String::new();
            }
            env.get_string(s).map(String::from).unwrap_or_default()
        };
        let (kind, arg) = (get(&mut env, &kind), get(&mut env, &arg));
        let Some(event) = Event::from_parts(&kind, &arg, n) else {
            return none;
        };
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return none;
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature (app_hooks!).
        let answer = unsafe { plenty_media_event(&event, &phone) };
        match answer.and_then(|a| env.new_string(a).ok()) {
            Some(s) => s.into_raw(),
            None => none,
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{output, phone_songs, stop, update};

/// No media hook: buttons and browses go nowhere (apps that don't play).
pub fn none<T>(_event: &Event, _phone: &T) -> Option<String> {
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn plenty_clocks_wake_hooks() {
        assert_eq!(
            Event::from_parts("wake", "playlist:s|p", 9_000),
            Some(Event::Wake {
                what: "playlist:s|p".into(),
                fade: 600
            })
        );
        assert_eq!(
            Event::from_parts("wake_pause", "", 0),
            Some(Event::WakePause)
        );
        assert_eq!(
            Event::from_parts("wake_choices", "", 0),
            Some(Event::WakeChoices)
        );
    }

    #[test]
    fn events_from_the_phone() {
        assert_eq!(
            Event::from_parts("seek", "", 61_000),
            Some(Event::Seek(61_000))
        );
        assert_eq!(
            Event::from_parts("bluetooth", "My car", 3),
            Some(Event::Bluetooth {
                name: "My car".into(),
                connected: true,
                car: true
            })
        );
        assert_eq!(
            Event::from_parts("bluetooth", "Buds", 0),
            Some(Event::Bluetooth {
                name: "Buds".into(),
                connected: false,
                car: false
            })
        );
        assert_eq!(
            Event::from_parts("service", "started", 0),
            Some(Event::Service(true))
        );
        assert!(Event::from_parts("nonsense", "", 0).is_none());
    }

    #[test]
    fn what_java_reads() {
        let n = NowPlaying {
            title: "Golden Hour".into(),
            playing: true,
            duration_ms: 215_000,
            ..NowPlaying::default()
        };
        let j = serde_json::to_string(&n).unwrap();
        assert!(
            j.contains("\"durationMs\":215000")
                && j.contains("\"canNext\":false")
                && j.contains("\"noArt\":false")
        );
        let items = items_json(&[Item {
            id: "home".into(),
            title: "Home".into(),
            browsable: true,
            ..Item::default()
        }]);
        assert!(items.starts_with(r#"[{"id":"home","title":"Home","sub":"""#));
        let s = phone_songs_from(
            r#"[{"id":"5","title":"T","durationMs":1000,"uri":"content://media/external/audio/media/5","extra":1}]"#,
        );
        assert_eq!(s[0].duration_ms, 1000);
        assert!(phone_songs_from("nope").is_empty());
    }
}
