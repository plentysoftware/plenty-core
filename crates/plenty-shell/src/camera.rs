//! The camera (docs/SHELL.md "The camera"; Plenty Camera handover §11 and §12 #3; Declan's yes for the camera in the
//! shell, 14 December 2026): CameraX in the shell's own small library (`android-camera`, `PlentyCamera`), which an
//! app that uses the camera adds to its Gradle build. The live picture sits under the app's Rust screen (the screen
//! is see-through there: `PlentyWindow.see-through`) and never passes through Rust. Rust asks for photos, video,
//! the torch, zoom, focus and Pro's manual controls, and reads back what happened ([`Event`]), small grey frames
//! for codes, pages and the palm ([`Frame`]), and what the phone can do ([`Facts`]).
//!
//! The parsing here is plain Rust, tested on the computer; the calls are in [`android`](self) on the phone.

use serde_json::Value;

/// What happened, read from the shell's queue.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The camera is open and showing.
    Opened,
    /// It couldn't open (no camera, refused, in use).
    OpenFailed,
    /// Frames couldn't run beside the photo or video on this phone.
    FramesOff,
    /// A photo is whole at this path.
    Photo(String),
    /// The photo couldn't be taken.
    PhotoFailed,
    /// Filming: how long so far, in milliseconds.
    VideoTime(u64),
    /// The video is saved (its address, or the file's path when a folder was chosen).
    VideoSaved(String),
    /// Filming failed.
    VideoFailed,
    /// The phone turned (0, 90, 180 or 270 degrees).
    Turned(u32),
    /// A RAW (DNG) file beside the photo just taken is whole at this path.
    Raw(String),
    /// Filming without sound: sound was asked for but the microphone isn't allowed.
    VideoNoSound,
    /// The microphone failed while filming (the picture carries on without sound).
    VideoSoundFailed,
    /// Slow motion couldn't start on this camera.
    SlowFailed,
    /// The microphone chosen for filming ([`Mic`]) isn't connected: the phone's own records the sound.
    VideoMicMissing,
}

/// Which microphone films the sound (Plenty Core 0.33.0, Plenty Camera's Settings › Video › Microphone). Android
/// picks a plugged-in headset or USB microphone by itself, so those need nothing; a Bluetooth headset has to be
/// asked for. Choose from [`crate::audio`]'s `mics` (the kinds connected now).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mic {
    /// The phone chooses: a plugged-in headset or USB microphone when there is one, else its own.
    #[default]
    Auto,
    /// The phone's own. (A plugged-in headset or USB microphone still wins: Android's camera library can't be told
    /// otherwise.)
    Phone,
    /// A wired headset's.
    Wired,
    /// A USB microphone's.
    Usb,
    /// A Bluetooth headset's (call quality: 16 kHz, one channel).
    Bluetooth,
}

impl Mic {
    /// The choice's id in settings, and what the shell's Java is told.
    pub fn id(self) -> &'static str {
        match self {
            Mic::Auto => "auto",
            Mic::Phone => "builtin",
            Mic::Wired => "wired",
            Mic::Usb => "usb",
            Mic::Bluetooth => "bluetooth",
        }
    }

    /// From a setting's id; anything else is [`Mic::Auto`].
    ///
    /// ```
    /// use plenty_shell::camera::Mic;
    /// assert_eq!(Mic::from_id("bluetooth"), Mic::Bluetooth);
    /// assert_eq!(Mic::from_id("builtin"), Mic::Phone);
    /// assert_eq!(Mic::from_id("nonsense"), Mic::Auto);
    /// ```
    pub fn from_id(id: &str) -> Mic {
        match id {
            "builtin" => Mic::Phone,
            "wired" => Mic::Wired,
            "usb" => Mic::Usb,
            "bluetooth" => Mic::Bluetooth,
            _ => Mic::Auto,
        }
    }

    /// The choices to offer, from the kinds of microphone connected now (`builtin`, `wired`, `usb`, `bluetooth`, as
    /// `audio::mics` gives them): Automatic and the phone's own always, the others only when connected.
    ///
    /// ```
    /// use plenty_shell::camera::Mic;
    /// assert_eq!(Mic::offered(&["builtin", "bluetooth"]), vec![Mic::Auto, Mic::Phone, Mic::Bluetooth]);
    /// assert_eq!(Mic::offered(&[]), vec![Mic::Auto, Mic::Phone]);
    /// ```
    pub fn offered(connected: &[&str]) -> Vec<Mic> {
        let mut out = vec![Mic::Auto, Mic::Phone];
        for m in [Mic::Wired, Mic::Usb, Mic::Bluetooth] {
            if connected.contains(&m.id()) {
                out.push(m);
            }
        }
        out
    }
}

impl Event {
    /// Reads one of the shell's lines.
    ///
    /// ```
    /// use plenty_shell::camera::Event;
    /// assert_eq!(Event::from_line("photo /cache/a.jpg"), Some(Event::Photo("/cache/a.jpg".into())));
    /// assert_eq!(Event::from_line("video-time 1500"), Some(Event::VideoTime(1500)));
    /// assert_eq!(Event::from_line("raw /cache/a.jpg.dng"), Some(Event::Raw("/cache/a.jpg.dng".into())));
    /// assert_eq!(Event::from_line("video-no-sound"), Some(Event::VideoNoSound));
    /// assert_eq!(Event::from_line("nonsense"), None);
    /// ```
    pub fn from_line(line: &str) -> Option<Event> {
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        Some(match head {
            "open" => Event::Opened,
            "open-failed" => Event::OpenFailed,
            "frames-off" => Event::FramesOff,
            "photo" if !rest.is_empty() => Event::Photo(rest.to_string()),
            "photo-failed" => Event::PhotoFailed,
            "video-time" => Event::VideoTime(rest.parse().ok()?),
            "video-saved" if !rest.is_empty() => Event::VideoSaved(rest.to_string()),
            "video-failed" => Event::VideoFailed,
            "raw" if !rest.is_empty() => Event::Raw(rest.to_string()),
            "video-no-sound" => Event::VideoNoSound,
            "video-sound-failed" => Event::VideoSoundFailed,
            "slow-failed" => Event::SlowFailed,
            "video-mic-missing" => Event::VideoMicMissing,
            "turned" => Event::Turned(
                rest.parse()
                    .ok()
                    .filter(|d| [0, 90, 180, 270].contains(d))?,
            ),
            _ => return None,
        })
    }
}

/// One of the phone's cameras, as Android describes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CameraFacts {
    /// Android's id.
    pub id: String,
    /// `back`, `front` or `other`.
    pub facing: String,
    /// Focal length (mm).
    pub focal: f32,
    /// Sensor width and height (mm).
    pub sensor: (f32, f32),
    /// The closest it focuses (diopters).
    pub closest: f32,
    /// Sensor megapixels.
    pub mp: f32,
    /// The biggest JPEG, in megapixels.
    pub max_mp: f32,
    /// RAW.
    pub raw: bool,
    /// Manual control.
    pub manual: bool,
    /// 10-bit HDR video.
    pub hdr10: bool,
    /// A flash.
    pub flash: bool,
    /// Finds faces.
    pub faces: bool,
    /// Ultra HDR photos.
    pub ultra_hdr: bool,
    /// The video sizes it records (`4k`, `1080p`, `720p`).
    pub videos: Vec<String>,
    /// High-speed rates (120, 240).
    pub slow: Vec<u32>,
    /// Field of view across (degrees).
    pub fov: f32,
    /// Zoom range.
    pub zoom: (f32, f32),
    /// ISO range.
    pub iso: (i32, i32),
    /// Shutter range (ns).
    pub shutter: (i64, i64),
}

/// What the phone's cameras can do.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    /// Each camera.
    pub cameras: Vec<CameraFacts>,
    /// The Android version.
    pub sdk: i32,
}

impl Facts {
    /// Reads the shell's JSON; anything missing is "can't".
    ///
    /// ```
    /// use plenty_shell::camera::Facts;
    /// let f = Facts::from_json(r#"{"sdk":34,"cameras":[{"id":"0","facing":"back","manual":true,"videos":["1080p"],"slow":[120]}]}"#);
    /// assert_eq!(f.sdk, 34);
    /// assert!(f.back().unwrap().manual);
    /// assert!(f.front().is_none());
    /// assert_eq!(Facts::from_json("junk"), Facts::default());
    /// ```
    pub fn from_json(json: &str) -> Facts {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return Facts::default();
        };
        let f = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let b = |o: &Value, k: &str| o.get(k).and_then(Value::as_bool).unwrap_or(false);
        let i = |o: &Value, k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(0);
        let cameras = v
            .get("cameras")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .take(16)
                    .map(|o| CameraFacts {
                        id: o
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .chars()
                            .take(16)
                            .collect(),
                        facing: o
                            .get("facing")
                            .and_then(Value::as_str)
                            .unwrap_or("other")
                            .into(),
                        focal: f(o, "focal"),
                        sensor: (f(o, "sensor_w"), f(o, "sensor_h")),
                        closest: f(o, "closest"),
                        mp: f(o, "mp"),
                        max_mp: f(o, "max_mp"),
                        raw: b(o, "raw"),
                        manual: b(o, "manual"),
                        hdr10: b(o, "hdr10"),
                        flash: b(o, "flash"),
                        faces: b(o, "faces"),
                        ultra_hdr: b(o, "ultra_hdr"),
                        videos: o
                            .get("videos")
                            .and_then(Value::as_array)
                            .map(|x| {
                                x.iter()
                                    .filter_map(|s| s.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        slow: o
                            .get("slow")
                            .and_then(Value::as_array)
                            .map(|x| {
                                x.iter()
                                    .filter_map(|s| s.as_u64().and_then(|n| u32::try_from(n).ok()))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        fov: f(o, "fov"),
                        zoom: (f(o, "zoom_min").max(0.1), f(o, "zoom_max").max(1.0)),
                        iso: (
                            i32::try_from(i(o, "iso_min")).unwrap_or(0),
                            i32::try_from(i(o, "iso_max")).unwrap_or(0),
                        ),
                        shutter: (i(o, "shutter_min"), i(o, "shutter_max")),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Facts {
            cameras,
            sdk: i32::try_from(i(&v, "sdk")).unwrap_or(0),
        }
    }

    /// The first back camera (the main one, as Android lists it).
    pub fn back(&self) -> Option<&CameraFacts> {
        self.cameras.iter().find(|c| c.facing == "back")
    }

    /// The first front camera.
    pub fn front(&self) -> Option<&CameraFacts> {
        self.cameras.iter().find(|c| c.facing == "front")
    }
}

/// A grey frame from the camera: one byte a pixel, row by row, and how far to turn it (clockwise) to stand upright.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Width.
    pub w: usize,
    /// Height.
    pub h: usize,
    /// The pixels.
    pub luma: Vec<u8>,
    /// Degrees to turn it clockwise.
    pub turn: u32,
}

impl Frame {
    /// The frame stood upright (as the person sees it), so a barcode held level reads level.
    ///
    /// ```
    /// use plenty_shell::camera::Frame;
    /// let f = Frame { w: 2, h: 1, luma: vec![1, 2], turn: 90 };
    /// let u = f.upright();
    /// assert_eq!((u.w, u.h, u.luma), (1, 2, vec![1, 2]));
    /// ```
    pub fn upright(&self) -> Frame {
        let (w, h) = (self.w, self.h);
        if self.luma.len() != w * h {
            return self.clone();
        }
        let at = |x: usize, y: usize| *self.luma.get(y * w + x).unwrap_or(&0);
        let mut out = Vec::with_capacity(self.luma.len());
        let (nw, nh) = match self.turn {
            90 | 270 => (h, w),
            _ => (w, h),
        };
        for y in 0..nh {
            for x in 0..nw {
                out.push(match self.turn {
                    90 => at(y, h - 1 - x),
                    180 => at(w - 1 - x, h - 1 - y),
                    270 => at(w - 1 - y, x),
                    _ => at(x, y),
                });
            }
        }
        Frame {
            w: nw,
            h: nh,
            luma: out,
            turn: 0,
        }
    }
}

/// What to open (the shell's `open` JSON).
#[derive(Debug, Clone, PartialEq)]
pub struct Open {
    /// The front camera.
    pub front: bool,
    /// `photo`, `video`, `scan`, `slow` (slow motion) or `lapse` (time-lapse).
    pub what: String,
    /// Where the picture goes, in pixels: x, y, width, height. The picture keeps the camera's own shape and covers
    /// this place, centred (centre-crop); what spills over is cut off by the screen or covered by the app.
    pub place: (i32, i32, i32, i32),
    /// Hand Rust grey frames.
    pub frames: bool,
    /// The gap between frames (ms).
    pub frame_gap_ms: u32,
    /// JPEG quality.
    pub quality: u8,
    /// Ultra HDR.
    pub ultra_hdr: bool,
    /// The phone maker's mode: "", `night` or `portrait`.
    pub extension: String,
    /// Video size: `4k`, `1080p`, `720p`.
    pub video: String,
    /// Find faces.
    pub faces: bool,
    /// Flash: `auto`, `on`, `off`, or `torch` (the light stays on before and while taking).
    pub flash: String,
    /// A RAW (DNG) file beside each photo, where the phone can (an [`Event::Raw`] follows each photo).
    pub raw: bool,
    /// Slow motion's rate: 120 or 240 a second.
    pub slow_fps: u32,
    /// Time-lapse: the milliseconds between pictures.
    pub lapse_every_ms: u32,
}

impl Open {
    /// As the shell's JSON.
    ///
    /// ```
    /// use plenty_shell::camera::Open;
    /// let o = Open { front: true, what: "photo".into(), place: (0, 10, 100, 200), frames: false, frame_gap_ms: 200,
    ///     quality: 92, ultra_hdr: false, extension: String::new(), video: "1080p".into(), faces: false, flash: "torch".into(),
    ///     raw: false, slow_fps: 120, lapse_every_ms: 1000 };
    /// let v: serde_json::Value = serde_json::from_str(&o.json()).unwrap();
    /// assert_eq!(v["facing"], "front");
    /// assert_eq!(v["h"], 200);
    /// assert_eq!(v["flash"], "torch");
    /// ```
    pub fn json(&self) -> String {
        serde_json::json!({
            "facing": if self.front { "front" } else { "back" },
            "use": self.what,
            "x": self.place.0, "y": self.place.1, "w": self.place.2, "h": self.place.3,
            "frames": self.frames,
            "frame_gap_ms": self.frame_gap_ms,
            "quality": self.quality,
            "ultra_hdr": self.ultra_hdr,
            "extension": self.extension,
            "video": self.video,
            "faces": self.faces,
            "flash": self.flash,
            "raw": self.raw,
            "slow_fps": self.slow_fps,
            "lapse_every_ms": self.lapse_every_ms,
        })
        .to_string()
    }
}

/// Pro's manual settings: None is Auto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manual {
    /// ISO.
    pub iso: Option<i32>,
    /// Shutter (ns).
    pub shutter_ns: Option<i64>,
    /// Focus (diopters; 0 is far).
    pub focus: Option<f32>,
    /// Camera2's white balance mode.
    pub awb: Option<i32>,
}

impl Manual {
    /// As the shell's JSON.
    ///
    /// ```
    /// use plenty_shell::camera::Manual;
    /// let m = Manual { iso: Some(400), ..Manual::default() };
    /// assert_eq!(m.json(), r#"{"iso":400}"#);
    /// ```
    pub fn json(&self) -> String {
        let mut o = serde_json::Map::new();
        if let Some(v) = self.iso {
            o.insert("iso".into(), v.into());
        }
        if let Some(v) = self.shutter_ns {
            o.insert("shutter_ns".into(), v.into());
        }
        if let Some(v) = self.focus {
            o.insert("focus".into(), f64::from(v).into());
        }
        if let Some(v) = self.awb {
            o.insert("awb".into(), v.into());
        }
        Value::Object(o).to_string()
    }
}

/// The camera's face finding: how many faces, and where the biggest is across (0 to 1), when known.
pub fn faces_from(line: &str) -> Option<(u32, Option<f32>)> {
    let mut p = line.split(' ');
    let n: i32 = p.next()?.parse().ok()?;
    let x: i32 = p.next()?.parse().ok()?;
    if n < 0 {
        return None;
    }
    Some((
        n as u32,
        (0..=1000).contains(&x).then_some(x as f32 / 1000.0),
    ))
}

/// Which way the phone points, from the shell's "azimuth pitch roll" (None before the first reading).
///
/// ```
/// assert_eq!(plenty_shell::camera::pointing_from("10 -2.5 1"), Some((10.0, -2.5, 1.0)));
/// assert_eq!(plenty_shell::camera::pointing_from("NaN NaN NaN"), None);
/// ```
pub fn pointing_from(line: &str) -> Option<(f32, f32, f32)> {
    let v: Vec<f32> = line.split(' ').filter_map(|x| x.parse().ok()).collect();
    match v.as_slice() {
        [a, p, r] if a.is_finite() && p.is_finite() && r.is_finite() => Some((*a, *p, *r)),
        _ => None,
    }
}

/// One lens (Plenty Core 0.34.0, CAM-01): a camera Android lists, or one lens of a logical camera (Android 9 and
/// newer), opened by its id with [`open_lens`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lens {
    /// Android's camera id.
    pub id: String,
    /// The logical camera it's opened through ("" for a camera Android lists on its own).
    pub of: String,
    /// One lens of a logical camera.
    pub physical: bool,
    /// `back`, `front` or `other`.
    pub facing: String,
    /// Focal length (mm).
    pub focal: f32,
    /// Field of view across (degrees; 0 when unknown).
    pub fov: f32,
    /// The lowest zoom ratio Android offers on it (below 1 when a logical camera reaches its ultra-wide by zoom).
    pub zoom_min: f32,
}

/// Reads the shell's lenses (anything missing is left at nothing; at most 32).
///
/// ```
/// use plenty_shell::camera::lenses_from;
/// let l = lenses_from(r#"[{"id":"0","of":"","physical":false,"facing":"back","focal":4.4,"fov":77.0,"zoom_min":0.5},
///     {"id":"2","of":"0","physical":true,"facing":"back","focal":1.9,"fov":120.0}]"#);
/// assert_eq!(l.len(), 2);
/// assert_eq!(l[1].of, "0");
/// assert_eq!(l[1].zoom_min, 1.0);
/// assert!(lenses_from("junk").is_empty());
/// ```
pub fn lenses_from(json: &str) -> Vec<Lens> {
    let Ok(Value::Array(a)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let text = |o: &Value, k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .take(16)
            .collect::<String>()
    };
    let num = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    a.iter()
        .take(32)
        .filter(|&o| !text(o, "id").is_empty())
        .map(|o| Lens {
            id: text(o, "id"),
            of: text(o, "of"),
            physical: o.get("physical").and_then(Value::as_bool).unwrap_or(false),
            facing: match text(o, "facing").as_str() {
                "" => "other".into(),
                f => f.into(),
            },
            focal: num(o, "focal"),
            fov: num(o, "fov"),
            zoom_min: match num(o, "zoom_min") {
                z if z > 0.0 => z,
                _ => 1.0,
            },
        })
        .collect()
}

/// How much `lens` shows compared with `main` as a zoom ratio (0.6 for an ultra-wide, 2 for a two-times lens), from
/// their fields of view; None when either isn't known.
///
/// ```
/// use plenty_shell::camera::{lens_zoom, Lens};
/// let main = Lens { fov: 77.0, ..Lens::default() };
/// let wide = Lens { fov: 120.0, ..Lens::default() };
/// let z = lens_zoom(&wide, &main).unwrap();
/// assert!((z - 0.46).abs() < 0.02, "{z}");
/// assert_eq!(lens_zoom(&Lens::default(), &main), None);
/// ```
pub fn lens_zoom(lens: &Lens, main: &Lens) -> Option<f32> {
    let half = |deg: f32| (deg.to_radians() / 2.0).tan();
    if !(1.0..179.0).contains(&lens.fov) || !(1.0..179.0).contains(&main.fov) {
        return None;
    }
    Some(half(main.fov) / half(lens.fov))
}

/// The colour of light at `kelvin` as red, green and blue from 0 to 1 (Tanner Helland's fit, 1000 K to 40000 K).
fn light_colour(kelvin: u32) -> (f32, f32, f32) {
    let t = kelvin.clamp(1000, 40000) as f64 / 100.0;
    let red = if t <= 66.0 {
        255.0
    } else {
        329.698_727_446 * (t - 60.0).powf(-0.133_204_759_2)
    };
    let green = if t <= 66.0 {
        99.470_802_586_1 * t.ln() - 161.119_568_166_1
    } else {
        288.122_169_528_3 * (t - 60.0).powf(-0.075_514_849_2)
    };
    let blue = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    let c = |v: f64| (v.clamp(0.0, 255.0) / 255.0) as f32;
    (c(red), c(green), c(blue))
}

/// Camera2's colour gains (red, green even, green odd, blue) that make light at `kelvin` white: Pro's Kelvin white
/// balance (Plenty Core 0.34.0, from Camera). Each is one over the light's colour, the strongest colour's gain 1 and
/// none above 8, as Camera2 expects (gains of at least 1).
///
/// ```
/// use plenty_shell::camera::wb_gains;
/// let warm = wb_gains(3000);
/// let cool = wb_gains(7500);
/// assert!(warm[3] > cool[3], "warm light needs more blue");
/// assert!(cool[0] > warm[0], "cool light needs more red");
/// assert_eq!(warm[1], warm[2]);
/// assert!(warm.iter().chain(cool.iter()).all(|g| (1.0..=8.0).contains(g)));
/// ```
pub fn wb_gains(kelvin: u32) -> [f32; 4] {
    let (r, g, b) = light_colour(kelvin);
    let top = r.max(g).max(b).max(1e-4);
    let gain = |v: f32| {
        if v <= 1e-4 {
            8.0
        } else {
            (top / v).clamp(1.0, 8.0)
        }
    };
    let green = gain(g);
    [gain(r), green, green, gain(b)]
}

/// The colour temperature closest to colour gains (to the nearest 100 K, 2000 K to 10000 K), on the same scale as
/// [`wb_gains`]: a temperature set with `white_balance` reads back as itself; the camera's own automatic gains (the
/// sensor's colours, not the screen's) read back as a rough guide only. None when the gains aren't known.
///
/// ```
/// use plenty_shell::camera::{kelvin_from_gains, wb_gains};
/// assert_eq!(kelvin_from_gains(wb_gains(4500)), Some(4500));
/// assert_eq!(kelvin_from_gains([-1.0, -1.0, -1.0, -1.0]), None);
/// ```
pub fn kelvin_from_gains(gains: [f32; 4]) -> Option<u32> {
    let [r, ge, go, b] = gains;
    let g = (ge + go) / 2.0;
    if r <= 0.0 || g <= 0.0 || b <= 0.0 {
        return None;
    }
    let (want_r, want_b) = ((r / g).ln(), (b / g).ln());
    (20..=100)
        .map(|h| h * 100)
        .map(|k| {
            let w = wb_gains(k);
            let d = ((w[0] / w[1]).ln() - want_r).powi(2) + ((w[3] / w[1]).ln() - want_b).powi(2);
            (k, d)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// What the camera used for the newest frame of the live picture (Pro's read-back, Plenty Core 0.34.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Used {
    /// The exposure time (ns).
    pub shutter_ns: Option<i64>,
    /// ISO.
    pub iso: Option<i32>,
    /// The colour gains (red, green, green, blue).
    pub gains: Option<[f32; 4]>,
    /// The colour temperature those gains are closest to.
    pub kelvin: Option<u32>,
    /// The focus (diopters; 0 is far).
    pub focus: Option<f32>,
}

impl Used {
    /// Reads the shell's "exposure_ns iso r g g b focus" (-1 for what isn't known).
    ///
    /// ```
    /// use plenty_shell::camera::Used;
    /// let u = Used::from_line("16666666 400 2.0 1.0 1.0 1.6 0.5").unwrap();
    /// assert_eq!(u.shutter_ns, Some(16_666_666));
    /// assert_eq!(u.iso, Some(400));
    /// assert!(u.kelvin.is_some());
    /// let none = Used::from_line("-1 -1 -1.0 -1.0 -1.0 -1.0 -1.0").unwrap();
    /// assert_eq!((none.shutter_ns, none.iso, none.gains, none.focus), (None, None, None, None));
    /// assert!(Used::from_line("junk").is_none());
    /// ```
    pub fn from_line(line: &str) -> Option<Used> {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() != 7 {
            return None;
        }
        let f = |i: usize| p.get(i).and_then(|x| x.parse::<f32>().ok());
        let shutter_ns = p.first()?.parse::<i64>().ok().filter(|n| *n > 0);
        let iso = p.get(1)?.parse::<i32>().ok().filter(|n| *n > 0);
        let gains = match (f(2), f(3), f(4), f(5)) {
            (Some(r), Some(ge), Some(go), Some(b))
                if r > 0.0 && ge > 0.0 && go > 0.0 && b > 0.0 =>
            {
                Some([r, ge, go, b])
            }
            _ => None,
        };
        let focus = f(6).filter(|x| *x >= 0.0);
        Some(Used {
            shutter_ns,
            iso,
            gains,
            kelvin: gains.and_then(kelvin_from_gains),
            focus,
        })
    }
}

/// How a long exposure is taken (Plenty Core 0.34.1, CAM-03): one real shutter time where the sensor allows, and a
/// stack only beyond that. Gives (each photo's exposure in ns, how many photos to stack): `total_ns` in one photo when
/// the sensor's longest exposure `max_ns` reaches it, otherwise photos of `max_ns` each, as few as add up to it.
/// `max_ns` of 0 or less (the sensor didn't say) stacks photos of 1/2 s, as before.
///
/// ```
/// use plenty_shell::camera::long_exposure;
/// // a 1 s exposure on a sensor that reaches 2 s: one real 1 s photo
/// assert_eq!(long_exposure(1_000_000_000, 2_000_000_000), (1_000_000_000, 1));
/// // 4 s on a sensor that reaches 1 s: four 1 s photos stacked
/// assert_eq!(long_exposure(4_000_000_000, 1_000_000_000), (1_000_000_000, 4));
/// ```
pub fn long_exposure(total_ns: i64, max_ns: i64) -> (i64, u32) {
    let step = if max_ns > 0 { max_ns } else { 500_000_000 };
    let total = total_ns.max(1);
    if total <= step {
        return (total, 1);
    }
    let count = total / step + i64::from(total % step != 0);
    (step, u32::try_from(count).unwrap_or(u32::MAX))
}

#[cfg(target_os = "android")]
pub use self::android::*;

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JByteArray, JObject, JString, JValue};

    use super::{lenses_from, wb_gains, Event, Facts, Frame, Lens, Manual, Open, Used};
    use crate::phone::{class, Phone};

    const CAMERA: &str = "org.plentysoftware.shell.camera.PlentyCamera";

    fn screen_call(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        args: &[JValue<'_, '_>],
    ) -> Result<(), String> {
        phone.with_screen(what, |env, a| {
            let cls = class(env, a, CAMERA)?;
            let mut all: Vec<JValue<'_, '_>> = vec![JValue::Object(a)];
            all.extend_from_slice(args);
            env.call_static_method(&cls, method, sig, &all)?;
            Ok(())
        })
    }

    fn plain_call(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        args: &[JValue<'_, '_>],
    ) -> Result<(), String> {
        phone.with(what, |env, c| {
            let cls = class(env, c, CAMERA)?;
            env.call_static_method(&cls, method, sig, args)?;
            Ok(())
        })
    }

    fn text_call(phone: &Phone, what: &str, method: &str) -> Option<String> {
        phone
            .with(what, |env, c| {
                let cls = class(env, c, CAMERA)?;
                let s = env
                    .call_static_method(&cls, method, "()Ljava/lang/String;", &[])?
                    .l()?;
                if s.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
    }

    /// Opens the camera under the screen (an [`Event::Opened`] follows).
    pub fn open(phone: &Phone, o: &Open) -> Result<(), String> {
        phone.with_screen("the camera couldn't open", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let j = env.new_string(o.json())?;
            env.call_static_method(
                &cls,
                "open",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(a), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Moves the picture.
    pub fn place(phone: &Phone, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
        screen_call(
            phone,
            "the picture couldn't move",
            "place",
            "(Landroid/app/Activity;IIII)V",
            &[
                JValue::Int(x),
                JValue::Int(y),
                JValue::Int(w),
                JValue::Int(h),
            ],
        )
    }

    /// Closes the camera.
    pub fn close(phone: &Phone) -> Result<(), String> {
        screen_call(
            phone,
            "the camera couldn't close",
            "close",
            "(Landroid/app/Activity;)V",
            &[],
        )
    }

    /// Takes a photo into `path` (an [`Event::Photo`] follows): mirrored as the screen showed it (selfies), with the
    /// place when given.
    pub fn take(
        phone: &Phone,
        path: &str,
        flash: &str,
        mirror: bool,
        place: Option<(f64, f64)>,
    ) -> Result<(), String> {
        let (lat, lon) = place.unwrap_or((f64::NAN, f64::NAN));
        phone.with_screen("the photo couldn't be taken", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let p = env.new_string(path)?;
            let f = env.new_string(flash)?;
            env.call_static_method(
                &cls,
                "take",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;ZDD)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&p),
                    JValue::Object(&f),
                    JValue::Bool(u8::from(mirror)),
                    JValue::Double(lat),
                    JValue::Double(lon),
                ],
            )?;
            Ok(())
        })
    }

    /// Takes a photo with its own exposure (Plenty Core 0.34.1, CAM-03): `shutter_ns` and `iso` (0: the ISO the live
    /// picture last used) for this photo only, then the camera goes back to what it was set to, so the live picture
    /// stays quick. An [`Event::Photo`] follows, as for [`take`]. Keep `shutter_ns` inside the sensor's range
    /// ([`super::long_exposure`] with the lens's longest exposure).
    #[allow(clippy::too_many_arguments)]
    pub fn take_exposed(
        phone: &Phone,
        path: &str,
        flash: &str,
        mirror: bool,
        place: Option<(f64, f64)>,
        shutter_ns: i64,
        iso: i32,
    ) -> Result<(), String> {
        let (lat, lon) = place.unwrap_or((f64::NAN, f64::NAN));
        phone.with_screen("the photo couldn't be taken", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let p = env.new_string(path)?;
            let f = env.new_string(flash)?;
            env.call_static_method(
                &cls,
                "takeExposed",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;ZDDJI)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&p),
                    JValue::Object(&f),
                    JValue::Bool(u8::from(mirror)),
                    JValue::Double(lat),
                    JValue::Double(lon),
                    JValue::Long(shutter_ns),
                    JValue::Int(iso),
                ],
            )?;
            Ok(())
        })
    }

    /// Starts or stops reading which way the phone points.
    pub fn sense(phone: &Phone, on: bool) -> Result<(), String> {
        phone.with("the phone's turn couldn't be read", |env, c| {
            let cls = class(env, c, CAMERA)?;
            env.call_static_method(
                &cls,
                "sense",
                "(Landroid/content/Context;Z)V",
                &[JValue::Object(c), JValue::Bool(u8::from(on))],
            )?;
            Ok(())
        })
    }

    /// Which way the phone points: (azimuth, pitch, roll) in degrees, once read.
    pub fn pointing(phone: &Phone) -> Option<(f32, f32, f32)> {
        text_call(phone, "the phone's turn couldn't be read", "pointing")
            .and_then(|s| super::pointing_from(&s))
    }

    /// Starts filming: into DCIM/Camera as `name`, or into `path` when a folder was chosen.
    pub fn record(phone: &Phone, name: &str, path: &str, sound: bool) -> Result<(), String> {
        phone.with_screen("filming couldn't start", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let n = env.new_string(name)?;
            let p = env.new_string(path)?;
            env.call_static_method(
                &cls,
                "record",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Z)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&n),
                    JValue::Object(&p),
                    JValue::Bool(u8::from(sound)),
                ],
            )?;
            Ok(())
        })
    }

    /// Starts filming as [`record`], with the sound from this microphone (Plenty Core 0.33.0). A Bluetooth headset
    /// is made the phone's call device for the filming (and let go after); one that isn't connected sends
    /// [`super::Event::VideoMicMissing`] and the phone's own records.
    pub fn record_with(
        phone: &Phone,
        name: &str,
        path: &str,
        sound: bool,
        mic: super::Mic,
    ) -> Result<(), String> {
        phone.with_screen("filming couldn't start", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let n = env.new_string(name)?;
            let p = env.new_string(path)?;
            let m = env.new_string(mic.id())?;
            env.call_static_method(
                &cls,
                "record",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&n),
                    JValue::Object(&p),
                    JValue::Bool(u8::from(sound)),
                    JValue::Object(&m),
                ],
            )?;
            Ok(())
        })
    }

    /// Pauses filming.
    pub fn pause(phone: &Phone) -> Result<(), String> {
        plain_call(phone, "filming couldn't pause", "pause", "()V", &[])
    }

    /// Carries on filming.
    pub fn resume(phone: &Phone) -> Result<(), String> {
        plain_call(phone, "filming couldn't carry on", "resume", "()V", &[])
    }

    /// Stops filming.
    pub fn stop(phone: &Phone) -> Result<(), String> {
        plain_call(phone, "filming couldn't stop", "stop", "()V", &[])
    }

    /// The torch.
    pub fn torch(phone: &Phone, on: bool) -> Result<(), String> {
        plain_call(
            phone,
            "the torch couldn't change",
            "torch",
            "(Z)V",
            &[JValue::Bool(u8::from(on))],
        )
    }

    /// The photo's flash (`auto`, `on`, `off`, `torch`), given to the camera as soon as it's chosen, so the shutter
    /// doesn't wait for it (Plenty Camera 0.21.1: 0.3 s on the first photo after a change).
    pub fn flash(phone: &Phone, mode: &str) -> Result<(), String> {
        phone.with("the flash couldn't change", |env, c| {
            let cls = class(env, c, CAMERA)?;
            let m = env.new_string(mode)?;
            env.call_static_method(
                &cls,
                "flash",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&m)],
            )?;
            Ok(())
        })
    }

    /// The zoom ratio.
    pub fn zoom(phone: &Phone, ratio: f32) -> Result<(), String> {
        plain_call(
            phone,
            "the zoom couldn't change",
            "zoom",
            "(F)V",
            &[JValue::Float(ratio)],
        )
    }

    /// The open camera's zoom range.
    pub fn zoom_range(phone: &Phone) -> (f32, f32) {
        let s = text_call(phone, "the zoom couldn't be read", "zoomRange").unwrap_or_default();
        let mut p = s.split(' ').filter_map(|x| x.parse::<f32>().ok());
        (p.next().unwrap_or(1.0), p.next().unwrap_or(1.0))
    }

    /// Focuses and meters at a spot (0 to 1 across and down the picture).
    pub fn focus(phone: &Phone, x: f32, y: f32) -> Result<(), String> {
        plain_call(
            phone,
            "the camera couldn't focus",
            "focus",
            "(FF)V",
            &[JValue::Float(x), JValue::Float(y)],
        )
    }

    /// Brightness: the exposure step.
    pub fn exposure(phone: &Phone, index: i32) -> Result<(), String> {
        plain_call(
            phone,
            "the brightness couldn't change",
            "exposure",
            "(I)V",
            &[JValue::Int(index)],
        )
    }

    /// Brightness's range and step.
    pub fn exposure_range(phone: &Phone) -> (i32, i32, f32) {
        let s = text_call(phone, "the brightness couldn't be read", "exposureRange")
            .unwrap_or_default();
        let p: Vec<&str> = s.split(' ').collect();
        let n = |i: usize| p.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        (n(0) as i32, n(1) as i32, n(2))
    }

    /// Pro's manual settings.
    pub fn manual(phone: &Phone, m: &Manual) -> Result<(), String> {
        phone.with("Pro couldn't change", |env, c| {
            let cls = class(env, c, CAMERA)?;
            let j = env.new_string(m.json())?;
            env.call_static_method(
                &cls,
                "manual",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Every lens on the phone, the lenses inside a logical camera included (Plenty Core 0.34.0, CAM-01).
    pub fn lenses(phone: &Phone) -> Vec<Lens> {
        let json = phone
            .with("the lenses couldn't be read", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let s = env
                    .call_static_method(
                        &cls,
                        "lenses",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(s)
            })
            .unwrap_or_default();
        lenses_from(&json)
    }

    /// Opens the camera as [`open`] does, on one lens by its id (Plenty Core 0.34.0, CAM-01): a camera Android lists
    /// on its own, or one lens of a logical camera through that camera (Android 9 and newer). An
    /// [`Event::OpenFailed`] follows when the phone won't open that lens: open the main camera and use the zoom.
    /// Time-lapse frames come from the logical camera.
    pub fn open_lens(phone: &Phone, o: &Open, lens: &Lens) -> Result<(), String> {
        let mut v: serde_json::Value = serde_json::from_str(&o.json())
            .map_err(|e| format!("the camera couldn't open ({e})"))?;
        if let Some(m) = v.as_object_mut() {
            m.insert("camera_id".into(), lens.id.clone().into());
            let of = if lens.physical {
                lens.of.clone()
            } else {
                String::new()
            };
            m.insert("camera_of".into(), of.into());
            if lens.facing == "front" || lens.facing == "back" {
                m.insert("facing".into(), lens.facing.clone().into());
            }
        }
        phone.with_screen("the camera couldn't open", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let j = env.new_string(v.to_string())?;
            env.call_static_method(
                &cls,
                "open",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(a), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Pro's white balance at a colour temperature (Plenty Core 0.34.0): `Some(kelvin)` turns the camera's own white
    /// balance off and makes light at that temperature white ([`super::wb_gains`]); None gives it back to the
    /// camera. Kept with Pro's manual settings and the exposure lock until changed or the camera closes.
    pub fn white_balance(phone: &Phone, kelvin: Option<u32>) -> Result<(), String> {
        let gains = kelvin
            .map(|k| {
                let g = wb_gains(k);
                format!("{} {} {} {}", g[0], g[1], g[2], g[3])
            })
            .unwrap_or_default();
        phone.with("the white balance couldn't change", |env, c| {
            let cls = class(env, c, CAMERA)?;
            let j = env.new_string(gains)?;
            env.call_static_method(
                &cls,
                "whiteBalance",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Holds the exposure where it is now, or lets the camera choose again (Plenty Core 0.34.0). No effect while
    /// Pro's ISO or shutter is set by hand.
    pub fn exposure_lock(phone: &Phone, on: bool) -> Result<(), String> {
        plain_call(
            phone,
            "the exposure couldn't be held",
            "exposureLock",
            "(Z)V",
            &[JValue::Bool(u8::from(on))],
        )
    }

    /// What the camera used for the newest frame: exposure, ISO, white balance and focus (Pro's read-back); None
    /// before the first frame.
    pub fn used(phone: &Phone) -> Option<Used> {
        text_call(phone, "the camera's values couldn't be read", "used")
            .and_then(|s| Used::from_line(&s))
    }

    /// Faces found now (see [`super::faces_from`]).
    pub fn faces(phone: &Phone) -> Option<(u32, Option<f32>)> {
        text_call(phone, "faces couldn't be read", "faces").and_then(|s| super::faces_from(&s))
    }

    /// The next thing that happened.
    pub fn event(phone: &Phone) -> Option<Event> {
        text_call(phone, "the camera couldn't be read", "event").and_then(|s| Event::from_line(&s))
    }

    /// The newest grey frame since the last ask.
    pub fn frame(phone: &Phone) -> Option<Frame> {
        let bytes = phone
            .with("a frame couldn't be read", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let a = env
                    .call_static_method(&cls, "takeFrame", "()[B", &[])?
                    .l()?;
                if a.is_null() {
                    return Ok(None);
                }
                Ok(Some(env.convert_byte_array(JByteArray::from(a))?))
            })
            .ok()
            .flatten()?;
        let size = text_call(phone, "a frame couldn't be read", "frameSize")?;
        let p: Vec<usize> = size.split(' ').filter_map(|x| x.parse().ok()).collect();
        let (w, h, turn) = (*p.first()?, *p.get(1)?, *p.get(2)? as u32);
        (w * h == bytes.len()).then_some(Frame {
            w,
            h,
            luma: bytes,
            turn,
        })
    }

    /// What the phone's cameras can do.
    pub fn facts(phone: &Phone) -> Facts {
        phone
            .with("the camera's facts couldn't be read", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let s = env
                    .call_static_method(
                        &cls,
                        "facts",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(Facts::from_json(&s))
            })
            .unwrap_or_default()
    }

    /// The phone maker's modes on the back camera ("night", "portrait"), once a camera has opened with one asked.
    pub fn own_modes(phone: &Phone) -> Vec<String> {
        text_call(phone, "the phone's modes couldn't be read", "ownModes")
            .map(|s| {
                s.split(' ')
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn ctx_text_call(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        texts: &[&str],
    ) -> Result<Option<String>, String> {
        phone.with(what, |env, c| {
            let cls = class(env, c, CAMERA)?;
            let mut held: Vec<JObject<'_>> = Vec::new();
            for t in texts {
                held.push(env.new_string(t)?.into());
            }
            let mut args: Vec<JValue<'_, '_>> = vec![JValue::Object(c)];
            for h in &held {
                args.push(JValue::Object(h));
            }
            let r = env.call_static_method(&cls, method, sig, &args)?.l()?;
            if r.is_null() {
                return Ok(None);
            }
            let s: String = env.get_string(&JString::from(r))?.into();
            Ok(Some(s))
        })
    }

    /// Saves a finished file into DCIM/Camera, or the chosen folder (`tree`, "" for none): its address.
    pub fn save(phone: &Phone, path: &str, name: &str, mime: &str, tree: &str) -> Option<String> {
        ctx_text_call(
            phone,
            "the picture couldn't be saved",
            "save",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            &[path, name, mime, tree],
        )
        .ok()
        .flatten()
    }

    /// Turns a JPEG into a HEIC (Android 9 and later; upright, `quality` 50 to 100, as Plenty Camera 0.3.3): false if
    /// it couldn't, and the JPEG is kept.
    pub fn heic(phone: &Phone, from: &str, to: &str, quality: i32) -> bool {
        phone
            .with("the HEIC couldn't be made", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let (f, t) = (env.new_string(from)?, env.new_string(to)?);
                env.call_static_method(
                    &cls,
                    "heic",
                    "(Ljava/lang/String;Ljava/lang/String;I)Z",
                    &[JValue::Object(&f), JValue::Object(&t), JValue::Int(quality)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Whether a chosen folder is still ours to write to.
    pub fn folder_ok(phone: &Phone, tree: &str) -> bool {
        phone
            .with("the folder couldn't be checked", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let t = env.new_string(tree)?;
                env.call_static_method(
                    &cls,
                    "folderOk",
                    "(Landroid/content/Context;Ljava/lang/String;)Z",
                    &[JValue::Object(c), JValue::Object(&t)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Copies a saved picture's bytes into `path`: how many, or None.
    pub fn copy_out(phone: &Phone, uri: &str, path: &str) -> Option<u64> {
        phone
            .with("the picture couldn't be copied", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let u = env.new_string(uri)?;
                let p = env.new_string(path)?;
                env.call_static_method(
                    &cls,
                    "copyOut",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)J",
                    &[JValue::Object(c), JValue::Object(&u), JValue::Object(&p)],
                )?
                .j()
            })
            .ok()
            .and_then(|n| u64::try_from(n).ok())
    }

    /// Answers the app that asked for a photo or video with the file at `path` (empty: backed out), then closes.
    pub fn answer(phone: &Phone, path: &str, saved: &str) -> Result<(), String> {
        phone.with_screen("the answer couldn't be given", |env, a| {
            let cls = class(env, a, CAMERA)?;
            let p = env.new_string(path)?;
            let s = env.new_string(saved)?;
            env.call_static_method(
                &cls,
                "answer",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(a), JValue::Object(&p), JValue::Object(&s)],
            )?;
            Ok(())
        })
    }

    /// Takes a saved picture out of the camera folder.
    pub fn delete(phone: &Phone, uri: &str) -> bool {
        phone
            .with("the picture couldn't be deleted", |env, c| {
                let cls = class(env, c, CAMERA)?;
                let u = env.new_string(uri)?;
                env.call_static_method(
                    &cls,
                    "delete",
                    "(Landroid/content/Context;Ljava/lang/String;)Z",
                    &[JValue::Object(c), JValue::Object(&u)],
                )?
                .z()
            })
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_long_exposure_is_one_real_photo_where_the_sensor_allows() {
        assert_eq!(long_exposure(250_000_000, 1_000_000_000), (250_000_000, 1));
        assert_eq!(
            long_exposure(1_000_000_000, 1_000_000_000),
            (1_000_000_000, 1)
        );
        assert_eq!(
            long_exposure(1_500_000_000, 1_000_000_000),
            (1_000_000_000, 2)
        );
        // the sensor didn't say: half-second photos, as before
        assert_eq!(long_exposure(2_000_000_000, 0), (500_000_000, 4));
        assert_eq!(long_exposure(0, 1_000_000_000), (1, 1));
    }

    #[test]
    fn lines_read_as_the_java_writes_them() {
        assert_eq!(Event::from_line("open"), Some(Event::Opened));
        assert_eq!(
            Event::from_line("video-saved content://media/1"),
            Some(Event::VideoSaved("content://media/1".into()))
        );
        assert_eq!(Event::from_line("turned 90"), Some(Event::Turned(90)));
        assert_eq!(Event::from_line("turned 45"), None);
        assert_eq!(Event::from_line("photo"), None);
        assert_eq!(Event::from_line("video-time x"), None);
        assert_eq!(faces_from("2 500"), Some((2, Some(0.5))));
        assert_eq!(faces_from("0 -1"), Some((0, None)));
        assert_eq!(faces_from("-1 -1"), None);
    }

    #[test]
    fn frames_turn_upright() {
        // 3 wide, 2 high: 1 2 3 / 4 5 6
        let f = Frame {
            w: 3,
            h: 2,
            luma: vec![1, 2, 3, 4, 5, 6],
            turn: 90,
        };
        let u = f.upright();
        assert_eq!((u.w, u.h), (2, 3));
        assert_eq!(u.luma, vec![4, 1, 5, 2, 6, 3]);
        let half = Frame {
            turn: 180,
            ..f.clone()
        }
        .upright();
        assert_eq!(half.luma, vec![6, 5, 4, 3, 2, 1]);
        let back = Frame {
            turn: 270,
            ..f.clone()
        }
        .upright();
        assert_eq!(back.luma, vec![3, 6, 2, 5, 1, 4]);
        let bad = Frame {
            w: 9,
            h: 9,
            luma: vec![1],
            turn: 90,
        };
        assert_eq!(bad.upright(), bad);
    }

    #[test]
    fn facts_with_two_cameras() {
        let f = Facts::from_json(
            r#"{"sdk":36,"cameras":[{"id":"0","facing":"back","focal":6.8,"sensor_w":9.8,"sensor_h":7.3,"raw":true,
            "videos":["4k","1080p"],"slow":[120,240],"zoom_min":0.5,"zoom_max":20,"iso_min":50,"iso_max":6400,
            "shutter_min":10000,"shutter_max":1000000000},{"id":"1","facing":"front"}]}"#,
        );
        let b = f.back().unwrap();
        assert!(b.raw && !b.manual);
        assert_eq!(b.slow, vec![120, 240]);
        assert_eq!(b.zoom, (0.5, 20.0));
        assert_eq!(f.front().unwrap().id, "1");
        assert_eq!(f.front().unwrap().zoom, (0.1, 1.0));
    }
}
