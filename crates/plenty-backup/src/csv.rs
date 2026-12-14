//! Spreadsheet cells written safely (Standard §4.4: `csv`, "with Plenty Core's formula guard on export"): a cell
//! that starts like a formula (`=`, `+`, `-`, `@`, a tab or a return) gets a `'` in front, so a spreadsheet shows
//! it as words and never runs it. Apps write their own columns; the guard and the quoting are here, once.
//!
//! ```
//! use plenty_backup::csv;
//! assert_eq!(csv::cell("=SUM(A1)", csv::Quote::Always), "\"'=SUM(A1)\"");
//! assert_eq!(csv::line(&["a,b", "c"], csv::Quote::WhenNeeded), "\"a,b\",c\r\n");
//! ```

/// When a cell goes in quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quote {
    /// Every cell (Plenty Budget's activity CSV).
    Always,
    /// Only a cell with a comma, a quote or a line break in it.
    WhenNeeded,
}

/// Whether `s` would start a formula in a spreadsheet.
pub fn looks_like_formula(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'))
}

/// `s` with a `'` in front when it would start a formula.
pub fn guard(s: &str) -> String {
    if looks_like_formula(s) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

/// One cell, guarded and quoted (a quote inside is doubled).
pub fn cell(s: &str, quote: Quote) -> String {
    let v = guard(s);
    if quote == Quote::Always || v.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v
    }
}

/// One row of cells joined by commas, ending `\r\n`.
pub fn line<S: AsRef<str>>(cells: &[S], quote: Quote) -> String {
    let mut out = cells
        .iter()
        .map(|c| cell(c.as_ref(), quote))
        .collect::<Vec<_>>()
        .join(",");
    out.push_str("\r\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_never_run() {
        for s in ["=1+1", "+61 400", "-5", "@SUM", "\tx", "\rx"] {
            assert!(guard(s).starts_with('\''), "{s:?}");
        }
        assert_eq!(guard("Milk"), "Milk");
        assert_eq!(guard(""), "");
        assert_eq!(guard("−12.50"), "−12.50");
    }

    #[test]
    fn quoting() {
        assert_eq!(cell("say \"hi\"", Quote::Always), "\"say \"\"hi\"\"\"");
        assert_eq!(cell("plain", Quote::WhenNeeded), "plain");
        assert_eq!(cell("two\nlines", Quote::WhenNeeded), "\"two\nlines\"");
        assert_eq!(line(&["a", "b"], Quote::Always), "\"a\",\"b\"\r\n");
    }
}
