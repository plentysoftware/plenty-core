//! Food and nutrients, shared by the apps that need them (Plenty Health first; Plenty Recipes' nutrition per serving
//! later). Plenty Core, branch `health-core` (Health design handover §12.1 item 5).
//!
//! - [`Nutrients`] and [`Serving`]: whole numbers only (energy kJ; mass mg; vitamin D and B12 µg). A value nobody
//!   knows is `None` and shows "–", never 0.
//! - [`Product`]: a food from a list, per 100 g (or 100 mL).
//! - [`afcd`]: the Australian food list (FSANZ AFCD), a read-only SQLite file bundled with the app, searched by words.
//! - [`off`]: Open Food Facts: product by barcode and search by words, through Plenty Core's network
//!   ([`plenty_sync::http::Http`]), with the phone-only cache (refreshed after 30 days when online).
//!
//! ```
//! use plenty_nutrition::{Nutrients, grams_from_text};
//! assert_eq!(grams_from_text("30 g"), Some(30));
//! assert_eq!(grams_from_text("250ml"), Some(250));
//! assert_eq!(Nutrients::default().energy_kj, None);
//! ```

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

use serde::{Deserialize, Serialize};

pub mod afcd;
pub mod off;

/// Nutrients, each optional. Mass in mg, vitamin D and B12 in µg, energy in kJ.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nutrients {
    /// Energy (kJ).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_kj: Option<i64>,
    /// Protein (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protein_mg: Option<i64>,
    /// Fat, total (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fat_mg: Option<i64>,
    /// Saturated fat (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub satfat_mg: Option<i64>,
    /// Carbohydrate (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carb_mg: Option<i64>,
    /// Sugars (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sugars_mg: Option<i64>,
    /// Dietary fibre (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fibre_mg: Option<i64>,
    /// Sodium (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sodium_mg: Option<i64>,
    /// Calcium (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calcium_mg: Option<i64>,
    /// Iron (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iron_mg: Option<i64>,
    /// Potassium (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potassium_mg: Option<i64>,
    /// Magnesium (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnesium_mg: Option<i64>,
    /// Vitamin D (µg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vitd_ug: Option<i64>,
    /// Vitamin B12 (µg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b12_ug: Option<i64>,
    /// Caffeine (mg).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caffeine_mg: Option<i64>,
}

/// A named serving: "1 biscuit" is 15 g.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Serving {
    /// "biscuit", "cup", "serving".
    pub name: String,
    /// Grams (or mL) in one.
    pub amount: i64,
}

/// A food from a list (the Australian food list or Open Food Facts).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    /// Its key: `afcd:<food id>` or `off:<barcode>`.
    pub key: String,
    /// Name.
    pub name: String,
    /// Brand.
    #[serde(default)]
    pub brand: String,
    /// Barcode.
    #[serde(default)]
    pub barcode: String,
    /// Nutrients per 100 g or 100 mL.
    #[serde(default)]
    pub per100: Nutrients,
    /// `g` or `mL`.
    #[serde(default)]
    pub per: String,
    /// Named servings.
    #[serde(default)]
    pub servings: Vec<Serving>,
}

/// Whole grams (or mL) from a label's words ("30 g", "250ml", "1.5 kg"); none when there's no amount.
pub fn grams_from_text(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    let num: String = t
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let value: f64 = num.parse().ok()?;
    let unit = t.get(num.len()..).unwrap_or("").trim();
    let factor = match unit {
        u if u.starts_with("kg") || u.starts_with('l') && !u.starts_with("lb") => 1000.0,
        u if u.starts_with("mg") => 0.001,
        u if u.starts_with('g') || u.starts_with("ml") || u.is_empty() => 1.0,
        _ => return None,
    };
    let g = (value * factor).round();
    (g.is_finite() && g > 0.0 && g < 1.0e9).then_some(g as i64)
}

/// Grams (a number from a list) to whole mg.
pub fn g_to_mg(g: Option<f64>) -> Option<i64> {
    g.filter(|v| v.is_finite() && *v >= 0.0 && *v < 1.0e6)
        .map(|v| (v * 1000.0).round() as i64)
}

/// Grams to whole µg.
pub fn g_to_ug(g: Option<f64>) -> Option<i64> {
    g.filter(|v| v.is_finite() && *v >= 0.0 && *v < 1.0e3)
        .map(|v| (v * 1_000_000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_amounts() {
        assert_eq!(grams_from_text("1.5 kg"), Some(1500));
        assert_eq!(grams_from_text("1,5 L"), Some(1500));
        assert_eq!(grams_from_text("2 biscuits"), None);
        assert_eq!(grams_from_text(""), None);
        assert_eq!(grams_from_text("0 g"), None);
        assert_eq!(g_to_mg(Some(0.27)), Some(270));
        assert_eq!(g_to_mg(Some(f64::NAN)), None);
        assert_eq!(g_to_ug(Some(0.000_002_4)), Some(2));
    }
}
