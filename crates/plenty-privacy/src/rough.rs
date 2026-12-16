//! Rough location for outside services (`plenty_rough_location`, on to start; Weather and Refuel): anything sent to
//! a service outside the household uses a place rounded to a grid of 0.01 degrees, about 1.1 km north to south (a
//! suburb), never the house. The household's own Plenty Connect isn't an outside service.
//!
//! ```
//! use plenty_privacy::rough::rough;
//! assert_eq!(rough(-33.868_820, 151.209_296), (-33.87, 151.21));
//! ```

/// The grid, in degrees.
pub const GRID: f64 = 0.01;

/// `(lat, lon)` rounded to the grid (kept within the world; not-a-number becomes 0).
pub fn rough(lat: f64, lon: f64) -> (f64, f64) {
    let round = |v: f64, limit: f64| {
        if !v.is_finite() {
            return 0.0;
        }
        let r = (v.clamp(-limit, limit) / GRID).round() * GRID;
        // two places, so 151.21000000000001 doesn't go out
        (r * 100.0).round() / 100.0
    };
    (round(lat, 90.0), round(lon, 180.0))
}

/// The place to send: rounded when the switch is on, else as it is.
///
/// ```
/// use plenty_privacy::rough::for_outside;
/// assert_eq!(for_outside(true, -27.470_1, 153.021), (-27.47, 153.02));
/// assert_eq!(for_outside(false, -27.470_1, 153.021), (-27.470_1, 153.021));
/// ```
pub fn for_outside(rough_on: bool, lat: f64, lon: f64) -> (f64, f64) {
    if rough_on {
        rough(lat, lon)
    } else {
        (lat, lon)
    }
}

/// A rounded coordinate as text for an address ("-33.87"), with no trailing digits.
///
/// ```
/// assert_eq!(plenty_privacy::rough::text(-33.87), "-33.87");
/// assert_eq!(plenty_privacy::rough::text(151.2), "151.2");
/// ```
pub fn text(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn rounding_is_to_the_grid_and_stays_in_the_world() {
        assert_eq!(rough(90.4, 200.0), (90.0, 180.0));
        assert_eq!(rough(f64::NAN, f64::INFINITY), (0.0, 0.0));
        let (a, b) = rough(-12.345_678, 130.844_9);
        assert_eq!((a, b), (-12.35, 130.84));
        // never further than half a grid square from the real place
        for i in 0..1000 {
            let lat = -45.0 + f64::from(i) * 0.0731;
            let (r, _) = rough(lat, 0.0);
            assert!((r - lat).abs() <= GRID / 2.0 + 1e-9);
        }
        assert_eq!(text(-0.001), "0");
        assert_eq!(text(10.0), "10");
    }
}
