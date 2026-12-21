//! What the people pieces show (`ui/people.slint`; Plenty Talk design handover 1.0.0 §12, branch `talk-core`; Plenty
//! Core 0.34.0 plan 2.10): a person's initial, the letters down a long list, the text colour that reads on a person's
//! own colour (the same 4.5:1 rule as the accent), the hang-up colour, and the words a `PeopleRow` speaks for its mark.

/// The theme's hang-up colour (`PlentyTheme.hang-up`, set by the theme glue): End call and Decline, filled, in every
/// theme, with white on it at 4.5:1 or more (`ink`). No piece types its own red.
pub const HANG_UP: u32 = 0xC62828;

/// The call bar's green (Plenty Core 0.34.1; Declan's look-book answer 14 and Talk's DB-02): the band's colour while
/// the person hasn't chosen their own accent, in every app, Phone and Contacts (whose own accent is yellow) included.
pub const CALL_GREEN: u32 = 0x17A35B;

/// The call bar's colour while the call is muted (Talk's DB-07): the family palette's Orange (Make it yours' list).
pub const CALL_MUTED: u32 = 0xF2994A;

/// The call bar's colour (`PlentyTheme.call`, set by the theme glue): the accent the person chose in Make it yours,
/// or [`CALL_GREEN`] when they haven't chosen one.
///
/// ```
/// use plenty_ui::people::{call_colour, CALL_GREEN};
/// assert_eq!(call_colour(None), CALL_GREEN);
/// assert_eq!(call_colour(Some(0xFF2E86DE)), 0x2E86DE);
/// ```
pub fn call_colour(chosen_accent: Option<u32>) -> u32 {
    chosen_accent.map(|a| a & 0xFF_FFFF).unwrap_or(CALL_GREEN)
}

/// One row of the sound chooser (Plenty Core 0.34.1; Talk's DB-01): where the call's sound can go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundChoice {
    /// What to hand `plenty_shell::telecom::route`: `earpiece`, `speaker`, `headset`, `bluetooth`, or
    /// `bluetooth:<address>` for one Bluetooth device.
    pub route: String,
    /// The Core icon's name (`plenty_ui::icons::svg`).
    pub icon: &'static str,
    /// The row's name ("Phone", "Speaker", "Bluetooth", "Wired headset").
    pub title: String,
    /// The line under it: a Bluetooth device's own name ("" for none).
    pub line: String,
    /// Where the sound goes now.
    pub chosen: bool,
}

/// The sound chooser's rows, in the family order: Phone (the earpiece) and Speaker; then Bluetooth, one row per
/// connected device with its own name under it, only while one is connected; then Wired headset, only while one is
/// plugged in. Only the routes the phone offers now (`routes`, as the in-call service gives them) are listed.
/// `devices` are the connected Bluetooth devices as (address, name); `route_now` and `device_now` say where the sound
/// goes now.
///
/// ```
/// use plenty_ui::people::sound_choices;
/// let routes = ["earpiece".to_string(), "speaker".into(), "bluetooth".into()];
/// let devices = [("AA:BB".to_string(), "Kitchen speaker".to_string())];
/// let rows = sound_choices(&routes, &devices, "bluetooth", "AA:BB");
/// let names: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
/// assert_eq!(names, ["Phone", "Speaker", "Bluetooth"]);
/// assert_eq!(rows[2].line, "Kitchen speaker");
/// assert_eq!(rows[2].route, "bluetooth:AA:BB");
/// assert!(rows[2].chosen && !rows[0].chosen);
/// ```
pub fn sound_choices(
    routes: &[String],
    devices: &[(String, String)],
    route_now: &str,
    device_now: &str,
) -> Vec<SoundChoice> {
    let has = |r: &str| routes.iter().any(|x| x == r);
    let word = |k: &str| crate::words::word(k).to_string();
    let mut out = Vec::new();
    if has("earpiece") {
        out.push(SoundChoice {
            route: "earpiece".into(),
            icon: "earpiece",
            title: word("plenty_core_sound_phone"),
            line: String::new(),
            chosen: route_now == "earpiece",
        });
    }
    if has("speaker") {
        out.push(SoundChoice {
            route: "speaker".into(),
            icon: "speaker",
            title: word("plenty_core_sound_speaker"),
            line: String::new(),
            chosen: route_now == "speaker",
        });
    }
    if has("bluetooth") {
        if devices.is_empty() {
            out.push(SoundChoice {
                route: "bluetooth".into(),
                icon: "bluetooth",
                title: word("plenty_core_sound_bluetooth"),
                line: String::new(),
                chosen: route_now == "bluetooth",
            });
        }
        for (address, name) in devices {
            // with one device, it's the one in use; with more, the one Android says is active
            let active = devices.len() == 1 || device_now == address.as_str();
            out.push(SoundChoice {
                route: format!("bluetooth:{address}"),
                icon: "bluetooth",
                title: word("plenty_core_sound_bluetooth"),
                line: name.clone(),
                chosen: route_now == "bluetooth" && active,
            });
        }
    }
    if has("headset") {
        out.push(SoundChoice {
            route: "headset".into(),
            icon: "headset",
            title: word("plenty_core_sound_headset"),
            line: String::new(),
            chosen: route_now == "headset",
        });
    }
    out
}

/// Whether the call's sound is away from the earpiece (the Speaker key is drawn on, in the accent: Talk's part 2
/// decision 2).
///
/// ```
/// assert!(!plenty_ui::people::sound_away("earpiece"));
/// assert!(plenty_ui::people::sound_away("bluetooth"));
/// ```
pub fn sound_away(route_now: &str) -> bool {
    !route_now.is_empty() && route_now != "earpiece"
}

/// The sound chooser's title ("Where the sound goes").
pub fn sound_title() -> &'static str {
    crate::words::word("plenty_core_sound_title")
}

/// What a waiting call's screen says once its ringing is silenced ("Ringing silenced"; Talk's part 2 decision 4).
pub fn ringing_silenced() -> &'static str {
    crate::words::word("plenty_core_ringing_silenced")
}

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
#[allow(clippy::indexing_slicing)]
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
    fn the_call_bar_reads_in_green_and_orange() {
        for c in [CALL_GREEN, CALL_MUTED] {
            let i = ink(c);
            let (a, b) = (lum(c), lum(i));
            let (hi, lo) = if a > b { (a, b) } else { (b, a) };
            assert!((hi + 0.05) / (lo + 0.05) >= 4.5, "{c:06X}");
        }
    }

    #[test]
    fn the_sound_chooser_lists_only_what_is_there() {
        let r = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // just the phone: Phone and Speaker
        let rows = sound_choices(&r(&["earpiece", "speaker"]), &[], "earpiece", "");
        assert_eq!(rows.len(), 2);
        assert!(rows[0].chosen && rows[0].icon == "earpiece");
        // a headset plugged in: Android offers no earpiece
        let rows = sound_choices(&r(&["speaker", "headset"]), &[], "headset", "");
        assert_eq!(
            rows.iter().map(|x| x.route.as_str()).collect::<Vec<_>>(),
            ["speaker", "headset"]
        );
        assert!(rows[1].chosen);
        // two Bluetooth devices: one row each, the active one chosen
        let devices = [
            ("A".to_string(), "Car".to_string()),
            ("B".to_string(), "Earbuds".to_string()),
        ];
        let routes = r(&["earpiece", "speaker", "bluetooth"]);
        let rows = sound_choices(&routes, &devices, "bluetooth", "B");
        assert_eq!(rows.len(), 4);
        assert!(!rows[2].chosen && rows[3].chosen);
        assert_eq!(rows[3].line, "Earbuds");
        // every row's icon is one of Core's
        for x in &rows {
            assert!(crate::icons::svg(x.icon).is_some(), "{}", x.icon);
            let key = format!("plenty_core_sound_{}", x.icon.replace("earpiece", "phone"));
            assert!(crate::words::has(&key), "{key}");
        }
        assert!(crate::words::has("plenty_core_sound_title"));
        assert!(crate::words::has("plenty_core_ringing_silenced"));
    }

    #[test]
    fn white_reads_on_the_hang_up_colour() {
        assert_eq!(ink(HANG_UP), 0xFFFFFF);
        assert!(1.05 / (lum(HANG_UP) + 0.05) >= 4.5);
    }
}
