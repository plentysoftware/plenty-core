//! What the people pieces show (`ui/people.slint`; Plenty Talk design handover 1.0.0 §12, branch `talk-core`; Plenty
//! Core 0.34.0 plan 2.10): a person's initial, the letters down a long list, the text colour that reads on a person's
//! own colour (the same 4.5:1 rule as the accent), the hang-up colour, and the words a `PeopleRow` speaks for its mark.

/// The theme's hang-up colour (`PlentyTheme.hang-up`, set by the theme glue): End call and Decline, filled, in every
/// theme, with white on it at 4.5:1 or more (`ink`). No piece types its own red.
pub const HANG_UP: u32 = 0xC62828;

/// What a screen reader says for `PeopleRow`'s ✱ (its `mark-label`): an emergency contact, from the words table.
///
/// ```
/// assert_eq!(plenty_ui::people::mark_label(), "Emergency contact");
/// ```
pub fn mark_label() -> &'static str {
    crate::words::word("plenty_core_emergency_contact")
}

/// The initial to show for a name: its first letter or digit, upper case ("#" when there's none).
///
/// ```
/// assert_eq!(plenty_ui::people::initial(" jess lee"), "J");
/// assert_eq!(plenty_ui::people::initial("0400 111 222"), "#");
/// assert_eq!(plenty_ui::people::initial("Émile"), "É");
/// ```
pub fn initial(name: &str) -> String {
    match name.trim().chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".into(),
    }
}

/// The letter a name is filed under in a list (the strip's letter): A to Z, or "#".
pub fn letter(name: &str) -> String {
    let i = initial(name);
    let plain: String = i
        .chars()
        .map(|c| match c {
            'À'..='Å' => 'A',
            'Ç' => 'C',
            'È'..='Ë' => 'E',
            'Ì'..='Ï' => 'I',
            'Ñ' => 'N',
            'Ò'..='Ö' | 'Ø' => 'O',
            'Ù'..='Ü' => 'U',
            'Ý' => 'Y',
            o => o,
        })
        .collect();
    if plain.len() == 1 && plain.chars().all(|c| c.is_ascii_uppercase()) {
        plain
    } else {
        "#".into()
    }
}

/// The strip's letters for names already in order: each letter once, in the order met, and where it starts.
pub fn letters<S: AsRef<str>>(names: &[S]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let l = letter(n.as_ref());
        if out.last().map(|(x, _)| x != &l).unwrap_or(true) && !out.iter().any(|(x, _)| x == &l) {
            out.push((l, i));
        }
    }
    out
}

fn lum(rgb: u32) -> f64 {
    let ch = |s: u32| {
        let v = f64::from((rgb >> s) & 0xFF) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
}

/// The text colour (`0xFFFFFF` or `0x000000`) that reads best on a colour, white when it reaches 4.5:1.
///
/// ```
/// assert_eq!(plenty_ui::people::ink(0x13233F), 0xFFFFFF);
/// assert_eq!(plenty_ui::people::ink(0xFFD166), 0x000000);
/// ```
pub fn ink(rgb: u32) -> u32 {
    let l = lum(rgb);
    let white = 1.05 / (l + 0.05);
    let black = (l + 0.05) / 0.05;
    if white >= 4.5 && white >= black {
        0xFFFFFF
    } else {
        0x000000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_down_the_list() {
        let names = ["Amy", "Ann", "Ben", "émile", "Zoe", "0400 111 222"];
        let l = letters(&names);
        assert_eq!(
            l,
            vec![
                ("A".to_string(), 0),
                ("B".to_string(), 2),
                ("E".to_string(), 3),
                ("Z".to_string(), 4),
                ("#".to_string(), 5)
            ]
        );
        assert_eq!(letter("Ωmega"), "#");
        assert_eq!(initial(""), "#");
    }

    #[test]
    fn readable_ink() {
        for c in [
            0x13233F, 0x0E4A4A, 0x1E4FB3, 0xC0265E, 0x17A35B, 0xFFD166, 0xFFB703, 0xFFC23D,
        ] {
            let i = ink(c);
            let (a, b) = (lum(c), lum(i));
            let (hi, lo) = if a > b { (a, b) } else { (b, a) };
            assert!((hi + 0.05) / (lo + 0.05) >= 4.5, "{c:06X}");
        }
    }

    #[test]
    fn white_reads_on_the_hang_up_colour() {
        assert_eq!(ink(HANG_UP), 0xFFFFFF);
        assert!(1.05 / (lum(HANG_UP) + 0.05) >= 4.5);
    }
}
