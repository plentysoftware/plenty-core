//! The shared map (Plenty Refuel and Plenty Find; Declan's yes to MapLibre, family answer 59): MapLibre Native in the
//! shell's own small library (`android-map`, `PlentyMap`), which an app that shows a map adds to its Gradle build, as
//! the camera's. The map sits under the app's Rust screen (see-through there: `PlentyWindow.see-through`, the
//! `PinMap` piece on top); Rust hands it the style, the pins as GeoJSON (`plenty_ui::pins`), the person's dot, and
//! the gestures `PinMap` takes; it hands back what happened as lines (`plenty_ui::pins::MapEvent::from_line`).
//!
//! The person's position goes to the map on the phone only (the dot); the map fetches tiles by tile number from the
//! style's server (Plenty Connect's, or OpenFreeMap), as every map does, and nothing else.

#[cfg(target_os = "android")]
pub use self::android::*;

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use crate::phone::{class, Phone};

    const MAP: &str = "org.plentysoftware.shell.map.PlentyMap";

    fn call(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        args: &[JValue<'_, '_>],
    ) -> Result<(), String> {
        phone.with_screen(what, |env, a| {
            let cls = class(env, a, MAP)?;
            let mut all: Vec<JValue<'_, '_>> = vec![JValue::Object(a)];
            all.extend_from_slice(args);
            env.call_static_method(&cls, method, sig, &all)?;
            Ok(())
        })
    }

    /// Opens the map under the screen with a style address, centred on a point (a `ready` line follows).
    pub fn open(phone: &Phone, style: &str, lat: f64, lon: f64, zoom: f64) -> Result<(), String> {
        phone.with_screen("the map couldn't open", |env, a| {
            let cls = class(env, a, MAP)?;
            let s = env.new_string(style)?;
            env.call_static_method(
                &cls,
                "open",
                "(Landroid/app/Activity;Ljava/lang/String;DDD)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&s),
                    JValue::Double(lat),
                    JValue::Double(lon),
                    JValue::Double(zoom),
                ],
            )?;
            Ok(())
        })
    }

    /// Colours the map's water, parks and roads over the style's own (Plenty Core 0.34.0, FIND-05):
    /// `plenty_ui::pins::map_colours(dark)` gives the family's rules ("" for the style's own colours). Kept for every
    /// style loaded after, so call it before or after [`open`].
    pub fn recolour(phone: &Phone, rules: &str) -> Result<(), String> {
        phone.with_screen("the map's colours couldn't change", |env, a| {
            let cls = class(env, a, MAP)?;
            let r = env.new_string(rules)?;
            env.call_static_method(
                &cls,
                "recolour",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(a), JValue::Object(&r)],
            )?;
            Ok(())
        })
    }

    /// Where the map goes on screen, in pixels.
    pub fn place(phone: &Phone, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
        call(
            phone,
            "the map couldn't move",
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

    /// Closes the map.
    pub fn close(phone: &Phone) -> Result<(), String> {
        call(
            phone,
            "the map couldn't close",
            "close",
            "(Landroid/app/Activity;)V",
            &[],
        )
    }

    /// Puts the pins on (GeoJSON from `plenty_ui::pins::geojson`), with the pin colours (0xRRGGBB).
    pub fn pins(phone: &Phone, geojson: &str, accent: u32, on_accent: u32) -> Result<(), String> {
        phone.with_screen("the pins couldn't show", |env, a| {
            let cls = class(env, a, MAP)?;
            let g = env.new_string(geojson)?;
            env.call_static_method(
                &cls,
                "pins",
                "(Landroid/app/Activity;Ljava/lang/String;II)V",
                &[
                    JValue::Object(a),
                    JValue::Object(&g),
                    JValue::Int(accent as i32),
                    JValue::Int(on_accent as i32),
                ],
            )?;
            Ok(())
        })
    }

    fn json_call(phone: &Phone, method: &str, geojson: &str, why: &str) -> Result<(), String> {
        phone.with_screen(why, |env, a| {
            let cls = class(env, a, MAP)?;
            let g = env.new_string(geojson)?;
            env.call_static_method(
                &cls,
                method,
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(a), JValue::Object(&g)],
            )?;
            Ok(())
        })
    }

    /// People's round pins (Plenty Find): `plenty_ui::pins::people_geojson`. Never clustered; a tap gives `pin <id>`.
    pub fn people(phone: &Phone, geojson: &str) -> Result<(), String> {
        json_call(phone, "people", geojson, "the people couldn't show")
    }

    /// Circles for places and areas: `plenty_ui::pins::circles_geojson`.
    pub fn circles(phone: &Phone, geojson: &str) -> Result<(), String> {
        json_call(phone, "circles", geojson, "the circles couldn't show")
    }

    /// The person's dot (none: hidden).
    pub fn me(phone: &Phone, at: Option<(f64, f64)>) -> Result<(), String> {
        let (lat, lon, on) = at.map_or((0.0, 0.0, false), |(a, b)| (a, b, true));
        call(
            phone,
            "the map couldn't show where you are",
            "me",
            "(Landroid/app/Activity;DDZ)V",
            &[
                JValue::Double(lat),
                JValue::Double(lon),
                JValue::Bool(u8::from(on)),
            ],
        )
    }

    /// Moves the view (Go to my location, a station chosen from a list).
    pub fn go(phone: &Phone, lat: f64, lon: f64, zoom: f64) -> Result<(), String> {
        call(
            phone,
            "the map couldn't move",
            "go",
            "(Landroid/app/Activity;DDD)V",
            &[
                JValue::Double(lat),
                JValue::Double(lon),
                JValue::Double(zoom),
            ],
        )
    }

    /// A drag from `PinMap`, in pixels.
    pub fn drag(phone: &Phone, dx: f32, dy: f32) -> Result<(), String> {
        call(
            phone,
            "the map couldn't move",
            "drag",
            "(Landroid/app/Activity;FF)V",
            &[JValue::Float(dx), JValue::Float(dy)],
        )
    }

    /// A pinch from `PinMap`: scale by `factor` about (x, y) in pixels.
    pub fn zoom(phone: &Phone, factor: f32, x: f32, y: f32) -> Result<(), String> {
        call(
            phone,
            "the map couldn't zoom",
            "zoom",
            "(Landroid/app/Activity;FFF)V",
            &[JValue::Float(factor), JValue::Float(x), JValue::Float(y)],
        )
    }

    /// A tap from `PinMap` at (x, y) in pixels: a `pin <id>`, `cluster` or `empty` line follows.
    pub fn tap(phone: &Phone, x: f32, y: f32) -> Result<(), String> {
        call(
            phone,
            "the map couldn't answer",
            "tap",
            "(Landroid/app/Activity;FF)V",
            &[JValue::Float(x), JValue::Float(y)],
        )
    }

    /// The next line from the map, if any.
    pub fn event(phone: &Phone) -> Option<String> {
        phone
            .with("the map's news", |env, c| {
                let cls = class(env, c, MAP)?;
                let s = env
                    .call_static_method(&cls, "event", "()Ljava/lang/String;", &[])?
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
}
