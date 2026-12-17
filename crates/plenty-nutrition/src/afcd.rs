//! The Australian food list: FSANZ's Australian Food Composition Database (Release 3), shipped with the app as a
//! read-only SQLite file built at build time from FSANZ's published files (never written to on the phone). FSANZ's
//! licence asks for credit, given in About and the app's README.
//!
//! The file's one table, [`SCHEMA`]: a food's id, name, a lower-case copy of the name for searching, and the
//! nutrients per 100 g in whole units (none where FSANZ has no value).
//!
//! ```
//! use plenty_nutrition::afcd::{List, SCHEMA};
//! let conn = rusqlite::Connection::open_in_memory().unwrap();
//! conn.execute_batch(SCHEMA).unwrap();
//! conn.execute("INSERT INTO food (id, name, search, energy_kj) VALUES ('F1', 'Apple, red, raw', 'apple, red, raw', 220)", []).unwrap();
//! let list = List::from_connection(conn);
//! let found = list.search("red apple", 10);
//! assert_eq!(found[0].key, "afcd:F1");
//! assert_eq!(found[0].per100.energy_kj, Some(220));
//! ```

use rusqlite::{Connection, OpenFlags, Row};

use crate::{Nutrients, Product};

/// The file's table.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS food (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    search TEXT NOT NULL,
    per TEXT NOT NULL DEFAULT 'g',
    energy_kj INTEGER, protein_mg INTEGER, fat_mg INTEGER, satfat_mg INTEGER, carb_mg INTEGER,
    sugars_mg INTEGER, fibre_mg INTEGER, sodium_mg INTEGER, calcium_mg INTEGER, iron_mg INTEGER,
    potassium_mg INTEGER, magnesium_mg INTEGER, vitd_ug INTEGER, b12_ug INTEGER, caffeine_mg INTEGER
);";

const COLUMNS: &str =
    "id, name, per, energy_kj, protein_mg, fat_mg, satfat_mg, carb_mg, sugars_mg, fibre_mg, \
    sodium_mg, calcium_mg, iron_mg, potassium_mg, magnesium_mg, vitd_ug, b12_ug, caffeine_mg";

/// The list, open for reading.
pub struct List {
    conn: Option<Connection>,
}

fn product(r: &Row<'_>) -> rusqlite::Result<Product> {
    let id: String = r.get(0)?;
    Ok(Product {
        key: format!("afcd:{id}"),
        name: r.get(1)?,
        per: r.get(2)?,
        per100: Nutrients {
            energy_kj: r.get(3)?,
            protein_mg: r.get(4)?,
            fat_mg: r.get(5)?,
            satfat_mg: r.get(6)?,
            carb_mg: r.get(7)?,
            sugars_mg: r.get(8)?,
            fibre_mg: r.get(9)?,
            sodium_mg: r.get(10)?,
            calcium_mg: r.get(11)?,
            iron_mg: r.get(12)?,
            potassium_mg: r.get(13)?,
            magnesium_mg: r.get(14)?,
            vitd_ug: r.get(15)?,
            b12_ug: r.get(16)?,
            caffeine_mg: r.get(17)?,
        },
        ..Product::default()
    })
}

impl List {
    /// Opens the bundled file read-only; a missing or broken file gives an empty list (never a crash).
    pub fn open(path: &std::path::Path) -> List {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok();
        List { conn }
    }

    /// A list over an open connection (tests, and building the file).
    pub fn from_connection(conn: Connection) -> List {
        List { conn: Some(conn) }
    }

    /// Whether the list has anything in it.
    pub fn is_empty(&self) -> bool {
        self.conn
            .as_ref()
            .and_then(|c| {
                c.query_row("SELECT count(*) FROM food", [], |r| r.get::<_, i64>(0))
                    .ok()
            })
            .unwrap_or(0)
            == 0
    }

    /// Foods whose name has every word typed (any case), shortest names first (the plainest match), at most `most`.
    pub fn search(&self, typed: &str, most: usize) -> Vec<Product> {
        let Some(conn) = &self.conn else {
            return Vec::new();
        };
        let words: Vec<String> = typed
            .to_lowercase()
            .split_whitespace()
            .take(8)
            .map(|w| {
                let escaped = w
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                format!("%{escaped}%")
            })
            .collect();
        if words.is_empty() {
            return Vec::new();
        }
        let filter = vec!["search LIKE ? ESCAPE '\\'"; words.len()].join(" AND ");
        let sql = format!(
            "SELECT {COLUMNS} FROM food WHERE {filter} ORDER BY length(name), name LIMIT {most}"
        );
        let Ok(mut stmt) = conn.prepare(&sql) else {
            return Vec::new();
        };
        stmt.query_map(rusqlite::params_from_iter(words.iter()), product)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// One food by its id (without `afcd:`).
    pub fn get(&self, id: &str) -> Option<Product> {
        let conn = self.conn.as_ref()?;
        conn.query_row(
            &format!("SELECT {COLUMNS} FROM food WHERE id = ?1"),
            [id],
            product,
        )
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> List {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        for (id, name) in [
            ("F1", "Milk, cow, regular fat"),
            ("F2", "Milk, soy"),
            ("F3", "Bread, 100%_wholemeal"),
        ] {
            conn.execute(
                "INSERT INTO food (id, name, search, protein_mg) VALUES (?1, ?2, lower(?2), 3300)",
                [id, name],
            )
            .unwrap();
        }
        List::from_connection(conn)
    }

    #[test]
    fn searches_by_every_word() {
        let l = list();
        assert_eq!(l.search("milk", 10).len(), 2);
        assert_eq!(l.search("milk", 10)[0].name, "Milk, soy");
        assert_eq!(l.search("MILK cow", 10).len(), 1);
        assert_eq!(l.search("", 10).len(), 0);
        assert_eq!(l.search("100%", 10).len(), 1);
        // a typed % is a %, not "anything": only the one name with a % in it
        assert_eq!(l.search("%", 10).len(), 1);
        assert_eq!(l.get("F2").unwrap().per100.protein_mg, Some(3300));
        assert!(l.get("nope").is_none());
        assert!(!l.is_empty());
    }

    #[test]
    fn a_missing_file_is_an_empty_list() {
        let l = List::open(std::path::Path::new("/nowhere/afcd.sqlite"));
        assert!(l.is_empty());
        assert!(l.search("milk", 5).is_empty());
    }
}
