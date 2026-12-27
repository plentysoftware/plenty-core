//! Household defaults and Use device default (Plenty Core 0.35.0; Declan's feedback 14; the Standard 5.0.1 §0c
//! points 19 and 20). Every Format row and the theme start at Use device default. An admin may set household
//! defaults at server set-up (Plenty Connect 0.36.0's `household-defaults`: hello's `household.defaults`); they apply
//! to people who join after they were set, once, at joining: people already joined keep theirs, and anyone can still
//! change their own. Only a row still at Use device default takes the household's value.
//!
//! ```
//! use plenty_ui::household::at_join;
//! use plenty_ui::shared::Shared;
//! let hello = serde_json::json!({ "household": { "defaults": { "timeFormat": "24", "theme": "light" } } });
//! let mut s = Shared::default();
//! assert_eq!(at_join(&mut s, &hello), vec!["plenty_region_hours", "plenty_theme_mode"]);
//! assert_eq!(s.region.hours, "24");
//! ```

use serde_json::Value;

use crate::shared::Shared;
use crate::theme::{BLACK, DARK, FOLLOW_PHONE, LIGHT};

/// The date patterns the household's `dateFormat` stands for.
fn date_pattern(v: &str) -> Option<&'static str> {
    match v {
        "dmy" => Some("dd/MM/yyyy"),
        "mdy" => Some("MM/dd/yyyy"),
        "ymd" => Some("yyyy-MM-dd"),
        _ => None,
    }
}

/// The first day of the week as Format keeps it (1 Sunday .. 7 Saturday).
fn first_day(v: &str) -> Option<&'static str> {
    match v {
        "sunday" => Some("1"),
        "monday" => Some("2"),
        "saturday" => Some("7"),
        _ => None,
    }
}

/// Applies the household's defaults (`(key, value)`, as `plenty_sync::privacy::household_defaults` reads them) to
/// the rows still at Use device default. Gives the settings keys it changed, so the app saves them.
pub fn apply(s: &mut Shared, defaults: &[(String, String)]) -> Vec<&'static str> {
    let mut changed = Vec::new();
    for (k, v) in defaults {
        let v = v.trim();
        match k.as_str() {
            "timeFormat" if s.region.hours.is_empty() && (v == "12" || v == "24") => {
                s.region.hours = v.to_string();
                changed.push("plenty_region_hours");
            }
            "dateFormat" if s.region.date.is_empty() => {
                if let Some(p) = date_pattern(v) {
                    s.region.date = p.to_string();
                    changed.push("plenty_region_date");
                }
            }
            "units" if s.region.units.is_empty() && (v == "metric" || v == "imperial") => {
                s.region.units = v.to_string();
                changed.push("plenty_region_units");
                if s.region.temperature.is_empty() {
                    s.region.temperature = if v == "imperial" { "f" } else { "c" }.to_string();
                    changed.push("plenty_format_temperature");
                }
            }
            "currency"
                if s.region.currency.is_empty()
                    && v.len() == 3
                    && v.chars().all(|c| c.is_ascii_uppercase()) =>
            {
                s.region.currency = v.to_string();
                changed.push("plenty_format_currency");
            }
            "firstDay" if s.region.week.is_empty() => {
                if let Some(d) = first_day(v) {
                    s.region.week = d.to_string();
                    changed.push("plenty_region_week");
                }
            }
            "theme" if s.choices.theme_mode == FOLLOW_PHONE => {
                let mode = match v {
                    "black" => Some(BLACK),
                    "dark" => Some(DARK),
                    "light" => Some(LIGHT),
                    _ => None,
                };
                if let Some(m) = mode {
                    s.choices.theme_mode = m;
                    changed.push("plenty_theme_mode");
                }
            }
            _ => {}
        }
    }
    changed.sort_unstable();
    changed
}

/// At joining (once, from the first hello after Join): the household's defaults onto the rows still at Use device
/// default. Gives the keys changed.
pub fn at_join(s: &mut Shared, hello: &Value) -> Vec<&'static str> {
    apply(s, &plenty_sync::privacy::household_defaults(hello))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn d(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn every_default_lands_on_its_row() {
        let mut s = Shared::default();
        let got = apply(
            &mut s,
            &d(&[
                ("timeFormat", "12"),
                ("dateFormat", "ymd"),
                ("units", "imperial"),
                ("currency", "NZD"),
                ("firstDay", "sunday"),
                ("theme", "black"),
            ]),
        );
        assert_eq!(got.len(), 7);
        assert_eq!(s.region.hours, "12");
        assert_eq!(s.region.date, "yyyy-MM-dd");
        assert_eq!(
            (s.region.units.as_str(), s.region.temperature.as_str()),
            ("imperial", "f")
        );
        assert_eq!(s.region.currency, "NZD");
        assert_eq!(s.region.week, "1");
        assert_eq!(s.choices.theme_mode, BLACK);
    }

    #[test]
    fn a_choice_already_made_is_kept() {
        let mut s = Shared::default();
        s.region.hours = "24".into();
        s.choices.theme_mode = DARK;
        let got = apply(&mut s, &d(&[("timeFormat", "12"), ("theme", "light")]));
        assert!(got.is_empty());
        assert_eq!(s.region.hours, "24");
        assert_eq!(s.choices.theme_mode, DARK);
    }

    #[test]
    fn nonsense_is_left_out() {
        let mut s = Shared::default();
        let got = apply(
            &mut s,
            &d(&[
                ("timeFormat", "13"),
                ("currency", "dollars"),
                ("theme", "pink"),
                ("other", "x"),
            ]),
        );
        assert!(got.is_empty());
        assert_eq!(s, Shared::default());
        assert!(at_join(&mut s, &json!({})).is_empty());
    }
}
