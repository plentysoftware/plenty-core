//! A read-only table other Plenty apps read (docs/SHELL.md "A table for other Plenty apps"): To Do's "today" door,
//! which Plenty Clock's morning read-out reads (`content://org.plentysoftware.todo.today/due`). The shell's provider
//! `PlentyTable`, declared by the app at the address and behind the signature-only permission its older app used, asks
//! the app's optional `table` hook for the rows of a path and hands them over as Android's cursor. It answers only
//! queries: nothing can be added, changed or taken away through it, and it answers nothing at all when the manifest
//! hasn't guarded it with a read permission.
//!
//! ```
//! use plenty_shell::table::{Cell, Table};
//! let mut t = Table::new(&["title", "list", "due", "has_time"]);
//! t.row(vec![Cell::text("Put the bins out"), Cell::text("House"), Cell::Int(1_797_134_700_000), Cell::Int(1)]).unwrap();
//! assert_eq!(t.encode()[0], "title\u{1f}list\u{1f}due\u{1f}has_time");
//! ```

/// The most rows a table hands over.
pub const ROWS_MAX: usize = 1000;

const SEP: char = '\u{1f}';

/// One value in a row: words or a whole number (Android's cursor gives them as `getString` and `getLong`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// Words.
    Text(String),
    /// A whole number (a time in ms, 0 or 1 for yes and no).
    Int(i64),
    /// Nothing (Android's null: Weather's today door has no warning or no rain chance; branch `weather-core`).
    Null,
}

impl Cell {
    /// Words.
    pub fn text(s: &str) -> Cell {
        Cell::Text(s.to_string())
    }
}

/// A table: its columns' names, then rows of exactly that many cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

impl Table {
    /// An empty table with these columns (what a reader gets when there's nothing to share, or sharing is off).
    pub fn new(columns: &[&str]) -> Table {
        Table {
            columns: columns.iter().map(|c| clean(c)).collect(),
            rows: Vec::new(),
        }
    }

    /// Adds a row; it must have one cell per column, and the table at most [`ROWS_MAX`] rows.
    pub fn row(&mut self, cells: Vec<Cell>) -> Result<(), String> {
        if cells.len() != self.columns.len() {
            return Err("a row needs one value for each column".into());
        }
        if self.rows.len() >= ROWS_MAX {
            return Err("a table holds at most 1000 rows".into());
        }
        self.rows.push(cells);
        Ok(())
    }

    /// The columns.
    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// The rows.
    pub fn rows(&self) -> &[Vec<Cell>] {
        &self.rows
    }

    /// The form the shell's Java reads: the columns, then one line per row, each cell `s` (words) or `i` (a number)
    /// then its value, or `n` alone (nothing), cells apart by U+001F (taken out of the words).
    pub fn encode(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.rows.len() + 1);
        out.push(self.columns.join(&SEP.to_string()));
        for r in &self.rows {
            let cells: Vec<String> = r
                .iter()
                .map(|c| match c {
                    Cell::Text(s) => format!("s{}", s.replace(SEP, " ")),
                    Cell::Int(n) => format!("i{n}"),
                    Cell::Null => "n".to_string(),
                })
                .collect();
            out.push(cells.join(&SEP.to_string()));
        }
        out
    }
}

fn clean(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// The app's `table` hook when it shares no table: every path has nothing.
pub fn none<T>(_path: &str, _phone: &T) -> Option<Table> {
    None
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::jobjectArray;
    use jni::JNIEnv;

    use super::Table;
    use crate::phone::Phone;

    extern "Rust" {
        // Defined by the app, through `plenty_shell::app_hooks!`.
        fn plenty_table(path: &str, phone: &Phone) -> Option<Table>;
    }

    /// `PlentyTable.rows`: the app's table for this path (its segments joined by `/`), or null.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyTable.rows"): only reads the path JNI hands
    // it, and calls the app's table hook, which app_hooks! defines with exactly this signature.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyTable_rows<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
        path: JString<'a>,
    ) -> jobjectArray {
        let none = std::ptr::null_mut();
        if path.is_null() {
            return none;
        }
        let Ok(path) = env.get_string(&path).map(String::from) else {
            return none;
        };
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return none;
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature (app_hooks!).
        #[allow(unsafe_code)]
        let Some(table) = (unsafe { plenty_table(&path, &phone) }) else {
            return none;
        };
        let lines = table.encode();
        let out = (|| -> jni::errors::Result<jobjectArray> {
            let n = i32::try_from(lines.len()).unwrap_or(0);
            let arr = env.new_object_array(n, "java/lang/String", JObject::null())?;
            for (i, l) in (0..n).zip(lines.iter()) {
                let s = env.new_string(l)?;
                env.set_object_array_element(&arr, i, s)?;
            }
            Ok(arr.into_raw())
        })();
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        out.unwrap_or(none)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn to_dos_today_as_clock_reads_them() {
        // To Do 0.20.4's columns, in order
        let mut t = Table::new(&["title", "list", "due", "has_time"]);
        t.row(vec![
            Cell::text("Renew the car rego"),
            Cell::text("House"),
            Cell::Int(1_797_000_000_000),
            Cell::Int(0),
        ])
        .unwrap();
        t.row(vec![
            Cell::text("Odd\u{1f}title"),
            Cell::text(""),
            Cell::Int(-5),
            Cell::Int(1),
        ])
        .unwrap();
        assert!(t.row(vec![Cell::Int(1)]).is_err(), "one per column");
        let e = t.encode();
        assert_eq!(e.len(), 3);
        assert_eq!(
            e[1],
            "sRenew the car rego\u{1f}sHouse\u{1f}i1797000000000\u{1f}i0"
        );
        assert_eq!(e[2], "sOdd title\u{1f}s\u{1f}i-5\u{1f}i1");
        assert_eq!(t.columns().len(), 4);
        assert_eq!(t.rows().len(), 2);
        assert!(none("due", &()).is_none());
        let mut n = Table::new(&["warning", "temp"]);
        n.row(vec![Cell::Null, Cell::Int(3)]).unwrap();
        assert_eq!(n.encode()[1], "n\u{1f}i3", "nothing is a bare n");
    }

    #[test]
    fn names_and_size_are_kept_safe() {
        let mut t = Table::new(&["ti tle;", "ok_1"]);
        assert_eq!(t.columns(), ["title", "ok_1"]);
        for _ in 0..ROWS_MAX {
            t.row(vec![Cell::Int(1), Cell::Int(2)]).unwrap();
        }
        assert!(t.row(vec![Cell::Int(1), Cell::Int(2)]).is_err());
    }
}
