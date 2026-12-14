//! The number keypad (`NumberKeypad`: 1 to 9, 00, 0 and delete; Clock handover §5.5, the keys as Calculator draws
//! them): what the typed digits become after a key, and a timer's hours, minutes and seconds from them.
//!
//! ```
//! use plenty_ui::keypad::{press, hms};
//! let mut typed = String::new();
//! for k in ["1", "00", "0", "del"] {
//!     typed = press(&typed, k, 6);
//! }
//! assert_eq!(typed, "100");
//! assert_eq!(hms(&typed), (0, 1, 0), "the last two digits are seconds, as on a kitchen timer");
//! ```

/// The digits after a key: "0" to "9" and "00" add (never past `max` digits; leading zeros are dropped), "del" takes
/// the last one off, "clear" (the delete key held) empties it. Anything else changes nothing.
pub fn press(typed: &str, key: &str, max: usize) -> String {
    let mut out: String = typed.chars().filter(char::is_ascii_digit).collect();
    match key {
        "del" => {
            out.pop();
        }
        "clear" => out.clear(),
        k if !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()) => {
            for c in k.chars() {
                if out.is_empty() && c == '0' {
                    continue;
                }
                if out.len() < max {
                    out.push(c);
                }
            }
        }
        _ => {}
    }
    out
}

/// Hours, minutes and seconds from typed digits, filled from the right ("130" is 1 minute 30 seconds; "1000" is 10
/// minutes). Only the last six digits count; minutes and seconds may be over 59 as typed ("90" is 90 seconds), for
/// the app to total up.
pub fn hms(typed: &str) -> (u32, u32, u32) {
    let digits: Vec<u32> = typed.chars().filter_map(|c| c.to_digit(10)).collect();
    let at = |from_right: usize| -> u32 {
        digits
            .len()
            .checked_sub(from_right + 1)
            .and_then(|i| digits.get(i))
            .copied()
            .unwrap_or(0)
    };
    (at(5) * 10 + at(4), at(3) * 10 + at(2), at(1) * 10 + at(0))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(press("", "0", 6), "", "no leading zeros");
        assert_eq!(press("", "00", 6), "");
        assert_eq!(press("1", "00", 6), "100");
        assert_eq!(
            press("12345", "00", 6),
            "123450",
            "never past the most digits"
        );
        assert_eq!(press("123456", "7", 6), "123456");
        assert_eq!(press("12", "del", 6), "1");
        assert_eq!(press("", "del", 6), "");
        assert_eq!(press("12", "clear", 6), "");
        assert_eq!(press("12", "x", 6), "12");
        assert_eq!(press("12", "", 6), "12");
    }

    #[test]
    fn hours_minutes_seconds() {
        assert_eq!(hms(""), (0, 0, 0));
        assert_eq!(hms("5"), (0, 0, 5));
        assert_eq!(hms("1000"), (0, 10, 0));
        assert_eq!(hms("13000"), (1, 30, 0));
        assert_eq!(hms("994321"), (99, 43, 21));
        assert_eq!(hms("90"), (0, 0, 90));
    }
}
