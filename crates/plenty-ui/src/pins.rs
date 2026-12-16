//! The shared map's rules (Plenty Refuel handover §12.1 item 1, Declan's yes to MapLibre, family answer 59; built
//! once for Plenty Refuel and Plenty Find). The map itself is MapLibre Native in the shell (`plenty_shell::map`,
//! library `android-map`), drawn under the see-through Rust screen; this is what it's told and what it shows:
//!
//! - **Where tiles come from:** the household's Plenty Connect maps when the server offers a style, else
//!   OpenFreeMap (no key, no account). Never `tile.openstreetmap.org`.
//! - **Labelled pins:** a pill with words ("196.9"); a **best** pin in the accent with a star (the cheapest in view);
//!   the **chosen** pin with a white ring. MapLibre clusters them when zoomed out (a round count).
//! - **The credit line** ("© OpenStreetMap contributors · OpenFreeMap"), always shown on the map.
//!
//! ```
//! use plenty_ui::pins::{Pin, Tiles, geojson, credit};
//! let p = Pin::new("qld:1", -19.255, 146.745, "196.9").best();
//! let j = geojson(&[p], Some("qld:1"));
//! assert!(j.contains("\"best\":true") && j.contains("\"chosen\":true"));
//! assert_eq!(credit(&Tiles::OpenFreeMap), "© OpenStreetMap contributors · OpenFreeMap");
//! ```

use serde_json::{json, Value};

/// Where the map's tiles come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tiles {
    /// OpenFreeMap's public styles (no key).
    OpenFreeMap,
    /// The household's Plenty Connect server: its style address and its credit line.
    Server {
        /// The style's address.
        style: String,
        /// The credit the server gives.
        credit: String,
    },
}

/// OpenFreeMap's light style.
pub const OPENFREEMAP_LIGHT: &str = "https://tiles.openfreemap.org/styles/liberty";
/// OpenFreeMap's dark style.
pub const OPENFREEMAP_DARK: &str = "https://tiles.openfreemap.org/styles/dark";

/// The style address for the map: the server's, else OpenFreeMap's light or dark (Map style follows the theme).
pub fn style(tiles: &Tiles, dark: bool) -> String {
    match tiles {
        Tiles::Server { style, .. } => style.clone(),
        Tiles::OpenFreeMap if dark => OPENFREEMAP_DARK.to_string(),
        Tiles::OpenFreeMap => OPENFREEMAP_LIGHT.to_string(),
    }
}

/// The credit line on the map.
pub fn credit(tiles: &Tiles) -> String {
    match tiles {
        Tiles::Server { credit, .. } if !credit.trim().is_empty() => credit.clone(),
        _ => "© OpenStreetMap contributors · OpenFreeMap".to_string(),
    }
}

/// A labelled pin.
#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    /// The app's id for it (handed back when it's tapped).
    pub id: String,
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
    /// The words in its pill ("196.9", "350").
    pub label: String,
    /// The best one (accent pill with a star).
    pub best: bool,
    /// What a screen reader says ("Puma Bohle Plains, 196.9").
    pub spoken: String,
}

impl Pin {
    /// A plain pin.
    pub fn new(id: &str, lat: f64, lon: f64, label: &str) -> Pin {
        Pin {
            id: id.into(),
            lat,
            lon,
            label: label.into(),
            best: false,
            spoken: label.into(),
        }
    }

    /// Marks it the best.
    pub fn best(mut self) -> Pin {
        self.best = true;
        self
    }

    /// What a screen reader hears.
    pub fn spoken(mut self, s: &str) -> Pin {
        self.spoken = s.into();
        self
    }
}

/// The pins as the GeoJSON the map's clustered source takes (`id`, `label`, `best`, `chosen` on each point). A pin
/// with no real position is left out.
pub fn geojson(pins: &[Pin], chosen: Option<&str>) -> String {
    let features: Vec<Value> = pins
        .iter()
        .filter(|p| {
            p.lat.is_finite() && p.lon.is_finite() && p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0
        })
        .map(|p| {
            json!({
                "type": "Feature",
                "geometry": { "type": "Point", "coordinates": [p.lon, p.lat] },
                "properties": {
                    "id": p.id,
                    "label": if p.best { format!("★ {}", p.label) } else { p.label.clone() },
                    "best": p.best,
                    "chosen": chosen == Some(p.id.as_str()),
                }
            })
        })
        .collect();
    json!({ "type": "FeatureCollection", "features": features }).to_string()
}

/// The map's colours for its pins: (pill, pill words, best pill, best words, ring), as 0xRRGGBB.
pub fn colours(accent: u32, on_accent: u32) -> (u32, u32, u32, u32, u32) {
    (0x1C1C1E, 0xFFFFFF, accent, on_accent, 0xFFFFFF)
}

/// The bounds of what's in view, as the map reports them, and whether a point is in them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// South edge.
    pub south: f64,
    /// West edge.
    pub west: f64,
    /// North edge.
    pub north: f64,
    /// East edge.
    pub east: f64,
    /// The zoom.
    pub zoom: f64,
}

impl View {
    /// Whether a point is in view.
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        lat >= self.south && lat <= self.north && lon >= self.west && lon <= self.east
    }
}

/// What the map tells Rust.
#[derive(Debug, Clone, PartialEq)]
pub enum MapEvent {
    /// The style loaded: pins can go on.
    Ready,
    /// A pin was tapped.
    Pin(String),
    /// A cluster was tapped (the map zooms in by itself).
    Cluster,
    /// The map was tapped away from any pin.
    Empty,
    /// The view moved (bounds and zoom).
    Moved(View),
    /// The map couldn't load, in plain words.
    Failed(String),
}

impl MapEvent {
    /// From the shell's line ("ready", "pin <id>", "moved s w n e z", "failed <words>").
    pub fn from_line(line: &str) -> Option<MapEvent> {
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        Some(match head {
            "ready" => MapEvent::Ready,
            "pin" if !rest.is_empty() => MapEvent::Pin(rest.to_string()),
            "cluster" => MapEvent::Cluster,
            "empty" => MapEvent::Empty,
            "moved" => {
                let n: Vec<f64> = rest
                    .split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect();
                let [south, west, north, east, zoom] = n.as_slice() else {
                    return None;
                };
                MapEvent::Moved(View {
                    south: *south,
                    west: *west,
                    north: *north,
                    east: *east,
                    zoom: *zoom,
                })
            }
            "failed" => MapEvent::Failed(rest.to_string()),
            _ => return None,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn tiles_and_credit() {
        assert_eq!(style(&Tiles::OpenFreeMap, true), OPENFREEMAP_DARK);
        assert_eq!(style(&Tiles::OpenFreeMap, false), OPENFREEMAP_LIGHT);
        let s = Tiles::Server {
            style: "https://home.example/maps/style.json".into(),
            credit: "© OpenStreetMap contributors · Home".into(),
        };
        assert_eq!(style(&s, true), "https://home.example/maps/style.json");
        assert_eq!(credit(&s), "© OpenStreetMap contributors · Home");
        assert!(!style(&Tiles::OpenFreeMap, false).contains("tile.openstreetmap.org"));
    }

    #[test]
    fn pins_become_geojson() {
        let pins = vec![
            Pin::new("a", -19.0, 146.0, "196.9"),
            Pin::new("b", -19.1, 146.1, "192.9").best(),
            Pin::new("bad", f64::NAN, 146.0, "1"),
        ];
        let v: Value = serde_json::from_str(&geojson(&pins, Some("a"))).unwrap();
        let f = v["features"].as_array().unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!(
            f[0]["geometry"]["coordinates"][0], 146.0,
            "GeoJSON is longitude first"
        );
        assert_eq!(f[0]["properties"]["chosen"], true);
        assert_eq!(f[1]["properties"]["label"], "★ 192.9");
    }

    #[test]
    fn events_read() {
        assert_eq!(
            MapEvent::from_line("pin qld:61401234"),
            Some(MapEvent::Pin("qld:61401234".into()))
        );
        let Some(MapEvent::Moved(v)) = MapEvent::from_line("moved -19.5 146.5 -19.0 147.0 12.5")
        else {
            panic!()
        };
        assert!(v.contains(-19.2, 146.8) && !v.contains(-20.0, 146.8));
        assert_eq!(MapEvent::from_line("moved 1 2"), None);
        assert_eq!(
            MapEvent::from_line("failed No internet"),
            Some(MapEvent::Failed("No internet".into()))
        );
        assert_eq!(MapEvent::from_line("what"), None);
    }
}
