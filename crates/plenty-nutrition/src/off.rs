//! Open Food Facts (Health design handover §8.3): product by barcode and search by words, nothing else, and nothing
//! about the person: only the fields needed, `User-Agent: Plenty<App>/<version> (support@plentysoftware.org)`. Every
//! product looked up is kept in the phone-only [`Cache`] by barcode and refreshed after 30 days when online. Data
//! from Open Food Facts is ODbL: apps credit it in About and on the food's page. Turned on and off by the app's
//! Going online switch (answer 27); this module never decides that.
//!
//! ```
//! use plenty_nutrition::off::{product_url, read_product};
//! assert!(product_url("9300652010015").unwrap().starts_with("https://world.openfoodfacts.org/api/v2/product/9300652010015.json?fields="));
//! assert_eq!(product_url("93006 x"), None);
//! let json = r#"{"status":1,"product":{"code":"9300652010015","product_name":"Weet-Bix","brands":"Sanitarium","nutriments":{"energy-kj_100g":1500,"proteins_100g":12,"sodium_100g":0.27},"serving_size":"30 g"}}"#;
//! let p = read_product(json).unwrap();
//! assert_eq!(p.per100.sodium_mg, Some(270));
//! assert_eq!(p.servings[0].amount, 30);
//! ```

use std::time::Duration;

use plenty_sync::http::{Body, Http, Request};
use rusqlite::Connection;
use serde_json::Value;

use crate::{g_to_mg, g_to_ug, grams_from_text, Nutrients, Product, Serving};

/// The only host asked (SECURITY.md lists it).
pub const HOST: &str = "https://world.openfoodfacts.org";
/// The fields asked for, nothing more.
pub const FIELDS: &str =
    "code,product_name,brands,nutriments,serving_size,serving_quantity,quantity";
/// A cached product is refreshed after this long (when online).
pub const REFRESH_MS: i64 = 30 * 24 * 3_600_000;

/// What went wrong, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The phone's offline, or Open Food Facts didn't answer.
    Offline,
    /// Open Food Facts doesn't know the barcode.
    NotFound,
    /// The answer couldn't be read.
    Unreadable,
}

fn digits(barcode: &str) -> bool {
    (6..=14).contains(&barcode.len()) && barcode.bytes().all(|b| b.is_ascii_digit())
}

/// The address for one product (none for a barcode that isn't 6 to 14 digits).
pub fn product_url(barcode: &str) -> Option<String> {
    digits(barcode).then(|| format!("{HOST}/api/v2/product/{barcode}.json?fields={FIELDS}"))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The address for a search by words (20 at a time, Australian products first is Open Food Facts' own order).
pub fn search_url(words: &str, page: u32) -> Option<String> {
    let w = words.trim();
    if w.is_empty() || w.len() > 200 {
        return None;
    }
    Some(format!(
        "{HOST}/cgi/search.pl?search_terms={}&search_simple=1&json=1&page_size=20&page={}&fields={FIELDS}",
        encode(w),
        page.max(1)
    ))
}

/// The User-Agent Open Food Facts asks apps to send: `PlentyHealth/0.1.0 (support@plentysoftware.org)`.
pub fn user_agent(app: &str, version: &str) -> String {
    format!("Plenty{app}/{version} (support@plentysoftware.org)")
}

fn num(n: &Value, key: &str) -> Option<f64> {
    match n.get(key)? {
        Value::Number(x) => x.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn product_of(p: &Value) -> Option<Product> {
    let code = p.get("code")?.as_str()?.to_string();
    if !digits(&code) {
        return None;
    }
    let name = p
        .get("product_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }
    let n = p.get("nutriments").cloned().unwrap_or(Value::Null);
    let energy = num(&n, "energy-kj_100g")
        .or_else(|| num(&n, "energy-kcal_100g").map(|k| k * 4.184))
        .filter(|e| e.is_finite() && *e >= 0.0 && *e < 1.0e5)
        .map(|e| e.round() as i64);
    let per100 = Nutrients {
        energy_kj: energy,
        protein_mg: g_to_mg(num(&n, "proteins_100g")),
        fat_mg: g_to_mg(num(&n, "fat_100g")),
        satfat_mg: g_to_mg(num(&n, "saturated-fat_100g")),
        carb_mg: g_to_mg(num(&n, "carbohydrates_100g")),
        sugars_mg: g_to_mg(num(&n, "sugars_100g")),
        fibre_mg: g_to_mg(num(&n, "fiber_100g")),
        sodium_mg: g_to_mg(num(&n, "sodium_100g")),
        calcium_mg: g_to_mg(num(&n, "calcium_100g")),
        iron_mg: g_to_mg(num(&n, "iron_100g")),
        potassium_mg: g_to_mg(num(&n, "potassium_100g")),
        magnesium_mg: g_to_mg(num(&n, "magnesium_100g")),
        vitd_ug: g_to_ug(num(&n, "vitamin-d_100g")),
        b12_ug: g_to_ug(num(&n, "vitamin-b12_100g")),
        caffeine_mg: g_to_mg(num(&n, "caffeine_100g")),
    };
    let serving_text = p.get("serving_size").and_then(Value::as_str).unwrap_or("");
    let per = if serving_text.to_lowercase().contains("ml") {
        "mL"
    } else {
        "g"
    };
    let serving = num(p, "serving_quantity")
        .filter(|g| *g > 0.0 && *g < 1.0e5)
        .map(|g| g.round() as i64)
        .or_else(|| grams_from_text(serving_text));
    Some(Product {
        key: format!("off:{code}"),
        name: name.chars().take(200).collect(),
        brand: p
            .get("brands")
            .and_then(Value::as_str)
            .and_then(|b| b.split(',').next())
            .unwrap_or("")
            .trim()
            .chars()
            .take(200)
            .collect(),
        barcode: code,
        per100,
        per: per.into(),
        servings: serving
            .map(|amount| {
                vec![Serving {
                    name: "serving".into(),
                    amount,
                }]
            })
            .unwrap_or_default(),
    })
}

/// A product answer read.
pub fn read_product(json: &str) -> Result<Product, Problem> {
    let v: Value = serde_json::from_str(json).map_err(|_| Problem::Unreadable)?;
    if v.get("status").and_then(Value::as_i64) == Some(0) {
        return Err(Problem::NotFound);
    }
    v.get("product")
        .and_then(product_of)
        .ok_or(Problem::NotFound)
}

/// A search answer read (products without a name or barcode left out).
pub fn read_search(json: &str) -> Result<Vec<Product>, Problem> {
    let v: Value = serde_json::from_str(json).map_err(|_| Problem::Unreadable)?;
    Ok(v.get("products")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(product_of).collect())
        .unwrap_or_default())
}

fn get(http: &dyn Http, url: String, agent: &str) -> Result<String, Problem> {
    let r = http
        .send(
            Request {
                method: "GET",
                url,
                headers: vec![
                    ("User-Agent", agent.to_string()),
                    ("Accept", "application/json".into()),
                ],
                body: Body::Bytes(&[]),
                connect_timeout: Duration::from_secs(10),
            },
            None,
        )
        .map_err(|_| Problem::Offline)?;
    match r.status {
        200 => String::from_utf8(r.body).map_err(|_| Problem::Unreadable),
        404 => Err(Problem::NotFound),
        _ => Err(Problem::Offline),
    }
}

/// Looks up one product by barcode.
pub fn fetch_product(http: &dyn Http, barcode: &str, agent: &str) -> Result<Product, Problem> {
    let url = product_url(barcode).ok_or(Problem::NotFound)?;
    read_product(&get(http, url, agent)?)
}

/// Searches by words.
pub fn search(
    http: &dyn Http,
    words: &str,
    page: u32,
    agent: &str,
) -> Result<Vec<Product>, Problem> {
    let url = search_url(words, page).ok_or(Problem::NotFound)?;
    read_search(&get(http, url, agent)?)
}

/// The phone-only cache of products looked up, by barcode (never synced or backed up).
pub struct Cache<'a> {
    conn: &'a Connection,
}

impl<'a> Cache<'a> {
    /// The cache in the app's own database (its table is made when missing).
    pub fn new(conn: &'a Connection) -> Cache<'a> {
        let _ = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS off_cache (barcode TEXT PRIMARY KEY, product TEXT NOT NULL, fetched INTEGER NOT NULL)",
        );
        Cache { conn }
    }

    /// A product kept, and whether it's due for a refresh at `now` (ms).
    pub fn get(&self, barcode: &str, now: i64) -> Option<(Product, bool)> {
        let (json, fetched): (String, i64) = self
            .conn
            .query_row(
                "SELECT product, fetched FROM off_cache WHERE barcode = ?1",
                [barcode],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        let p: Product = serde_json::from_str(&json).ok()?;
        Some((p, now - fetched > REFRESH_MS))
    }

    /// Keeps a product.
    pub fn put(&self, p: &Product, now: i64) {
        if let Ok(json) = serde_json::to_string(p) {
            let _ = self.conn.execute(
                "INSERT OR REPLACE INTO off_cache (barcode, product, fetched) VALUES (?1, ?2, ?3)",
                rusqlite::params![p.barcode, json, now],
            );
        }
    }
}

/// A barcode looked up: from the cache when fresh (or when Open Food Facts can't be reached), else asked and kept.
pub fn look_up(
    cache: &Cache<'_>,
    http: Option<&dyn Http>,
    barcode: &str,
    agent: &str,
    now: i64,
) -> Result<Product, Problem> {
    let kept = cache.get(barcode, now);
    if let Some((p, false)) = &kept {
        return Ok(p.clone());
    }
    let Some(http) = http else {
        return kept.map(|(p, _)| p).ok_or(Problem::Offline);
    };
    match fetch_product(http, barcode, agent) {
        Ok(p) => {
            cache.put(&p, now);
            Ok(p)
        }
        Err(Problem::Offline) => kept.map(|(p, _)| p).ok_or(Problem::Offline),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_sync::http::{NetError, Response};
    use std::sync::Mutex;

    struct Fake {
        status: u16,
        body: String,
        asked: Mutex<Vec<(String, String)>>,
    }

    impl Http for Fake {
        fn send(
            &self,
            r: Request<'_>,
            _sink: Option<&mut dyn std::io::Write>,
        ) -> Result<Response, NetError> {
            let ua = r
                .headers
                .iter()
                .find(|h| h.0 == "User-Agent")
                .map(|h| h.1.clone())
                .unwrap_or_default();
            self.asked.lock().unwrap().push((r.url.clone(), ua));
            if self.status == 0 {
                return Err(NetError::Unreachable);
            }
            Ok(Response {
                status: self.status,
                body: self.body.clone().into_bytes(),
                ..Response::default()
            })
        }
    }

    const WEETBIX: &str = r#"{"status":1,"product":{"code":"9300652010015","product_name":"Weet-Bix","brands":"Sanitarium, Weet-Bix","nutriments":{"energy-kcal_100g":"358","proteins_100g":12.0},"serving_quantity":30}}"#;

    #[test]
    fn reading_answers() {
        let p = read_product(WEETBIX).unwrap();
        assert_eq!(p.brand, "Sanitarium");
        assert_eq!(p.per100.energy_kj, Some(1498));
        assert_eq!(p.per100.fat_mg, None);
        assert_eq!(read_product(r#"{"status":0}"#), Err(Problem::NotFound));
        assert_eq!(read_product("<html>"), Err(Problem::Unreadable));
        let product = serde_json::from_str::<Value>(WEETBIX).unwrap()["product"].clone();
        let answer = serde_json::json!({"products": [product, {"code": "x"}]}).to_string();
        let found = read_search(&answer).unwrap();
        assert_eq!(found.len(), 1);
        assert!(search_url("weet bix & milk", 0)
            .unwrap()
            .contains("weet+bix+%26+milk&search_simple=1"));
        assert_eq!(search_url("  ", 1), None);
        assert_eq!(
            user_agent("Health", "0.1.0"),
            "PlentyHealth/0.1.0 (support@plentysoftware.org)"
        );
    }

    #[test]
    fn cache_then_refresh_then_offline() {
        let conn = Connection::open_in_memory().unwrap();
        let cache = Cache::new(&conn);
        let ok = Fake {
            status: 200,
            body: WEETBIX.into(),
            asked: Mutex::new(Vec::new()),
        };
        let agent = user_agent("Health", "0.1.0");
        let p = look_up(&cache, Some(&ok), "9300652010015", &agent, 0).unwrap();
        assert_eq!(p.name, "Weet-Bix");
        // fresh: not asked again
        look_up(&cache, Some(&ok), "9300652010015", &agent, 1000).unwrap();
        assert_eq!(ok.asked.lock().unwrap().len(), 1);
        assert_eq!(ok.asked.lock().unwrap()[0].1, agent);
        // stale and offline: the kept one
        let down = Fake {
            status: 0,
            body: String::new(),
            asked: Mutex::new(Vec::new()),
        };
        let p = look_up(
            &cache,
            Some(&down),
            "9300652010015",
            &agent,
            REFRESH_MS + 10,
        )
        .unwrap();
        assert_eq!(p.name, "Weet-Bix");
        assert_eq!(
            look_up(&cache, None, "123456", &agent, 0),
            Err(Problem::Offline)
        );
        let missing = Fake {
            status: 404,
            body: String::new(),
            asked: Mutex::new(Vec::new()),
        };
        assert_eq!(
            look_up(&cache, Some(&missing), "123456", &agent, 0),
            Err(Problem::NotFound)
        );
    }
}
