//! The pieces every tool screen shares (Calculator handover §5.6): what's typed in a number box, read the way the
//! region writes numbers; and the Answers card's rows. The Slint pieces `AnswersCard`, `Stepper` and `TextBox` (with
//! the decimal keyboard) draw them.
//!
//! ```
//! use plenty_ui::tools::number;
//! assert_eq!(number("1,234.5", '.', ',').as_deref(), Some("1234.5"));
//! // a comma for the decimal mark (much of Europe), and a point always works too
//! assert_eq!(number("12,5", ',', '.').as_deref(), Some("12.5"));
//! assert_eq!(number("12.5", ',', '.').as_deref(), Some("12.5"));
//! assert_eq!(number("12,5,0", ',', '.'), None);
//! ```

/// What's typed in a number box, as a plain number ("-1234.5": a point for the decimal, no thousands marks), or None
/// when it isn't one. `decimal` and `thousands` are the region's marks. The region's decimal mark is the decimal; a
/// point always works as the decimal too, unless the region's decimal is also typed; thousands marks and spaces are
/// left out.
pub fn number(text: &str, decimal: char, thousands: char) -> Option<String> {
    let t: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{a0}' && *c != '\u{202f}')
        .collect();
    if t.is_empty() {
        return None;
    }
    let (sign, body) = match t.strip_prefix(['-', '−']) {
        Some(rest) => ("-", rest),
        None => ("", t.as_str()),
    };
    let mut point: Option<char> = None;
    if body.contains(decimal) {
        point = Some(decimal);
    } else if decimal != '.' && body.matches('.').count() == 1 {
        // "a point always works": a single point is the decimal where the region writes a comma
        point = Some('.');
    } else if decimal == '.' && body.contains('.') {
        point = Some('.');
    }
    let mut out = String::from(sign);
    let mut seen_point = false;
    let mut digits = 0;
    let chars: Vec<char> = body.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if Some(c) == point {
            if seen_point {
                return None;
            }
            seen_point = true;
            out.push('.');
        } else if c.is_ascii_digit() {
            digits += 1;
            out.push(c);
        } else if c == thousands || c == '.' || c == ',' || c == '\'' {
            // a thousands mark (the region's, or another region's): after a digit, before exactly three digits
            let three = chars
                .get(i + 1..i + 4)
                .is_some_and(|d| d.iter().all(char::is_ascii_digit));
            let then = chars.get(i + 4).is_none_or(|d| !d.is_ascii_digit());
            if seen_point || digits == 0 || !three || !then {
                return None;
            }
        } else {
            return None;
        }
    }
    (digits > 0).then_some(out)
}

/// One row of an Answers card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its label ("Weekly").
    pub label: String,
    /// The value as shown ("$1,235.00"), or None when there's nothing to show yet ("—").
    pub value: Option<String>,
    /// The main answer: bigger, in the accent.
    pub main: bool,
}

impl Answer {
    /// What the card shows for the value: the value, or "—".
    pub fn shown(&self) -> String {
        self.value.clone().unwrap_or_else(|| "—".to_string())
    }
}

/// A stepper's new value after − or + (`by` is −1 or 1), kept between `min` and `max`.
pub fn step(value: i64, by: i64, min: i64, max: i64) -> i64 {
    value.saturating_add(by).clamp(min, max)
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
    fn numbers_as_people_type_them() {
        // Australia
        assert_eq!(number("32.50", '.', ','), Some("32.50".into()));
        assert_eq!(number(" 1 284 000 ", '.', ','), Some("1284000".into()));
        assert_eq!(number("−5", '.', ','), Some("-5".into()));
        assert_eq!(number("-.5", '.', ','), Some("-.5".into()));
        // Germany: 1.234,5
        assert_eq!(number("1.234,5", ',', '.'), Some("1234.5".into()));
        assert_eq!(number("1.234.567", ',', '.'), Some("1234567".into()));
        // Switzerland: 1'234.5
        assert_eq!(number("1'234.5", '.', '\''), Some("1234.5".into()));
        // not numbers
        for bad in ["", "-", ".", "abc", "1.2.3", "12x", "1,5,5"] {
            assert_eq!(number(bad, '.', ','), None, "{bad}");
        }
        assert_eq!(number("1,5,5", ',', '.'), None);
    }

    #[test]
    fn answers_and_steppers() {
        let a = Answer {
            label: "Weekly".into(),
            value: None,
            main: true,
        };
        assert_eq!(a.shown(), "—");
        assert_eq!(step(1, -1, 1, 50), 1);
        assert_eq!(step(2, 1, 1, 50), 3);
        assert_eq!(step(50, 1, 1, 50), 50);
    }
}
