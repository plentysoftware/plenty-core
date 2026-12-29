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
    /// Android may pause the batch before this op (`withYieldAllowed`; Plenty Core 0.35.1, C-T4): set on each record's
    /// first op ([`yield_at_records`]), so a batch can be longer than Android's 500 ops between pauses.
    pub yield_allowed: bool,
}

/// Lets Android pause before each record's first op: every op after the first that takes no earlier op's new id (a
/// contact's raw contact, not its rows). Talk's contacts went in parts of 100 ops until this (Plenty Core 0.35.1, C-T4).
///
/// ```
/// use plenty_shell::rows::{yield_at_records, Op};
/// let raw = || Op { op: "insert".into(), ..Op::default() };
/// let row = |at| Op { op: "insert".into(), back: vec![("raw_contact_id".into(), at)], ..Op::default() };
/// let mut ops = vec![raw(), row(0), raw(), row(2)];
/// yield_at_records(&mut ops);
/// assert_eq!(ops.iter().map(|o| o.yield_allowed).collect::<Vec<_>>(), [false, false, true, false]);
/// ```
pub fn yield_at_records(ops: &mut [Op]) {
    for (i, o) in ops.iter_mut().enumerate() {
        o.yield_allowed = i > 0 && o.back.is_empty();
    }
}

/// What one op of a batch did ([`batch_done`]): an insert's new row's address ("" otherwise), and how many rows it
/// changed (-1 when Android didn't say).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Done {
    /// The new row's address, for an insert.
    pub uri: String,
    /// The rows changed, -1 when not said.
    pub count: i64,
}

/// The batch's answers as the Java gives them, checked: an update that changed no rows wasn't saved (Plenty Core
/// 0.35.1, C-T5: a contact deleted meanwhile), and says which op it was.
///
/// ```
/// use plenty_shell::rows::{check_done, Op};
/// let ops = [Op { op: "insert".into(), ..Op::default() }, Op { op: "update".into(), ..Op::default() }];
/// let done = check_done(&ops, r#"[{"uri":"content://x/1","count":-1},{"uri":"","count":1}]"#).unwrap();
/// assert_eq!(done[0].uri, "content://x/1");
/// assert!(check_done(&ops, r#"[{"uri":"content://x/1","count":-1},{"uri":"","count":0}]"#).unwrap_err().contains("op 2 of 2"));
/// assert!(check_done(&ops, "nope").is_err());
/// ```
pub fn check_done(ops: &[Op], answer: &str) -> Result<Vec<Done>, String> {
    let done: Vec<Done> = serde_json::from_str(answer)
        .map_err(|_| "Android's answer to the changes couldn't be read".to_string())?;
    if done.len() != ops.len() {
        return Err(format!(
            "Android answered {} of the {} changes",
            done.len(),
            ops.len()
        ));
    }
    for (i, (o, d)) in ops.iter().zip(&done).enumerate() {
        if o.op == "update" && d.count == 0 {
            return Err(format!(
                "an update changed no rows (op {} of {}), so it wasn't saved",
                i + 1,
                ops.len()
            ));
        }
    }
    Ok(done)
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
        if self.yield_allowed {
            m.insert("yield".into(), json!(true));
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
    use super::{batch_json, check_done, failure_words, parse_rows, Done, Op, Query, Row};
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
    ///
    /// Plenty Core 0.35.1 (C-T5): every failure has its reason (an Error in Android too), and an update that changed no
    /// rows counts as not saved.
    pub fn batch_why(phone: &Phone, authority: &str, ops: &[Op]) -> Result<Vec<String>, String> {
        batch_done(phone, authority, ops).map(|d| d.into_iter().map(|x| x.uri).collect())
    }

    /// Several changes, all or none, with what each did (Plenty Core 0.35.1, C-T5): each op's new address and rows
    /// changed, or why not (an update that changed no rows wasn't saved).
    pub fn batch_done(phone: &Phone, authority: &str, ops: &[Op]) -> Result<Vec<Done>, String> {
        match jcall::text(
            phone,
            ROWS,
            "batchDone",
            true,
            &[Arg::S(&batch_json(authority, ops))],
        ) {
            Some(t) => check_done(ops, &t),
            None => {
                let why = jcall::text(phone, ROWS, "lastFailure", false, &[]).unwrap_or_default();
                Err(failure_words(&why))
            }
        }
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
pub use android::{
    batch, batch_done, batch_why, delete, insert, query, query_why, read, update, write,
};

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
        assert!(!b.contains("yield"));
        let mut ops = ops;
        yield_at_records(&mut ops);
        ops.push(Op {
            op: "insert".into(),
            yield_allowed: true,
            ..Op::default()
        });
        let b = batch_json("com.android.contacts", &ops);
        assert_eq!(b.matches(r#""yield":true"#).count(), 1);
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
