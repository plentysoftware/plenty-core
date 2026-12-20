//! Photos and videos through Android's media index (docs/SHELL.md "Plenty Gallery's pieces"), for Plenty Gallery
//! and any app that shows the phone's pictures. The shell's small `PlentyMedia` asks Android; reading its answers and
//! checking every size is plain Rust, tested on the computer.
//!
//! - [`list`]: every photo and video the index knows ([`read_list`] reads it);
//! - [`thumbnail`]: a small JPEG Android makes and keeps (fast, any format the phone reads, videos too);
//! - [`picture`]: a picture decoded by the phone's own decoders (HEIC, AVIF and the rest wherever the phone has them)
//!   to a size, upright, as RGBA;
//! - [`save`]: a copy into Pictures or Movies (a name already there gets " (2)"), [`scan`], [`wallpaper`];
//! - [`video_info`], [`frame`] (one moment of a video as a picture) and [`trim`] (a new video from part of one, without
//!   its sound or turned, copied as it is: Plenty Gallery's video editor);
//! - [`play`]: a video in the shell's `PlentyVideo` (Android's own player and its controls, family answer 48); the
//!   app declares `org.plentysoftware.shell.PlentyVideo` in its manifest to use it.
//!
//! Reading the photos needs the app to have asked for them (`permission::ask` with [`READ_IMAGES`] and
//! [`READ_VIDEO`] on Android 13 and newer, [`READ_STORAGE`] before).
//!
//! ```
//! let items = plenty_shell::media::read_list(r#"[{"id":7,"path":"/storage/emulated/0/DCIM/Camera/a.jpg","name":"a.jpg","modified":1000,"taken":900,"size":5,"mime":"image/jpeg","video":false,"duration":0,"width":4,"height":3,"orientation":90}]"#);
//! assert_eq!(items[0].folder(), "/storage/emulated/0/DCIM/Camera");
//! ```

use serde_json::Value;

/// Android 13's permission to read photos.
pub const READ_IMAGES: &str = "android.permission.READ_MEDIA_IMAGES";
/// Android 13's permission to read videos.
pub const READ_VIDEO: &str = "android.permission.READ_MEDIA_VIDEO";
/// Android 14's permission for the photos the person picked (partly allowed).
pub const READ_PICKED: &str = "android.permission.READ_MEDIA_VISUAL_USER_SELECTED";
/// Reading storage before Android 13.
pub const READ_STORAGE: &str = "android.permission.READ_EXTERNAL_STORAGE";
/// Where photos were taken (their GPS isn't hidden from the app).
pub const MEDIA_LOCATION: &str = "android.permission.ACCESS_MEDIA_LOCATION";

/// The longest side a decoded picture may have.
pub const MAX_SIDE: u32 = 4096;

/// A photo or video in Android's media index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    /// The index's id.
    pub id: i64,
    /// Where the file is.
    pub path: String,
    /// Its name.
    pub name: String,
    /// When it last changed (ms).
    pub modified: i64,
    /// When it was taken (ms), or 0.
    pub taken: i64,
    /// Its size in bytes.
    pub size: u64,
    /// Its type.
    pub mime: String,
    /// A video.
    pub video: bool,
    /// A video's length (ms).
    pub duration: i64,
    /// Width and height as stored.
    pub width: u32,
    /// Height.
    pub height: u32,
    /// Degrees it's turned (0, 90, 180, 270).
    pub orientation: u32,
}

impl Item {
    /// The folder it's in.
    pub fn folder(&self) -> &str {
        self.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
    }
}

/// Reads `PlentyMedia.list`'s JSON; anything without an id or a full path is left out.
pub fn read_list(json: &str) -> Vec<Item> {
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|v| {
            let path = v.get("path")?.as_str()?.to_string();
            if !path.starts_with('/') {
                return None;
            }
            let num = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
            let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let mut name = text("name");
            if name.is_empty() {
                name = path.rsplit('/').next().unwrap_or("").to_string();
            }
            Some(Item {
                id: v.get("id")?.as_i64()?,
                name,
                modified: num("modified"),
                taken: num("taken"),
                size: u64::try_from(num("size")).unwrap_or(0),
                mime: text("mime"),
                video: v.get("video").and_then(Value::as_bool).unwrap_or(false),
                duration: num("duration").max(0),
                width: u32::try_from(num("width")).unwrap_or(0),
                height: u32::try_from(num("height")).unwrap_or(0),
                orientation: u32::try_from(num("orientation")).unwrap_or(0) % 360,
                path,
            })
        })
        .collect()
}

/// A decoded picture: RGBA bytes row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Wide.
    pub width: u32,
    /// High.
    pub height: u32,
    /// `width × height × 4` bytes.
    pub rgba: Vec<u8>,
}

/// Turns `PlentyMedia.picture`'s answer (width, height, then ARGB pixels) into RGBA; None when it doesn't add up.
pub fn picture_from(ints: &[i32]) -> Option<Picture> {
    let (w, h) = (*ints.first()?, *ints.get(1)?);
    let (w, h) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    if w == 0 || h == 0 || w > MAX_SIDE * 4 || h > MAX_SIDE * 4 {
        return None;
    }
    let n = usize::try_from(u64::from(w) * u64::from(h)).ok()?;
    let px = ints.get(2..)?;
    if px.len() != n {
        return None;
    }
    let mut rgba = Vec::with_capacity(n * 4);
    for p in px {
        let p = *p as u32;
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
    }
    Some(Picture {
        width: w,
        height: h,
        rgba,
    })
}

/// Which screens a wallpaper goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wallpaper {
    /// The home screen.
    Home,
    /// The lock screen.
    Lock,
    /// Both.
    Both,
}

impl Wallpaper {
    /// The shell's number for it (1 home, 2 lock, 3 both).
    pub fn flags(self) -> i32 {
        match self {
            Wallpaper::Home => 1,
            Wallpaper::Lock => 2,
            Wallpaper::Both => 3,
        }
    }
}

/// How a video plays.
#[derive(Debug, Clone, PartialEq)]
pub struct Play {
    /// Its name, as the player's title.
    pub title: String,
    /// The speed (1.0 normal).
    pub speed: f32,
    /// Plays again when it ends.
    pub looping: bool,
    /// No sound.
    pub mute: bool,
    /// Where to start (ms).
    pub start_ms: i64,
}

/// A video's details from the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoInfo {
    /// Its length (ms).
    pub length_ms: i64,
    /// It has sound.
    pub has_sound: bool,
    /// Degrees it's turned (0, 90, 180, 270).
    pub turned: u32,
    /// Width as stored.
    pub width: u32,
    /// Height as stored.
    pub height: u32,
}

/// Reads `PlentyMedia.videoInfo`'s answer (length, sound, turn, width, height); None when it doesn't add up.
///
/// ```
/// let v = plenty_shell::media::video_info_from(&[6000, 1, 90, 1920, 1080]).unwrap();
/// assert_eq!((v.length_ms, v.has_sound, v.turned), (6000, true, 90));
/// assert_eq!(plenty_shell::media::video_info_from(&[1, 2]), None);
/// ```
pub fn video_info_from(v: &[i64]) -> Option<VideoInfo> {
    let [length, sound, turned, width, height] = v else {
        return None;
    };
    Some(VideoInfo {
        length_ms: (*length).max(0),
        has_sound: *sound == 1,
        turned: u32::try_from(turned.rem_euclid(360)).unwrap_or(0),
        width: u32::try_from(*width).unwrap_or(0),
        height: u32::try_from(*height).unwrap_or(0),
    })
}

/// A new video from part of one ([`trim`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trim {
    /// From (ms).
    pub start_ms: i64,
    /// To (ms; 0 is the end).
    pub end_ms: i64,
    /// Without its sound.
    pub mute: bool,
    /// Turned this many degrees more (a quarter turn is 90).
    pub degrees: i32,
}

/// A photo's or video's address in Android's media index, from its id ([`Item::id`]), for [`request_trash`] and
/// the others.
///
/// ```
/// use plenty_shell::media::content_uri;
/// assert_eq!(content_uri(7, false), "content://media/external/images/media/7");
/// assert_eq!(content_uri(8, true), "content://media/external/video/media/8");
/// ```
pub fn content_uri(id: i64, video: bool) -> String {
    let kind = if video { "video" } else { "images" };
    format!("content://media/external/{kind}/media/{id}")
}

/// What Android's media request answered (Plenty Core 0.34.0, GAL-02 and GAL-03): the person's one yes for them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Done: moved to Android's bin, brought back, or deleted.
    Done,
    /// The person said no (or backed out).
    Refused,
    /// Android 10 or older: there's no such request; the app deletes them itself (All files access).
    NotOnThisPhone,
}

impl Asked {
    /// From the shell's answer.
    ///
    /// ```
    /// use plenty_shell::media::Asked;
    /// assert_eq!(Asked::from_answer(Some("1")), Asked::Done);
    /// assert_eq!(Asked::from_answer(Some("-1")), Asked::NotOnThisPhone);
    /// assert_eq!(Asked::from_answer(None), Asked::Refused);
    /// ```
    pub fn from_answer(answer: Option<&str>) -> Asked {
        match answer {
            Some("1") => Asked::Done,
            Some("-1") => Asked::NotOnThisPhone,
            _ => Asked::Refused,
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JByteArray, JIntArray, JObject, JObjectArray, JString, JValue};

    use jni::objects::JLongArray;

    use super::{
        picture_from, read_list, video_info_from, Item, Picture, Play, Trim, VideoInfo, Wallpaper,
        MAX_SIDE,
    };
    use crate::phone::{class, Phone};

    const MEDIA: &str = "org.plentysoftware.shell.PlentyMedia";

    /// Whether the app may move photos and videos to the bin without asking each time (Manage media, Android 12 and
    /// newer; true before, where there's nothing to allow). Asked for with `permission::fix(Need::ManageMedia)`.
    pub fn can_manage(phone: &Phone) -> bool {
        crate::jcall::yes(
            phone,
            "org.plentysoftware.shell.PlentyPermissionWatch",
            "granted",
            true,
            &[crate::jcall::Arg::S("media")],
        )
    }

    fn media_request(
        phone: &Phone,
        how: &str,
        uris: &[String],
        then: impl FnOnce(super::Asked) + Send + 'static,
    ) {
        use crate::permission::android::{start_pick, Extra};
        let request = crate::files::waiting(move |a| then(super::Asked::from_answer(a.as_deref())));
        let extras = [
            Extra::S("how", how.to_string()),
            Extra::A("uris", uris.to_vec()),
        ];
        if start_pick(phone, request, "media", &extras).is_err() {
            crate::files::answer_now(request, None);
        }
    }

    /// Moves photos and videos (their [`super::content_uri`]s) to Android's bin, with Android's own question (one yes
    /// for them all; none when Manage media is allowed). Android empties its bin after 30 days. `then` runs on
    /// Android's main thread. Needs the app open.
    pub fn request_trash(
        phone: &Phone,
        uris: &[String],
        then: impl FnOnce(super::Asked) + Send + 'static,
    ) {
        media_request(phone, "trash", uris, then);
    }

    /// Brings photos and videos back from Android's bin, as [`request_trash`].
    pub fn request_restore(
        phone: &Phone,
        uris: &[String],
        then: impl FnOnce(super::Asked) + Send + 'static,
    ) {
        media_request(phone, "restore", uris, then);
    }

    /// Deletes photos and videos for good, with Android's own question, as [`request_trash`].
    pub fn request_delete(
        phone: &Phone,
        uris: &[String],
        then: impl FnOnce(super::Asked) + Send + 'static,
    ) {
        media_request(phone, "delete", uris, then);
    }

    /// Every photo and video in the index (an empty list when it can't be read or nothing is allowed).
    pub fn list(phone: &Phone) -> Vec<Item> {
        let json = phone
            .with("the photos couldn't be listed", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let s = env
                    .call_static_method(
                        &cls,
                        "list",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if s.is_null() {
                    return Ok(String::new());
                }
                Ok(env.get_string(&JString::from(s))?.into())
            })
            .unwrap_or_default();
        read_list(&json)
    }

    /// A thumbnail about `size` pixels on its short side, as JPEG bytes.
    pub fn thumbnail(phone: &Phone, id: i64, video: bool, size: u32) -> Option<Vec<u8>> {
        let size = i32::try_from(size.clamp(32, 1024)).ok()?;
        phone
            .with("a thumbnail couldn't be made", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let arr: JByteArray = env
                    .call_static_method(
                        &cls,
                        "thumbnail",
                        "(Landroid/content/Context;JZI)[B",
                        &[
                            JValue::Object(c),
                            JValue::Long(id),
                            JValue::Bool(u8::from(video)),
                            JValue::Int(size),
                        ],
                    )?
                    .l()?
                    .into();
                if arr.is_null() {
                    return Ok(None);
                }
                Ok(Some(env.convert_byte_array(&arr)?))
            })
            .ok()
            .flatten()
    }

    /// A picture decoded by the phone, at most `max_side` on its long side, upright.
    pub fn picture(phone: &Phone, path: &str, max_side: u32) -> Option<Picture> {
        let side = i32::try_from(max_side.clamp(16, MAX_SIDE)).ok()?;
        let ints = phone
            .with("a picture couldn't be read", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let p = env.new_string(path)?;
                let arr: JIntArray = env
                    .call_static_method(
                        &cls,
                        "picture",
                        "(Landroid/content/Context;Ljava/lang/String;I)[I",
                        &[JValue::Object(c), JValue::Object(&p), JValue::Int(side)],
                    )?
                    .l()?
                    .into();
                if arr.is_null() {
                    return Ok(None);
                }
                let n = usize::try_from(env.get_array_length(&arr)?).unwrap_or(0);
                let mut out = vec![0i32; n];
                env.get_int_array_region(&arr, 0, &mut out)?;
                Ok(Some(out))
            })
            .ok()
            .flatten()?;
        picture_from(&ints)
    }

    /// Saves a copy of `source` (in the app's own folders) as `name` in Pictures (or Movies, for a video) under
    /// `folder`, or in `folder` itself when it starts with `Pictures/`, `Movies/` or `DCIM/`; where it went. A folder
    /// starting `Documents/` or `Download/` takes any file, such as a PDF (Plenty Camera's `Documents/Scans`).
    pub fn save(
        phone: &Phone,
        source: &str,
        name: &str,
        mime: &str,
        folder: &str,
        video: bool,
    ) -> Result<String, String> {
        let got = phone.with("that couldn't be saved", |env, c| {
            let cls = class(env, c, MEDIA)?;
            let (s, n, m, f) = (
                env.new_string(source)?,
                env.new_string(name)?,
                env.new_string(mime)?,
                env.new_string(folder)?,
            );
            let r = env
                .call_static_method(
                    &cls,
                    "save",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)Ljava/lang/String;",
                    &[
                        JValue::Object(c),
                        JValue::Object(&s),
                        JValue::Object(&n),
                        JValue::Object(&m),
                        JValue::Object(&f),
                        JValue::Bool(u8::from(video)),
                    ],
                )?
                .l()?;
            if r.is_null() {
                return Ok(String::new());
            }
            Ok(env.get_string(&JString::from(r))?.into())
        })?;
        if got.is_empty() {
            Err("That couldn't be saved on this phone.".into())
        } else {
            Ok(got)
        }
    }

    /// Tells the index these files changed, came or went.
    pub fn scan(phone: &Phone, paths: &[String]) {
        let _ = phone.with("the photos couldn't be looked at again", |env, c| {
            let cls = class(env, c, MEDIA)?;
            let n = i32::try_from(paths.len()).unwrap_or(0);
            let arr: JObjectArray = env.new_object_array(n, "java/lang/String", JObject::null())?;
            for (i, p) in paths
                .iter()
                .enumerate()
                .take(usize::try_from(n).unwrap_or(0))
            {
                let s = env.new_string(p)?;
                env.set_object_array_element(&arr, i32::try_from(i).unwrap_or(0), s)?;
            }
            env.call_static_method(
                &cls,
                "scan",
                "(Landroid/content/Context;[Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&arr)],
            )?;
            Ok(())
        });
    }

    /// Sets the wallpaper from a picture file.
    pub fn wallpaper(phone: &Phone, path: &str, on: Wallpaper) -> bool {
        phone
            .with("the wallpaper couldn't be set", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let p = env.new_string(path)?;
                env.call_static_method(
                    &cls,
                    "wallpaper",
                    "(Landroid/content/Context;Ljava/lang/String;I)Z",
                    &[
                        JValue::Object(c),
                        JValue::Object(&p),
                        JValue::Int(on.flags()),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Plays a video full screen.
    pub fn play(phone: &Phone, path: &str, how: &Play) -> bool {
        let start = i32::try_from(how.start_ms.max(0)).unwrap_or(0);
        phone
            .with("the video couldn't be played", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let (p, t) = (env.new_string(path)?, env.new_string(&how.title)?);
                env.call_static_method(
                    &cls,
                    "play",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;FZZI)Z",
                    &[
                        JValue::Object(c),
                        JValue::Object(&p),
                        JValue::Object(&t),
                        JValue::Float(how.speed),
                        JValue::Bool(u8::from(how.looping)),
                        JValue::Bool(u8::from(how.mute)),
                        JValue::Int(start),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// A video's length, sound, turn and size, or None when it can't be read.
    pub fn video_info(phone: &Phone, path: &str) -> Option<VideoInfo> {
        let v = phone
            .with("the video couldn't be read", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let p = env.new_string(path)?;
                let arr: JLongArray = env
                    .call_static_method(
                        &cls,
                        "videoInfo",
                        "(Ljava/lang/String;)[J",
                        &[JValue::Object(&p)],
                    )?
                    .l()?
                    .into();
                if arr.is_null() {
                    return Ok(None);
                }
                let n = usize::try_from(env.get_array_length(&arr)?)
                    .unwrap_or(0)
                    .min(16);
                let mut out = vec![0i64; n];
                env.get_long_array_region(&arr, 0, &mut out)?;
                Ok(Some(out))
            })
            .ok()
            .flatten()?;
        video_info_from(&v)
    }

    /// One moment of a video (`ms` in) as a picture at most `max_side` on its long side, upright.
    pub fn frame(phone: &Phone, path: &str, ms: i64, max_side: u32) -> Option<Picture> {
        let side = i32::try_from(max_side.clamp(16, MAX_SIDE)).ok()?;
        let ints = phone
            .with("a moment of the video couldn't be read", |env, c| {
                let cls = class(env, c, MEDIA)?;
                let p = env.new_string(path)?;
                let arr: JIntArray = env
                    .call_static_method(
                        &cls,
                        "frame",
                        "(Ljava/lang/String;JI)[I",
                        &[
                            JValue::Object(&p),
                            JValue::Long(ms.max(0)),
                            JValue::Int(side),
                        ],
                    )?
                    .l()?
                    .into();
                if arr.is_null() {
                    return Ok(None);
                }
                let n = usize::try_from(env.get_array_length(&arr)?).unwrap_or(0);
                let mut out = vec![0i32; n];
                env.get_int_array_region(&arr, 0, &mut out)?;
                Ok(Some(out))
            })
            .ok()
            .flatten()?;
        picture_from(&ints)
    }

    /// Makes `out` (an MP4 in the app's own folders) from part of the video at `source`. Takes a while: call it away
    /// from the screen. Err holds the phone's own name for what went wrong.
    pub fn trim(phone: &Phone, source: &str, out: &str, how: &Trim) -> Result<(), String> {
        let got = phone.with("the video couldn't be made", |env, c| {
            let cls = class(env, c, MEDIA)?;
            let (s, o) = (env.new_string(source)?, env.new_string(out)?);
            let r = env
                .call_static_method(
                    &cls,
                    "trim",
                    "(Ljava/lang/String;Ljava/lang/String;JJZI)Ljava/lang/String;",
                    &[
                        JValue::Object(&s),
                        JValue::Object(&o),
                        JValue::Long(how.start_ms.max(0)),
                        JValue::Long(how.end_ms.max(0)),
                        JValue::Bool(u8::from(how.mute)),
                        JValue::Int(how.degrees),
                    ],
                )?
                .l()?;
            if r.is_null() {
                return Ok("error".to_string());
            }
            Ok(env.get_string(&JString::from(r))?.into())
        })?;
        if got.is_empty() {
            Ok(())
        } else {
            Err(got)
        }
    }

    /// Free room on the phone's storage (bytes).
    pub fn free_space(phone: &Phone) -> Option<u64> {
        phone
            .with("", |env, c| {
                let cls = class(env, c, MEDIA)?;
                env.call_static_method(&cls, "freeSpace", "()J", &[])?.j()
            })
            .ok()
            .and_then(|v| u64::try_from(v).ok())
    }

    /// On Wi-Fi or another connection that isn't metered.
    pub fn unmetered(phone: &Phone) -> bool {
        phone
            .with("", |env, c| {
                let cls = class(env, c, MEDIA)?;
                env.call_static_method(
                    &cls,
                    "unmetered",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Where the last video stopped (ms); -1 when it couldn't be played.
    pub fn last_position(phone: &Phone) -> i64 {
        phone
            .with("", |env, c| {
                let cls = class(env, c, MEDIA)?;
                env.call_static_method(&cls, "lastPosition", "()I", &[])?
                    .i()
            })
            .map(i64::from)
            .unwrap_or(0)
    }
}

#[cfg(target_os = "android")]
pub use android::{
    can_manage, frame, free_space, last_position, list, picture, play, request_delete,
    request_restore, request_trash, save, scan, thumbnail, trim, unmetered, video_info, wallpaper,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_read_and_checked() {
        let j = r#"[
            {"id":1,"path":"/storage/emulated/0/DCIM/Camera/PXL_1.jpg","name":"","modified":5000,"taken":4000,"size":123,"mime":"image/jpeg","video":false,"duration":0,"width":4000,"height":3000,"orientation":450},
            {"id":2,"path":"relative/x.mp4","name":"x.mp4"},
            {"path":"/no/id.jpg"},
            {"id":3,"path":"/storage/emulated/0/Movies/v.mp4","name":"v.mp4","video":true,"duration":-4,"size":-1}
        ]"#;
        let l = read_list(j);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].name, "PXL_1.jpg");
        assert_eq!(l[0].orientation, 90);
        assert_eq!(l[0].folder(), "/storage/emulated/0/DCIM/Camera");
        assert!(l[1].video);
        assert_eq!(l[1].duration, 0);
        assert_eq!(l[1].size, 0);
        assert!(read_list("").is_empty());
        assert!(read_list("{}").is_empty());
    }

    #[test]
    fn pictures_add_up() {
        let p = picture_from(&[2, 1, 0xFF112233u32 as i32, 0x80445566u32 as i32]).unwrap();
        assert_eq!(p.rgba, vec![0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0x80]);
        assert_eq!(picture_from(&[2, 2, 0, 0, 0]), None);
        assert_eq!(picture_from(&[0, 1]), None);
        assert_eq!(picture_from(&[-1, 1, 0]), None);
        assert_eq!(picture_from(&[]), None);
    }
}
