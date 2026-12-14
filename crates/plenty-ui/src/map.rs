//! The map point picker's rules (`MapPicker`; Plenty Core branch `weather-core`, Weather handover §6.5 and §12 item
//! 4; Plants and Find later): a raster tile map (OpenStreetMap's, fetched and kept by `plenty_sync::tiles`) that
//! drags and pinches, where a tap drops a pin. The maths is Web Mercator, as every tile server uses: which tiles
//! cover the screen and where, where a tap is on Earth, where the pin is on screen. The Slint piece only draws it.
//!
//! ```
//! use plenty_ui::map::MapView;
//! let mut m = MapView::new(-35.28, 149.13, 12.0, 400.0, 600.0);
//! let (lat, lon) = m.tap(200.0, 300.0);
//! assert!((lat + 19.31).abs() < 1e-6 && (lon - 146.73).abs() < 1e-6, "the middle is the centre");
//! assert_eq!(m.pin_on_screen(), Some((200.0, 300.0)));
//! assert_eq!(plenty_ui::map::coords(lat, lon), "−35.28, 149.13");
//! ```

use std::f64::consts::PI;

use crate::words::fill;

/// A tile's size in pixels at its own zoom.
pub const TILE: f64 = 256.0;
/// The farthest out the picker goes.
pub const MIN_ZOOM: f64 = 2.0;
/// The closest in (OpenStreetMap's tiles stop at 19).
pub const MAX_ZOOM: f64 = 19.0;
/// The farthest north or south Web Mercator draws.
pub const MAX_LAT: f64 = 85.051_128_78;

/// Where a point is on the whole world's picture at `zoom`, in pixels.
pub fn world(lat: f64, lon: f64, zoom: f64) -> (f64, f64) {
    let size = TILE * 2f64.powf(zoom);
    let lat = lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    let x = (lon + 180.0) / 360.0 * size;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0 * size;
    (x, y)
}

/// The point at pixel `(x, y)` of the world's picture at `zoom`: (latitude, longitude), longitude kept to ±180.
pub fn lat_lon(x: f64, y: f64, zoom: f64) -> (f64, f64) {
    let size = TILE * 2f64.powf(zoom);
    let lon = (x / size * 360.0 - 180.0).rem_euclid(360.0);
    let lon = if lon > 180.0 { lon - 360.0 } else { lon };
    let n = PI * (1.0 - 2.0 * y / size);
    let lat = n.sinh().atan().to_degrees().clamp(-MAX_LAT, MAX_LAT);
    (lat, lon)
}

/// A point as shown and copied: two decimals, a true minus sign ("−35.28, 149.10").
pub fn coords(lat: f64, lon: f64) -> String {
    let f = |v: f64| {
        let s = format!("{:.2}", v);
        match s.strip_prefix('-') {
            Some(rest) if rest.chars().any(|c| c != '0' && c != '.') => format!("−{rest}"),
            Some(rest) => rest.to_string(),
            None => s,
        }
    };
    format!("{}, {}", f(lat), f(lon))
}

/// The bottom card's line under the place's name ("−35.28, 149.10 · tap the map to move the pin").
pub fn pin_line(lat: f64, lon: f64) -> String {
    fill("plenty_core_map_pin_line", &[&coords(lat, lon)])
}

/// One tile to draw: which (z, x, y) and where its top-left corner goes on screen, and its size there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileAt {
    /// Its zoom.
    pub z: u8,
    /// Its column (wrapped around the world).
    pub x: u32,
    /// Its row.
    pub y: u32,
    /// Its left edge on screen.
    pub left: f64,
    /// Its top edge on screen.
    pub top: f64,
    /// Its width and height on screen.
    pub size: f64,
}

/// What the map shows: its centre, its zoom (fractional while pinching), its size on screen and the pin.
#[derive(Debug, Clone, PartialEq)]
pub struct MapView {
    /// The centre's latitude.
    pub lat: f64,
    /// The centre's longitude.
    pub lon: f64,
    /// The zoom, [`MIN_ZOOM`] to [`MAX_ZOOM`].
    pub zoom: f64,
    /// Its width on screen.
    pub width: f64,
    /// Its height on screen.
    pub height: f64,
    /// The pin, once dropped.
    pub pin: Option<(f64, f64)>,
}

impl MapView {
    /// A map centred on a point.
    pub fn new(lat: f64, lon: f64, zoom: f64, width: f64, height: f64) -> MapView {
        let mut m = MapView {
            lat: 0.0,
            lon: 0.0,
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            width: width.max(1.0),
            height: height.max(1.0),
            pin: None,
        };
        m.centre_on(lat, lon);
        m
    }

    /// Moves the centre to a point (a search result, the place showing).
    pub fn centre_on(&mut self, lat: f64, lon: f64) {
        if lat.is_finite() && lon.is_finite() {
            let (x, y) = world(lat, lon, self.zoom);
            let (a, b) = lat_lon(x, y, self.zoom);
            self.lat = a;
            self.lon = b;
        }
    }

    /// The map's new size on screen.
    pub fn resize(&mut self, width: f64, height: f64) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
    }

    fn origin(&self) -> (f64, f64) {
        let (cx, cy) = world(self.lat, self.lon, self.zoom);
        (cx - self.width / 2.0, cy - self.height / 2.0)
    }

    /// A drag by `(dx, dy)` on screen: the map follows the finger.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        let (cx, cy) = world(self.lat, self.lon, self.zoom);
        let size = TILE * 2f64.powf(self.zoom);
        let y = (cy - dy).clamp(0.0, size);
        let (lat, lon) = lat_lon(cx - dx, y, self.zoom);
        self.lat = lat;
        self.lon = lon;
    }

    /// Zooms by `factor` (a pinch's scale, 2 for one step in), keeping the point under `(x, y)` on screen where it is.
    pub fn zoom_by(&mut self, factor: f64, x: f64, y: f64) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let (ox, oy) = self.origin();
        let (lat, lon) = lat_lon(ox + x, oy + y, self.zoom);
        self.zoom = (self.zoom + factor.log2()).clamp(MIN_ZOOM, MAX_ZOOM);
        let (px, py) = world(lat, lon, self.zoom);
        let (cx, cy) = (px - x + self.width / 2.0, py - y + self.height / 2.0);
        let (a, b) = lat_lon(cx, cy, self.zoom);
        self.lat = a;
        self.lon = b;
    }

    /// The point at `(x, y)` on screen.
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let (ox, oy) = self.origin();
        lat_lon(ox + x, oy + y, self.zoom)
    }

    /// A tap at `(x, y)`: drops the pin there and gives its point.
    pub fn tap(&mut self, x: f64, y: f64) -> (f64, f64) {
        let p = self.at(x, y);
        self.pin = Some(p);
        p
    }

    /// Where a point is on screen (it may be off the screen).
    pub fn on_screen(&self, lat: f64, lon: f64) -> (f64, f64) {
        let (ox, oy) = self.origin();
        let size = TILE * 2f64.powf(self.zoom);
        let (x, y) = world(lat, lon, self.zoom);
        // the nearest copy of the world, sideways
        let mut sx = x - ox;
        while sx < -size / 2.0 {
            sx += size;
        }
        while sx > size / 2.0 + self.width {
            sx -= size;
        }
        (sx, y - oy)
    }

    /// Where the pin is on screen, when there is one.
    pub fn pin_on_screen(&self) -> Option<(f64, f64)> {
        self.pin.map(|(a, b)| self.on_screen(a, b))
    }

    /// The tile zoom drawn now: the whole zoom below, scaled up to fill.
    pub fn tile_zoom(&self, max_zoom: u8) -> u8 {
        (self.zoom.floor() as u8).min(max_zoom)
    }

    /// The tiles that cover the screen, with where each goes, for tiles up to `max_zoom`.
    pub fn tiles(&self, max_zoom: u8) -> Vec<TileAt> {
        let z = self.tile_zoom(max_zoom);
        let n = 1i64 << z;
        let scale = 2f64.powf(self.zoom - f64::from(z));
        let size = TILE * scale;
        let (ox, oy) = self.origin();
        let first_x = (ox / size).floor() as i64;
        let first_y = (oy / size).floor() as i64;
        let last_x = ((ox + self.width) / size).floor() as i64;
        let last_y = ((oy + self.height) / size).floor() as i64;
        let mut out = Vec::new();
        for ty in first_y..=last_y {
            if ty < 0 || ty >= n {
                continue;
            }
            for tx in first_x..=last_x {
                out.push(TileAt {
                    z,
                    x: tx.rem_euclid(n) as u32,
                    y: ty as u32,
                    left: tx as f64 * size - ox,
                    top: ty as f64 * size - oy,
                    size,
                });
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn there_and_back() {
        for (lat, lon) in [(-35.28, 149.13), (51.5, -0.12), (0.0, 0.0), (85.0, 179.9)] {
            for z in [2.0, 9.5, 17.0] {
                let (x, y) = world(lat, lon, z);
                let (a, b) = lat_lon(x, y, z);
                assert!(near(a, lat) && near(b, lon), "{lat},{lon} at {z}");
            }
        }
        // the world's middle at zoom 0 is the tile's middle
        assert_eq!(world(0.0, 0.0, 0.0), (128.0, 128.0));
    }

    #[test]
    fn drag_and_zoom_keep_the_finger_on_its_spot() {
        let mut m = MapView::new(-35.28, 149.13, 10.0, 400.0, 800.0);
        let spot = m.at(100.0, 100.0);
        m.drag(50.0, -30.0);
        let moved = m.at(150.0, 70.0);
        assert!(near(spot.0, moved.0) && near(spot.1, moved.1));
        let spot = m.at(300.0, 500.0);
        m.zoom_by(2.0, 300.0, 500.0);
        assert!(near(m.zoom, 11.0));
        let after = m.at(300.0, 500.0);
        assert!(near(spot.0, after.0) && near(spot.1, after.1));
        m.zoom_by(1e9, 0.0, 0.0);
        assert_eq!(m.zoom, MAX_ZOOM);
        m.zoom_by(f64::NAN, 0.0, 0.0);
        m.zoom_by(1e-9, 0.0, 0.0);
        assert_eq!(m.zoom, MIN_ZOOM);
    }

    #[test]
    fn tiles_cover_the_screen() {
        let m = MapView::new(-35.28, 149.13, 12.4, 400.0, 800.0);
        let t = m.tiles(19);
        assert!(!t.is_empty());
        assert!(t.iter().all(|t| t.z == 12));
        let left = t.iter().map(|t| t.left).fold(f64::INFINITY, f64::min);
        let top = t.iter().map(|t| t.top).fold(f64::INFINITY, f64::min);
        let right = t
            .iter()
            .map(|t| t.left + t.size)
            .fold(f64::NEG_INFINITY, f64::max);
        let bottom = t
            .iter()
            .map(|t| t.top + t.size)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(left <= 0.0 && top <= 0.0 && right >= 400.0 && bottom >= 800.0);
        // tiles stop at the server's closest zoom and scale up past it
        let close = MapView::new(0.0, 0.0, 19.0, 100.0, 100.0);
        assert!(close
            .tiles(17)
            .iter()
            .all(|t| t.z == 17 && t.size == 1024.0));
        // across the date line the columns wrap
        let wrap = MapView::new(0.0, 180.0, 3.0, 600.0, 200.0);
        assert!(wrap.tiles(19).iter().all(|t| t.x < 8));
    }

    #[test]
    fn words() {
        assert_eq!(coords(-0.001, 0.0), "0.00, 0.00");
        assert_eq!(coords(-35.276, 149.1), "−35.28, 149.10");
        assert_eq!(
            pin_line(-35.28, 149.1),
            "−35.28, 149.10 · tap the map to move the pin"
        );
    }
}
