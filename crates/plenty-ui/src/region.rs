//! Language and region, and Format (the Kotlin `PlentyRegion` and `PlentyFormatDefaults`). The region is the
//! phone's unless one is picked; it sets the defaults for units, temperature, currency, how dates are written, 12- or
//! 24-hour time and the first day of the week, and each can be changed on its own.
//!
//! The defaults for every region are the table the Kotlin code writes (`vectors/region/kotlin.json`), carried as
//! it is, but for the family's own fixes in `FIXED_FIRST_DAY` (Australia's week starts on Monday).
//!
//! ```
//! use plenty_ui::region::{Region, Choices};
//! let r = Region::new(Choices::default(), "AU", None, None);
//! assert!(r.metric());
//! assert_eq!(r.currency(), "AUD");
//! assert_eq!(r.date_format(), "dd/MM/yyyy");
//! assert_eq!(r.first_day(), 2); // Monday
//! ```

use std::sync::OnceLock;

use serde_json::Value;

const TABLE: &str = include_str!("../../../vectors/region/kotlin.json");

/// A field of a JSON value, or null (never panics).
fn at<'a>(v: &'a Value, k: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    v.get(k).unwrap_or(&NULL)
}

fn table() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(TABLE).unwrap_or(Value::Null))
}

/// What a region writes by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defaults {
    /// The country code.
    pub country: String,
    /// Kilometres, kilograms and litres.
    pub metric: bool,
    /// Temperatures in Fahrenheit.
    pub fahrenheit: bool,
    /// The currency code, or "".
    pub currency: String,
    /// One of the app's date formats.
    pub date_format: String,
    /// 24-hour time.
    pub use_24_hour: bool,
    /// 1 = Sunday .. 7 = Saturday.
    pub first_day: i32,
    /// The decimal mark.
    pub decimal: char,
    /// The thousands separator.
    pub thousands: char,
}

fn ok_country(c: &str) -> bool {
    c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase())
}

/// First days of the week the family sets in place of the table's (1 = Sunday .. 7 = Saturday). The table was made
/// on a computer whose locale data starts Australia's week on Sunday; Australia's week starts on Monday (Declan,
/// 17 Dec 2026), so every app shows Monday first unless the phone or the person says otherwise.
pub const FIXED_FIRST_DAY: &[(&str, i32)] = &[("AU", 2)];

/// Whether `country`'s food labels show kilojoules (Australia and New Zealand).
pub fn energy_kj_in(country: &str) -> bool {
    matches!(country.to_ascii_uppercase().as_str(), "AU" | "NZ")
}

/// The defaults for a country (anything that isn't a country code is Australia).
pub fn defaults_for(country: &str) -> Defaults {
    let cc = country.to_ascii_uppercase();
    let cc = if ok_country(&cc) {
        cc
    } else {
        "AU".to_string()
    };
    let row = at(at(table(), "countries"), &cc);
    let ch = |k: &str, d: char| {
        at(row, k)
            .as_str()
            .and_then(|s| s.chars().next())
            .unwrap_or(d)
    };
    Defaults {
        metric: at(row, "metric")
            .as_bool()
            .unwrap_or(!["US", "LR", "MM"].contains(&cc.as_str())),
        fahrenheit: at(row, "fahrenheit").as_bool().unwrap_or(false),
        currency: at(row, "currency").as_str().unwrap_or("").to_string(),
        date_format: at(row, "date").as_str().unwrap_or("dd/MM/yyyy").to_string(),
        use_24_hour: at(row, "h24").as_bool().unwrap_or(cc != "US"),
        first_day: FIXED_FIRST_DAY
            .iter()
            .find(|(c, _)| *c == cc)
            .map(|(_, d)| *d)
            .or_else(|| {
                at(row, "first_day")
                    .as_i64()
                    .and_then(|d| i32::try_from(d).ok())
            })
            .unwrap_or(2),
        decimal: ch("decimal", '.'),
        thousands: ch("thousands", ','),
        country: cc,
    }
}

/// A country's name in English.
pub fn country_name(code: &str) -> String {
    at(at(at(table(), "countries"), code), "name")
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or(code)
        .to_string()
}

/// Every region, by name.
pub fn countries() -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = table()["countries"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), at(v, "name").as_str().unwrap_or(k).to_string()))
                .collect()
        })
        .unwrap_or_default();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all
}

/// One of the app's date formats with the same order and separator as a region's short date pattern.
pub fn date_format_for(pattern: &str) -> &'static str {
    let p = pattern.trim();
    match p.chars().find(|c| matches!(c, 'y' | 'M' | 'd')) {
        Some('y') => "yyyy-MM-dd",
        Some('M') => "MM/dd/yyyy",
        _ if p.contains('.') => "dd.MM.yyyy",
        _ if p.contains('-') => "dd-MM-yyyy",
        _ => "dd/MM/yyyy",
    }
}

/// What the person chose in Language and region and Format ("" is "as the region"), as the settings keep them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices {
    /// `plenty_region_country`.
    pub country: String,
    /// `plenty_region_date`.
    pub date: String,
    /// `plenty_region_hours`: "", "12", "24".
    pub hours: String,
    /// `plenty_region_week`: "" or "1".."7".
    pub week: String,
    /// `plenty_region_units`: "", "metric", "imperial".
    pub units: String,
    /// `plenty_format_currency`.
    pub currency: String,
    /// `plenty_format_temperature`: "", "c", "f".
    pub temperature: String,
    /// `plenty_format_thousands`: "" (marks between the thousands, the default) or "off" (Plenty Core 0.11.0).
    pub thousands: String,
    /// `plenty_format_energy`: "" (as the region), "kj" or "cal" (branch `health-core`, Plenty Health).
    pub energy: String,
}

/// The region in use.
#[derive(Debug, Clone)]
pub struct Region {
    choices: Choices,
    defaults: Defaults,
    follows_phone: bool,
    phone_date_order: Option<String>,
    phone_24: Option<bool>,
}

impl Region {
    /// The region from the person's choices, the phone's region (`phone_country`), and the phone's own date order
    /// (`dMy`, `Mdy`, `yMd`) and 24-hour switch when known (used while the region is the phone's).
    pub fn new(
        choices: Choices,
        phone_country: &str,
        phone_date_order: Option<&str>,
        phone_24: Option<bool>,
    ) -> Region {
        let follows_phone = choices.country.is_empty() || !ok_country(&choices.country);
        let country = if follows_phone {
            phone_country
        } else {
            choices.country.as_str()
        };
        Region {
            defaults: defaults_for(country),
            choices,
            follows_phone,
            phone_date_order: phone_date_order.map(str::to_string),
            phone_24,
        }
    }

    /// The first day of the week as the phone's own calendar gives it for this region
    /// (`plenty_shell::phone::first_day`), in place of the table's: the Kotlin read it from the phone, whose calendar
    /// (Australia on Monday) can differ from the table's (made on a computer, Australia on Sunday). None keeps the
    /// table's.
    pub fn with_phone_first_day(mut self, day: Option<i32>) -> Region {
        if let Some(d) = day.filter(|d| (1..=7).contains(d)) {
            self.defaults.first_day = d;
        }
        self
    }

    /// The country whose defaults are in use: the phone's while following it, else the one chosen.
    pub fn country(&self) -> &str {
        &self.defaults.country
    }

    /// Whether the region is the phone's (none chosen).
    pub fn follows_phone(&self) -> bool {
        self.follows_phone
    }

    /// The region's defaults.
    pub fn defaults(&self) -> &Defaults {
        &self.defaults
    }

    /// How dates are written.
    pub fn date_format(&self) -> String {
        let chosen = &self.choices.date;
        if crate_date_ok(chosen) {
            return chosen.clone();
        }
        if self.follows_phone {
            if let Some(o) = &self.phone_date_order {
                return match o.chars().next() {
                    Some('y') => "yyyy-MM-dd".into(),
                    Some('M') => "MM/dd/yyyy".into(),
                    _ => "dd/MM/yyyy".into(),
                };
            }
        }
        self.defaults.date_format.clone()
    }

    /// 24-hour time.
    pub fn use_24_hour(&self) -> bool {
        match self.choices.hours.as_str() {
            "24" => true,
            "12" => false,
            _ => match (self.follows_phone, self.phone_24) {
                (true, Some(h)) => h,
                _ => self.defaults.use_24_hour,
            },
        }
    }

    /// 1 = Sunday .. 7 = Saturday.
    pub fn first_day(&self) -> i32 {
        self.choices
            .week
            .parse::<i32>()
            .ok()
            .filter(|d| (1..=7).contains(d))
            .unwrap_or(self.defaults.first_day)
    }

    /// Kilometres, kilograms and litres (true), or miles, pounds and gallons.
    pub fn metric(&self) -> bool {
        match self.choices.units.as_str() {
            "metric" => true,
            "imperial" => false,
            _ => self.defaults.metric,
        }
    }

    /// Temperatures in Fahrenheit.
    pub fn fahrenheit(&self) -> bool {
        match self.choices.temperature.as_str() {
            "f" => true,
            "c" => false,
            _ => self.defaults.fahrenheit,
        }
    }

    /// Food and workout energy in kilojoules (else Calories): as chosen in Format, else as the region (kJ in
    /// Australia and New Zealand, where labels show kJ; Cal elsewhere).
    pub fn kilojoules(&self) -> bool {
        match self.choices.energy.as_str() {
            "kj" => true,
            "cal" => false,
            _ => energy_kj_in(self.country()),
        }
    }

    /// Whether money and big numbers show marks between the thousands ($1,234.00) or not ($1234.00).
    pub fn thousands(&self) -> bool {
        self.choices.thousands != "off"
    }

    /// Money in whole cents, as the person chose to see it: the currency's sign, marks between the thousands or
    /// not, two decimal places (Standard 3.1.0 §4.4: money is always whole cents; Declan, 14 December 2026).
    ///
    /// ```
    /// use plenty_ui::region::{Choices, Region};
    /// let mut c = Choices::default();
    /// let r = Region::new(c.clone(), "AU", None, None);
    /// assert_eq!(r.money(123_456), "$1,234.56");
    /// assert_eq!(r.money(-1_250), "−$12.50");
    /// c.thousands = "off".into();
    /// assert_eq!(Region::new(c, "AU", None, None).money(123_456), "$1234.56");
    /// ```
    pub fn money(&self, cents: i64) -> String {
        let neg = cents < 0;
        let abs = cents.unsigned_abs();
        let whole = (abs / 100).to_string();
        let mut grouped = String::new();
        if self.thousands() {
            for (i, ch) in whole.chars().enumerate() {
                if i > 0 && (whole.len() - i).is_multiple_of(3) {
                    grouped.push(',');
                }
                grouped.push(ch);
            }
        } else {
            grouped = whole;
        }
        format!(
            "{}{}{}.{:02}",
            if neg { "\u{2212}" } else { "" },
            currency_sign(&self.currency()),
            grouped,
            abs % 100
        )
    }

    /// The currency code money is shown in.
    pub fn currency(&self) -> String {
        let c = &self.choices.currency;
        if c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()) {
            return c.clone();
        }
        if self.defaults.currency.is_empty() {
            "AUD".into()
        } else {
            self.defaults.currency.clone()
        }
    }
}

fn crate_date_ok(v: &str) -> bool {
    [
        "dd.MM.yyyy",
        "dd/MM/yyyy",
        "MM/dd/yyyy",
        "yyyy-MM-dd",
        "d MMMM yyyy",
        "MMMM d yyyy",
        "MM-dd-yyyy",
        "dd-MM-yyyy",
        "yyyyMMdd",
    ]
    .contains(&v)
}

/// The sign money is written with for a currency code ("AUD" → "$", "EUR" → "€"); a currency without a sign of its
/// own shows its code and a space ("CHF "). Plenty Core 0.10.0, for every app that shows money.
///
/// ```
/// assert_eq!(plenty_ui::region::currency_sign("AUD"), "$");
/// assert_eq!(plenty_ui::region::currency_sign("GBP"), "£");
/// assert_eq!(plenty_ui::region::currency_sign("CHF"), "CHF ");
/// ```
pub fn currency_sign(code: &str) -> String {
    match code.to_ascii_uppercase().as_str() {
        "AUD" | "USD" | "NZD" | "CAD" | "SGD" | "HKD" | "MXN" | "ARS" | "CLP" | "COP" | "FJD"
        | "TWD" => "$".into(),
        "EUR" => "€".into(),
        "GBP" | "EGP" => "£".into(),
        "JPY" | "CNY" => "¥".into(),
        "INR" => "₹".into(),
        "KRW" => "₩".into(),
        "PHP" => "₱".into(),
        "VND" => "₫".into(),
        "THB" => "฿".into(),
        "ILS" => "₪".into(),
        "NGN" => "₦".into(),
        "TRY" => "₺".into(),
        "UAH" => "₴".into(),
        "PLN" => "zł ".into(),
        "ZAR" => "R ".into(),
        "BRL" => "R$".into(),
        "" => "$".into(),
        other => format!("{other} "),
    }
}

/// A currency's name for lists ("AUD" → "Australian dollar"); a code not in the table shows itself. Plenty Core
/// 0.10.1, for Calculator's converter and later Budget.
///
/// ```
/// assert_eq!(plenty_ui::region::currency_name("AUD"), "Australian dollar");
/// assert_eq!(plenty_ui::region::currency_name("XYZ"), "XYZ");
/// ```
pub fn currency_name(code: &str) -> String {
    let c = code.to_ascii_uppercase();
    let name = match c.as_str() {
        "AUD" => "Australian dollar",
        "BGN" => "Bulgarian lev",
        "BRL" => "Brazilian real",
        "CAD" => "Canadian dollar",
        "CHF" => "Swiss franc",
        "CNY" => "Chinese yuan",
        "CZK" => "Czech koruna",
        "DKK" => "Danish krone",
        "EUR" => "Euro",
        "GBP" => "British pound",
        "HKD" => "Hong Kong dollar",
        "HUF" => "Hungarian forint",
        "IDR" => "Indonesian rupiah",
        "ILS" => "Israeli new shekel",
        "INR" => "Indian rupee",
        "ISK" => "Icelandic króna",
        "JPY" => "Japanese yen",
        "KRW" => "South Korean won",
        "MXN" => "Mexican peso",
        "MYR" => "Malaysian ringgit",
        "NOK" => "Norwegian krone",
        "NZD" => "New Zealand dollar",
        "PHP" => "Philippine peso",
        "PLN" => "Polish złoty",
        "RON" => "Romanian leu",
        "SEK" => "Swedish krona",
        "SGD" => "Singapore dollar",
        "THB" => "Thai baht",
        "TRY" => "Turkish lira",
        "USD" => "US dollar",
        "ZAR" => "South African rand",
        "AED" => "UAE dirham",
        "SAR" => "Saudi riyal",
        "TWD" => "New Taiwan dollar",
        "VND" => "Vietnamese dong",
        "FJD" => "Fijian dollar",
        "PGK" => "Papua New Guinean kina",
        "EGP" => "Egyptian pound",
        "NGN" => "Nigerian naira",
        "KES" => "Kenyan shilling",
        "ARS" => "Argentine peso",
        "CLP" => "Chilean peso",
        "COP" => "Colombian peso",
        "PEN" => "Peruvian sol",
        "PKR" => "Pakistani rupee",
        "BDT" => "Bangladeshi taka",
        "LKR" => "Sri Lankan rupee",
        "UAH" => "Ukrainian hryvnia",
        _ => return c,
    };
    name.to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn every_region_as_the_kotlin_code_writes_it() {
        let v = load("region", Writer::Kotlin).unwrap().json;
        let all = v["countries"].as_object().unwrap();
        assert!(all.len() > 240);
        for (cc, row) in all {
            let d = defaults_for(cc);
            assert_eq!(d.metric, row["metric"].as_bool().unwrap(), "{cc}");
            assert_eq!(d.currency, row["currency"].as_str().unwrap(), "{cc}");
            assert_eq!(d.date_format, row["date"].as_str().unwrap(), "{cc}");
            let fixed = FIXED_FIRST_DAY.iter().find(|(c, _)| c == cc);
            assert_eq!(
                d.first_day as i64,
                fixed.map_or(row["first_day"].as_i64().unwrap(), |(_, d)| *d as i64),
                "{cc}"
            );
        }
        for (pattern, want) in v["date_format_for"].as_object().unwrap() {
            assert_eq!(
                date_format_for(pattern),
                want.as_str().unwrap(),
                "{pattern:?}"
            );
        }
    }

    #[test]
    fn choices_win_and_bad_ones_are_the_default() {
        let c = Choices {
            units: "imperial".into(),
            date: "'bad".into(),
            currency: "eur".into(),
            week: "9".into(),
            ..Choices::default()
        };
        let r = Region::new(c, "DE", None, None);
        assert!(!r.metric());
        assert_eq!(r.date_format(), "dd.MM.yyyy");
        assert_eq!(r.currency(), "EUR");
        assert_eq!(r.first_day(), 2);
        let phone = Region::new(Choices::default(), "AU", Some("yMd"), Some(true));
        assert_eq!(phone.date_format(), "yyyy-MM-dd");
        assert!(phone.use_24_hour());
        assert_eq!(defaults_for("zz!").country, "AU");
        assert_eq!(country_name("NZ"), "New Zealand");
        // energy: kJ in Australia and New Zealand, Cal elsewhere, unless chosen
        assert!(Region::new(Choices::default(), "AU", None, None).kilojoules());
        assert!(!Region::new(Choices::default(), "US", None, None).kilojoules());
        let cal = Choices {
            energy: "cal".into(),
            ..Choices::default()
        };
        assert!(!Region::new(cal, "NZ", None, None).kilojoules());
    }

    #[test]
    fn australias_week_starts_on_monday() {
        // the table (made on a computer) says Sunday; the family says Monday, with or without the phone's word
        let r = Region::new(Choices::default(), "AU", None, None);
        assert_eq!(r.first_day(), 2);
        assert_eq!(r.defaults().first_day, 2);
        assert_eq!(defaults_for("au").first_day, 2);
        assert_eq!(defaults_for("zz!").first_day, 2, "no country is Australia");
        // every other country is the table's
        assert_eq!(defaults_for("US").first_day, 1);
        assert_eq!(defaults_for("NZ").first_day, 2);
        // a day chosen in Format still wins
        let chosen = Choices {
            week: "1".into(),
            ..Choices::default()
        };
        assert_eq!(Region::new(chosen, "AU", None, None).first_day(), 1);
    }

    #[test]
    fn the_phones_own_first_day_wins_over_the_table() {
        let r = Region::new(Choices::default(), "AU", None, None);
        assert_eq!(r.first_day(), 2);
        let r = r.with_phone_first_day(Some(1));
        assert_eq!(r.first_day(), 1);
        let r = r.with_phone_first_day(Some(2));
        assert_eq!(r.first_day(), 2);
        assert_eq!(
            r.defaults().first_day,
            2,
            "the Format page's \"as the region\" too"
        );
        assert!(r.follows_phone());
        assert_eq!(r.country(), "AU");
        // a day chosen in Format still wins; nonsense from the phone is ignored
        let chosen = Choices {
            week: "7".into(),
            ..Choices::default()
        };
        assert_eq!(
            Region::new(chosen, "AU", None, None)
                .with_phone_first_day(Some(2))
                .first_day(),
            7
        );
        assert_eq!(
            Region::new(Choices::default(), "US", None, None)
                .with_phone_first_day(Some(9))
                .first_day(),
            1
        );
    }
}
