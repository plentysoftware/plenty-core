//! The household's maps from Plenty Connect (Plenty Core branch `find-core`; Plenty Find handover §8.7 and §12.2,
//! Plenty Refuel waits for it too; Declan's Q59: never OpenStreetMap's own tiles). A server with `maps-tiles` keeps
//! one Protomaps file per country (`<code>.pmtiles`), added when anyone in the household is there and kept up to date
//! by the server. The phone asks for the list with a signed call, which also gives a day-long map token: MapLibre
//! can't sign each tile request, so the files, fonts and style are served under `/api/v1/maps/t/<token>/`, which only works
//! for a joined phone's token and ends by itself.
//!
//! The map's sources, in order: a country copy on this phone, the server's, then OpenFreeMap when the person allows
//! it ([`choose`]). The style is our own (Plenty colours, white labels in dark) on Protomaps' layers ([`style`]).
//!
//! ```
//! use plenty_sync::maptiles::{choose, Choice};
//! assert_eq!(choose(false, true, true), Choice::Server);
//! assert_eq!(choose(false, false, true), Choice::OpenFreeMap);
//! assert_eq!(choose(false, false, false), Choice::Nothing);
//! ```

use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

/// The server's feature for countries and serving them.
pub const FEATURE: &str = "maps-tiles";
/// The list (signed; gives the token too).
pub const PATH_LIST: &str = "/api/v1/maps/countries";
/// Asking for a country (signed).
pub const PATH_ASK: &str = "/api/v1/maps/country";

/// Whether the server lists `maps-tiles` in `hello.features`.
pub fn has_maps(hello: &Value) -> bool {
    hello
        .get("features")
        .and_then(Value::as_array)
        .is_some_and(|f| f.iter().any(|x| x.as_str() == Some(FEATURE)))
}

/// A country on the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Country {
    /// ISO 3166-1 alpha-2, upper case ("AU").
    pub code: String,
    /// Its name ("Australia").
    pub name: String,
    /// Size in bytes (0 until known).
    pub bytes: u64,
    /// When the server last updated it (ms; 0 never).
    pub updated: i64,
    /// Ready to use.
    pub ready: bool,
    /// Downloading: how far, 0–100.
    pub percent: Option<u8>,
}

/// The list and the token.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Maps {
    /// Every country the server has or is getting.
    pub countries: Vec<Country>,
    /// The map token (for `/api/v1/maps/t/<token>/`).
    pub token: String,
    /// When the token ends (ms).
    pub expires: i64,
}

fn code_ok(c: &str) -> bool {
    c.len() == 2 && c.chars().all(|c| c.is_ascii_uppercase())
}

impl Maps {
    /// From the server's answer; countries with a bad code are left out.
    pub fn read(v: &Value) -> Maps {
        let countries = v
            .get("countries")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| {
                        let code = c.get("code")?.as_str()?.to_ascii_uppercase();
                        code_ok(&code).then(|| Country {
                            name: c
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or(&code)
                                .to_string(),
                            bytes: c.get("bytes").and_then(Value::as_u64).unwrap_or(0),
                            updated: c.get("updated").and_then(Value::as_i64).unwrap_or(0),
                            ready: c.get("status").and_then(Value::as_str) == Some("ready"),
                            percent: c
                                .get("percent")
                                .and_then(Value::as_u64)
                                .map(|p| p.min(100) as u8),
                            code,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let token = v
            .get("token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let token = if token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            token
        } else {
            String::new()
        };
        Maps {
            countries,
            token,
            expires: v.get("expires").and_then(Value::as_i64).unwrap_or(0),
        }
    }

    /// The country with this code.
    pub fn get(&self, code: &str) -> Option<&Country> {
        self.countries
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(code))
    }

    /// Whether the token still works at `now` (with a minute to spare).
    pub fn token_ok(&self, now: i64) -> bool {
        !self.token.is_empty() && now + 60_000 < self.expires
    }
}

/// Asks the server for the list (and a fresh token).
pub fn list(client: &Client) -> Result<Maps, SyncError> {
    Ok(Maps::read(&client.call("GET", PATH_LIST, None)?))
}

/// What the server said to asking for a country.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// It's getting it (or already was): show progress.
    Getting,
    /// It has it already.
    Ready,
    /// The server's disk is too full.
    Full,
}

/// Asks the server to get a country (any joined person may).
pub fn ask(client: &Client, code: &str) -> Result<Asked, SyncError> {
    let v = client.call(
        "POST",
        PATH_ASK,
        Some(&json!({ "code": code.to_ascii_uppercase() })),
    )?;
    Ok(match v.get("status").and_then(Value::as_str) {
        Some("ready") => Asked::Ready,
        Some("full") => Asked::Full,
        _ => Asked::Getting,
    })
}

/// Where the map comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// A country copy on this phone.
    PhoneCopy,
    /// The household's server.
    Server,
    /// OpenFreeMap.
    OpenFreeMap,
    /// Nothing (the person turned OpenFreeMap off and nothing else works).
    Nothing,
}

/// The source order: a phone copy, the server, OpenFreeMap if allowed.
pub fn choose(phone_copy: bool, server_ready: bool, openfreemap_allowed: bool) -> Choice {
    if phone_copy {
        Choice::PhoneCopy
    } else if server_ready {
        Choice::Server
    } else if openfreemap_allowed {
        Choice::OpenFreeMap
    } else {
        Choice::Nothing
    }
}

/// Where the map files are: `pmtiles://` addresses, one per country.
#[derive(Debug, Clone, PartialEq)]
pub struct Files {
    /// `pmtiles://file:///…/AU.pmtiles` or `pmtiles://https://server/api/v1/maps/t/<token>/AU.pmtiles`.
    pub tiles: Vec<String>,
    /// Fonts: `https://server/api/v1/maps/t/<token>/fonts/{fontstack}/{range}.pbf`.
    pub glyphs: String,
}

/// The server's files for the ready countries (`base` is the server's address, `https://home.example:8443`).
pub fn server_files(base: &str, maps: &Maps) -> Files {
    let base = base.trim_end_matches('/');
    let root = format!("{base}/api/v1/maps/t/{}", maps.token);
    Files {
        tiles: maps
            .countries
            .iter()
            .filter(|c| c.ready)
            .map(|c| format!("pmtiles://{root}/{}.pmtiles", c.code))
            .collect(),
        glyphs: format!("{root}/fonts/{{fontstack}}/{{range}}.pbf"),
    }
}

/// The style colours: (ground, water, park, minor road, major road, building, label, label halo, boundary).
fn colours(dark: bool, black: bool) -> [&'static str; 9] {
    if black {
        [
            "#000000", "#0b1a26", "#0c1f12", "#262626", "#3a3a3a", "#141414", "#ffffff", "#000000",
            "#555555",
        ]
    } else if dark {
        [
            "#16191d", "#1d3346", "#1c2b22", "#2c3036", "#454b53", "#22262b", "#ffffff", "#16191d",
            "#5b6470",
        ]
    } else {
        [
            "#f4f1ea", "#a9d3ee", "#cfe6c2", "#ffffff", "#ffe8a8", "#e3ded5", "#2b2b2b", "#ffffff",
            "#9a8fa0",
        ]
    }
}

fn set(v: &mut Value, k: &str, x: Value) {
    if let Some(o) = v.as_object_mut() {
        o.insert(k.into(), x);
    }
}

/// Our own map style on Protomaps' layers (earth, water, landuse, roads, buildings, boundaries, places), as JSON for
/// MapLibre. `dark` follows Map style; `black` is true black.
pub fn style(files: &Files, dark: bool, black: bool) -> String {
    let [ground, water, park, minor, major, building, label, halo, boundary] = colours(dark, black);
    let mut sources = serde_json::Map::new();
    let mut layers = vec![
        json!({"id": "background", "type": "background", "paint": {"background-color": ground}}),
    ];
    for (i, url) in files.tiles.iter().enumerate() {
        let id = format!("c{i}");
        sources.insert(
            id.clone(),
            json!({"type": "vector", "url": url, "attribution": "© OpenStreetMap contributors · Protomaps"}),
        );
        let l = |name: &str, kind: &str, layer: &str, paint: Value, filter: Option<Value>| {
            let mut v = json!({"id": format!("{id}-{name}"), "type": kind, "source": id, "source-layer": layer, "paint": paint});
            if let (Some(f), Some(o)) = (filter, v.as_object_mut()) {
                o.insert("filter".into(), f);
            }
            v
        };
        layers.push(l(
            "earth",
            "fill",
            "earth",
            json!({"fill-color": ground}),
            None,
        ));
        layers.push(l(
            "parks",
            "fill",
            "landuse",
            json!({"fill-color": park}),
            Some(json!([
                "in",
                ["get", "kind"],
                [
                    "literal",
                    [
                        "park",
                        "nature_reserve",
                        "forest",
                        "wood",
                        "grass",
                        "golf_course"
                    ]
                ]
            ])),
        ));
        layers.push(l(
            "water",
            "fill",
            "water",
            json!({"fill-color": water}),
            None,
        ));
        layers.push(l(
            "buildings",
            "fill",
            "buildings",
            json!({"fill-color": building}),
            None,
        ));
        layers.push(l(
            "boundaries",
            "line",
            "boundaries",
            json!({"line-color": boundary, "line-width": 1, "line-dasharray": [3, 2]}),
            None,
        ));
        layers.push(l(
            "minor",
            "line",
            "roads",
            json!({"line-color": minor, "line-width": ["interpolate", ["exponential", 1.6], ["zoom"], 12, 0.5, 18, 10]}),
            Some(json!(["in", ["get", "kind"], ["literal", ["minor_road", "other", "path"]]])),
        ));
        layers.push(l(
            "major",
            "line",
            "roads",
            json!({"line-color": major, "line-width": ["interpolate", ["exponential", 1.6], ["zoom"], 6, 0.5, 18, 16]}),
            Some(json!(["in", ["get", "kind"], ["literal", ["highway", "major_road"]]])),
        ));
        let mut roads = l(
            "road-names",
            "symbol",
            "roads",
            json!({"text-color": label, "text-halo-color": halo, "text-halo-width": 1.5}),
            None,
        );
        set(&mut roads, "minzoom", json!(14));
        set(
            &mut roads,
            "layout",
            json!({"symbol-placement": "line", "text-field": ["get", "name"], "text-font": ["Noto Sans Regular"], "text-size": 12}),
        );
        layers.push(roads);
        let mut places = l(
            "places",
            "symbol",
            "places",
            json!({"text-color": label, "text-halo-color": halo, "text-halo-width": 1.5}),
            None,
        );
        set(
            &mut places,
            "layout",
            json!({"text-field": ["get", "name"], "text-font": ["Noto Sans Medium"], "text-size": ["interpolate", ["linear"], ["zoom"], 4, 11, 14, 16]}),
        );
        layers.push(places);
    }
    json!({"version": 8, "name": "Plenty", "glyphs": files.glyphs, "sources": sources, "layers": layers}).to_string()
}

/// A size for people: "3.1 GB", "850 MB".
pub fn size_words(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 1000.0 {
        format!("{:.1} GB", mb / 1000.0)
    } else {
        format!("{} MB", mb.round().max(1.0))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn reading_the_list() {
        let v = json!({
            "countries": [
                {"code": "au", "name": "Australia", "bytes": 3_100_000_000u64, "updated": 5, "status": "ready"},
                {"code": "ID", "name": "Indonesia", "status": "downloading", "percent": 40},
                {"code": "../x"}
            ],
            "token": "abc_123", "expires": 1_000_000
        });
        let m = Maps::read(&v);
        assert_eq!(m.countries.len(), 2);
        assert_eq!(m.get("AU").unwrap().name, "Australia");
        assert!(m.get("au").unwrap().ready);
        assert_eq!(m.get("ID").unwrap().percent, Some(40));
        assert!(m.token_ok(0) && !m.token_ok(950_000));
        assert_eq!(
            Maps::read(&json!({"token": "a/b"})).token,
            "",
            "a token is only letters and digits"
        );
        assert_eq!(size_words(3_100_000_000), "3.1 GB");
        assert_eq!(size_words(850_000_000), "850 MB");
        assert!(has_maps(&json!({"features": ["live", "maps-tiles"]})));
        assert!(!has_maps(&json!({})));
    }

    #[test]
    fn files_and_style() {
        let m = Maps::read(
            &json!({"countries": [{"code": "AU", "status": "ready"}, {"code": "ID"}], "token": "t1", "expires": 9}),
        );
        let f = server_files("https://home.example:8443/", &m);
        assert_eq!(
            f.tiles,
            vec!["pmtiles://https://home.example:8443/api/v1/maps/t/t1/AU.pmtiles".to_string()]
        );
        assert!(f
            .glyphs
            .ends_with("/api/v1/maps/t/t1/fonts/{fontstack}/{range}.pbf"));
        let s: Value = serde_json::from_str(&style(&f, true, false)).unwrap();
        assert_eq!(s["version"], 8);
        assert_eq!(
            s["sources"]["c0"]["url"],
            "pmtiles://https://home.example:8443/api/v1/maps/t/t1/AU.pmtiles"
        );
        assert!(s["layers"].as_array().unwrap().len() > 8);
        assert!(!style(&f, false, false).contains("tile.openstreetmap.org"));
        assert_eq!(choose(true, true, true), Choice::PhoneCopy);
    }
}
