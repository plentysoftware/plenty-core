//! Android's content stores row by row (docs/SHELL.md "Rows"; branch `talk-core`): the contacts, the call log, the
//! SMS and MMS stores, read and written through the shell's `PlentyRows` with the app's own permissions. The shapes
//! (which columns mean what) are the app's; this only carries rows as JSON.

use serde_json::{json, Map, Value};

/// A query.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query {
    /// The store's address (`content://…`).
    pub uri: String,
    /// The columns (empty: all).
    pub columns: Vec<String>,
    /// The condition, with `?` for each of `args`.
    pub filter: Option<String>,
    /// The condition's values.
    pub args: Vec<String>,
    /// The order.
    pub order: Option<String>,
    /// At most this many rows.
    pub max: usize,
}

impl Query {
    /// All of a store, at most 5000 rows.
    pub fn new(uri: &str) -> Query {
        Query {
            uri: uri.into(),
            max: 5000,
            ..Query::default()
        }
    }

    /// Only these columns.
    pub fn columns(mut self, cols: &[&str]) -> Query {
        self.columns = cols.iter().map(|c| c.to_string()).collect();
        self
    }

    /// Only rows matching a condition.
    pub fn filter(mut self, filter: &str, args: &[&str]) -> Query {
        self.filter = Some(filter.into());
        self.args = args.iter().map(|a| a.to_string()).collect();
        self
    }

    /// In this order.
    pub fn order(mut self, order: &str) -> Query {
        self.order = Some(order.into());
        self
    }

    /// At most this many.
    pub fn max(mut self, max: usize) -> Query {
        self.max = max;
        self
    }

    /// As the Java reads it.
    pub fn to_json(&self) -> String {
        let mut m = Map::new();
        m.insert("uri".into(), json!(self.uri));
        if !self.columns.is_empty() {
            m.insert("columns".into(), json!(self.columns));
        }
        if let Some(f) = &self.filter {
            m.insert("where".into(), json!(f));
            m.insert("args".into(), json!(self.args));
        }
        if let Some(o) = &self.order {
            m.insert("order".into(), json!(o));
        }
        m.insert("max".into(), json!(self.max));
        Value::Object(m).to_string()
    }
}

/// One row: column → value (blobs as base64 text).
pub type Row = Map<String, Value>;

/// The rows from the Java's JSON (bad JSON is none).
pub fn parse_rows(json: &str) -> Vec<Row> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Array(a)) => a
            .into_iter()
            .filter_map(|v| match v {
                Value::Object(o) => Some(o),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// One change in a [`batch`]: insert, update or delete, with the values, a condition, and the earlier inserts whose
/// new ids go into columns (`back`: column → the earlier op's place).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Op {
    /// `insert`, `update` or `delete`.
    pub op: String,
    /// The store's address.
    pub uri: String,
    /// The values.
    pub values: Map<String, Value>,
    /// The condition.
    pub filter: Option<(String, Vec<String>)>,
    /// Column → an earlier op's place.
    pub back: Vec<(String, usize)>,
}

impl Op {
    /// As the Java reads it.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("op".into(), json!(self.op));
        m.insert("uri".into(), json!(self.uri));
        if !self.values.is_empty() {
            m.insert("values".into(), Value::Object(self.values.clone()));
        }
        if let Some((w, a)) = &self.filter {
            m.insert("where".into(), json!(w));
            m.insert("args".into(), json!(a));
        }
        if !self.back.is_empty() {
            let b: Map<String, Value> = self
                .back
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect();
            m.insert("back".into(), Value::Object(b));
        }
        Value::Object(m)
    }
}

/// A whole batch for a store's authority, as the Java reads it.
pub fn batch_json(authority: &str, ops: &[Op]) -> String {
    json!({"authority": authority, "ops": ops.iter().map(Op::to_json).collect::<Vec<_>>()})
        .to_string()
}

/// The words for a failed read: the Java's reason, or, with none (the call itself didn't reach Android), so.
pub fn failure_words(why: &str) -> String {
    let why = why.trim();
    if why.is_empty() {
        "the rows couldn't be read (Android wasn't reached)".to_string()
    } else {
        why.to_string()
    }
}

#[cfg(target_os = "android")]
mod android {
    use super::{batch_json, failure_words, parse_rows, Op, Query, Row};
    use crate::jcall::{self, Arg};
    use crate::phone::Phone;

    const ROWS: &str = "org.plentysoftware.shell.PlentyRows";

    /// Reads rows, or `None` when not allowed or the store isn't there.
    pub fn query(phone: &Phone, q: &Query) -> Option<Vec<Row>> {
        jcall::text(phone, ROWS, "query", true, &[Arg::S(&q.to_json())]).map(|t| parse_rows(&t))
    }

    /// Reads rows, or says why it couldn't (Plenty Core 0.34.5): "not there" when Android has no such store, else the
    /// failure's kind and Android's own words with every digit as `#` ("SecurityException: Permission Denial: …"),
    /// safe for the app's log. Talk's contacts read logs it before trying again.
    pub fn query_why(phone: &Phone, q: &Query) -> Result<Vec<Row>, String> {
        if let Some(rows) = query(phone, q) {
            return Ok(rows);
        }
        // the Java keeps the reason for this thread, so it's the same call's
        let why = jcall::text(phone, ROWS, "lastFailure", false, &[]).unwrap_or_default();
        Err(failure_words(&why))
    }

    /// Adds a row: its address, or `None`.
    pub fn insert(
        phone: &Phone,
        uri: &str,
        values: &serde_json::Map<String, serde_json::Value>,
    ) -> Option<String> {
        let j = serde_json::json!({"uri": uri, "values": values}).to_string();
        jcall::text(phone, ROWS, "insert", true, &[Arg::S(&j)]).filter(|s| !s.is_empty())
    }

    /// Changes rows: how many, or `None` when not allowed.
    pub fn update(
        phone: &Phone,
        uri: &str,
        values: &serde_json::Map<String, serde_json::Value>,
        filter: &str,
        args: &[&str],
    ) -> Option<i32> {
        let j = serde_json::json!({"uri": uri, "values": values, "where": filter, "args": args})
            .to_string();
        jcall::int(phone, ROWS, "update", true, &[Arg::S(&j)]).filter(|n| *n >= 0)
    }

    /// Deletes rows: how many, or `None` when not allowed.
    pub fn delete(phone: &Phone, uri: &str, filter: &str, args: &[&str]) -> Option<i32> {
        let j = serde_json::json!({"uri": uri, "where": filter, "args": args}).to_string();
        jcall::int(phone, ROWS, "delete", true, &[Arg::S(&j)]).filter(|n| *n >= 0)
    }

    /// Several changes, all or none: each op's new address ("" for changes), or `None` when it didn't go through.
    pub fn batch(phone: &Phone, authority: &str, ops: &[Op]) -> Option<Vec<String>> {
        let t = jcall::text(
            phone,
            ROWS,
            "batch",
            true,
            &[Arg::S(&batch_json(authority, ops))],
        )?;
        serde_json::from_str(&t).ok()
    }

    /// Several changes, all or none, or says why they didn't go through (Plenty Core 0.34.9; Talk's contact writes
    /// told the person to allow contacts when the permission was there and something else had failed): the failure's
    /// kind and Android's own words with every digit as `#`, as [`query_why`] says them, safe for the app's log and
    /// for the words the app shows ("OperationApplicationException: …").
    pub fn batch_why(phone: &Phone, authority: &str, ops: &[Op]) -> Result<Vec<String>, String> {
        if let Some(done) = batch(phone, authority, ops) {
            return Ok(done);
        }
        let why = jcall::text(phone, ROWS, "lastFailure", false, &[]).unwrap_or_default();
        if why.trim().is_empty() {
            return Err("the changes didn't go through (Android gave no reason)".to_string());
        }
        Err(failure_words(&why))
    }

    /// A stream's bytes (base64), at most `max` bytes.
    pub fn read(phone: &Phone, uri: &str, max: i32) -> Option<String> {
        jcall::call(
            phone,
            "read",
            ROWS,
            "read",
            true,
            &[Arg::S(uri), Arg::I(max)],
            "Ljava/lang/String;",
        )
        .ok()
        .and_then(|r| match r {
            jcall::Ret::S(s) => s,
            _ => None,
        })
    }

    /// Writes bytes (base64) to a stream address.
    pub fn write(phone: &Phone, uri: &str, base64: &str) -> bool {
        jcall::yes(phone, ROWS, "write", true, &[Arg::S(uri), Arg::S(base64)])
    }
}

#[cfg(target_os = "android")]
pub use android::{batch, batch_why, delete, insert, query, query_why, read, update, write};

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn queries_and_batches_for_the_java() {
        let q = Query::new("content://sms")
            .columns(&["_id", "body"])
            .filter("thread_id = ?", &["3"])
            .order("date DESC")
            .max(50);
        assert_eq!(
            q.to_json(),
            r#"{"uri":"content://sms","columns":["_id","body"],"where":"thread_id = ?","args":["3"],"order":"date DESC","max":50}"#
        );
        let rows = parse_rows(r#"[{"_id":1,"body":"hi"},5]"#);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["body"], "hi");
        assert!(parse_rows("nope").is_empty());
        let mut values = Map::new();
        values.insert("account_type".into(), Value::Null);
        let ops = vec![
            Op {
                op: "insert".into(),
                uri: "content://com.android.contacts/raw_contacts".into(),
                values,
                ..Op::default()
            },
            Op {
                op: "insert".into(),
                uri: "content://com.android.contacts/data".into(),
                back: vec![("raw_contact_id".into(), 0)],
                ..Op::default()
            },
        ];
        let b = batch_json("com.android.contacts", &ops);
        assert!(b.contains(r#""back":{"raw_contact_id":0}"#));
    }

    #[test]
    fn a_failed_read_says_why() {
        assert_eq!(
            failure_words(" SecurityException: Permission Denial "),
            "SecurityException: Permission Denial"
        );
        assert_eq!(failure_words("not there"), "not there");
        assert!(failure_words("").contains("wasn't reached"));
    }
}
