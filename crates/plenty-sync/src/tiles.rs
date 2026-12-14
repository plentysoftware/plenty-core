//! Map tiles for the map point picker (`plenty_ui::map`, Plenty Core branch `weather-core`): raster tiles fetched
//! through [`crate::http::fetch_limited`] and kept in the app's own cache folder. The tile server is
//! OpenStreetMap's own (`tile.openstreetmap.org`), as the Weather handover §6.5 says: no Google, no key. Its tile
//! policy (<https://operations.osmfoundation.org/policies/tiles/>) asks for a User-Agent naming the app, tiles kept at
//! least 7 days, no bulk downloading, and "© OpenStreetMap contributors" always shown on the map: [`TileCache`]
//! sends the app's own User-Agent, keeps each tile 7 days before asking again (and keeps showing the old one if
//! asking fails), fetches only the tiles on screen, and [`OSM`]'s `attribution` goes on the map.
//!
//! ```
//! use plenty_sync::tiles::{tile_url, OSM};
//! assert_eq!(tile_url(&OSM, 3, 7, 4).unwrap(), "https://tile.openstreetmap.org/3/7/4.png");
//! assert!(tile_url(&OSM, 3, 8, 4).is_none(), "only 8 tiles across at zoom 3");
//! ```

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::http::{FetchError, FetchLimits};

/// A raster tile server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileServer {
    /// Its address, with `{z}`, `{x}` and `{y}`.
    pub url: &'static str,
    /// The words that must always show on the map.
    pub attribution: &'static str,
    /// Its closest zoom.
    pub max_zoom: u8,
    /// A short name for its cache folder.
    pub name: &'static str,
}

/// OpenStreetMap's own tiles.
pub const OSM: TileServer = TileServer {
    url: "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
    attribution: "© OpenStreetMap contributors",
    max_zoom: 19,
    name: "osm",
};

/// How long a kept tile is used before it's asked for again (OpenStreetMap's policy: at least 7 days).
pub const KEEP: Duration = Duration::from_secs(7 * 24 * 3600);

/// The limits on one tile: 6 s to connect, 15 s for everything, 1 MB.
pub const TILE_LIMITS: FetchLimits = FetchLimits {
    connect: Duration::from_secs(6),
    total: Duration::from_secs(15),
    max_bytes: 1024 * 1024,
};

/// A tile's address, or None when there's no such tile.
pub fn tile_url(server: &TileServer, z: u8, x: u32, y: u32) -> Option<String> {
    if z > server.max_zoom || z > 30 {
        return None;
    }
    let n = 1u64 << z;
    if u64::from(x) >= n || u64::from(y) >= n {
        return None;
    }
    Some(
        server
            .url
            .replace("{z}", &z.to_string())
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string()),
    )
}

/// Tiles kept in a folder of the app's cache.
#[derive(Debug, Clone)]
pub struct TileCache {
    dir: PathBuf,
    server: TileServer,
    user_agent: String,
}

impl TileCache {
    /// Tiles from `server`, kept under `cache_dir` (the app's own cache folder; a folder per server is made inside
    /// it), asked for with `user_agent` (the app's name and version and a web address, as
    /// "PlentyWeather/0.21.0 (+https://plentysoftware.org)").
    pub fn new(cache_dir: &Path, server: TileServer, user_agent: &str) -> TileCache {
        TileCache {
            dir: cache_dir.join(format!("tiles-{}", server.name)),
            server,
            user_agent: user_agent.to_string(),
        }
    }

    /// The server.
    pub fn server(&self) -> &TileServer {
        &self.server
    }

    /// Where a tile is (or would be) kept.
    pub fn path(&self, z: u8, x: u32, y: u32) -> PathBuf {
        self.dir.join(format!("{z}-{x}-{y}.png"))
    }

    /// The kept tile, if there is one (however old), without asking the server.
    pub fn kept(&self, z: u8, x: u32, y: u32) -> Option<PathBuf> {
        let p = self.path(z, x, y);
        p.is_file().then_some(p)
    }

    /// Whether the kept tile is missing or older than [`KEEP`].
    pub fn stale(&self, z: u8, x: u32, y: u32) -> bool {
        let fresh = std::fs::metadata(self.path(z, x, y))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < KEEP);
        !fresh
    }

    /// The tile's file: the kept one while it's fresh, else fetched (blocking: call it off the screen's thread). When
    /// fetching fails an older kept one is still given.
    pub fn get(&self, z: u8, x: u32, y: u32) -> Result<PathBuf, FetchError> {
        let path = self.path(z, x, y);
        if !self.stale(z, x, y) {
            return Ok(path);
        }
        let url = tile_url(&self.server, z, x, y).ok_or(FetchError::Status(404))?;
        match crate::http::fetch_limited(
            &url,
            TILE_LIMITS,
            &[("User-Agent", self.user_agent.as_str())],
        ) {
            Ok(bytes) => {
                self.keep(z, x, y, &bytes)?;
                Ok(path)
            }
            Err(e) => self.kept(z, x, y).ok_or(e),
        }
    }

    /// Keeps a tile's bytes (written whole through a new file).
    pub fn keep(&self, z: u8, x: u32, y: u32, bytes: &[u8]) -> Result<(), FetchError> {
        std::fs::create_dir_all(&self.dir).map_err(|_| FetchError::CutShort)?;
        let path = self.path(z, x, y);
        let new = path.with_extension("new");
        std::fs::write(&new, bytes)
            .and_then(|_| std::fs::rename(&new, &path))
            .map_err(|_| FetchError::CutShort)
    }

    /// Keeps the cache to at most `most` tiles, the oldest going first. Gives how many went.
    pub fn tidy(&self, most: usize) -> usize {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        let mut all: Vec<(SystemTime, PathBuf)> = rd
            .filter_map(Result::ok)
            .filter_map(|e| {
                let t = e.metadata().and_then(|m| m.modified()).ok()?;
                Some((t, e.path()))
            })
            .collect();
        if all.len() <= most {
            return 0;
        }
        all.sort();
        let extra = all.len() - most;
        all.iter()
            .take(extra)
            .filter(|(_, p)| std::fs::remove_file(p).is_ok())
            .count()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            tile_url(&OSM, 0, 0, 0).unwrap(),
            "https://tile.openstreetmap.org/0/0/0.png"
        );
        assert!(tile_url(&OSM, 0, 1, 0).is_none());
        assert!(tile_url(&OSM, 20, 0, 0).is_none(), "past the closest zoom");
        assert!(OSM.attribution.contains("OpenStreetMap contributors"));
    }

    #[test]
    fn kept_tiles_and_tidying() {
        let d = tempfile::tempdir().unwrap();
        let c = TileCache::new(d.path(), OSM, "PlentyCore-test");
        assert!(c.kept(1, 0, 0).is_none());
        assert!(c.stale(1, 0, 0));
        c.keep(1, 0, 0, b"png").unwrap();
        assert!(!c.stale(1, 0, 0));
        // fresh: no asking the server
        assert_eq!(c.get(1, 0, 0).unwrap(), c.path(1, 0, 0));
        c.keep(1, 1, 0, b"png").unwrap();
        c.keep(1, 1, 1, b"png").unwrap();
        assert_eq!(c.tidy(2), 1);
        assert_eq!(c.tidy(2), 0);
        // no such tile
        let far = TileCache::new(d.path(), OSM, "x");
        assert!(far.get(1, 5, 5).is_err());
    }
}
