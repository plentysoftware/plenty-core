//! What a settings file (or the settings part of a Move or Export everything file) may change on this phone, and to
//! what (the Kotlin `PlentySettingsRules`, exactly). A crafted, damaged or foreign file can't set anything secret or
//! about this phone only, add settings the app doesn't have, change a setting's kind, or put in a value the app can't
//! use. Anything not allowed is skipped quietly; nothing here fails.
//!
//! ```
//! use plenty_backup::settings::{accept, Rules, Setting, Value};
//! use std::collections::BTreeMap;
//! let current = BTreeMap::from([("font_size".to_string(), Setting::Int(1))]);
//! let out = accept(&current, &[("font_size".into(), Value::Whole(99))], &Rules::default());
//! assert_eq!(out, vec![("font_size".to_string(), Setting::Int(3))]);
//! ```

use std::collections::{BTreeMap, HashMap};

use serde_json::{json, Map, Value as Json};

/// A setting's value as it came in, with its kind.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// true or false
    Bool(bool),
    /// A whole number.
    Whole(i64),
    /// A number with a fraction.
    Decimal(f64),
    /// Text.
    Text(String),
    /// A set of texts (in the order they came, each once).
    Texts(Vec<String>),
}

/// A setting as the phone keeps it (the kinds Android's settings files have).
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    /// A switch.
    Bool(bool),
    /// A 32-bit whole number.
    Int(i32),
    /// A 64-bit whole number.
    Long(i64),
    /// A 32-bit number with a fraction.
    Float(f32),
    /// Text.
    Text(String),
    /// A set of texts.
    Texts(Vec<String>),
}

/// Longest text setting taken from a file.
pub const MAX_TEXT: usize = 4000;
/// Most entries in a set of texts taken from a file.
pub const MAX_SET: usize = 1000;

const SECRET: &[&str] = &[
    "password",
    "passcode",
    "passphrase",
    "pincode",
    "pattern",
    "token",
    "secret",
    "cookie",
    "session",
    "protection",
    "protected_folder",
    "server",
    "address",
    "lock_timestamp",
    "retry",
    "countdown",
    "keystore",
    "passkey",
    "apikey",
];
const SECRET_WORDS: &[&str] = &[
    "pin", "pins", "key", "keys", "hash", "hashes", "url", "urls",
];

/// The words of a name: split at anything but letters and digits, and where a lower-case letter or digit meets a
/// capital (`boxKey` is `box`, `Key`).
fn words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev = None;
            continue;
        }
        if c.is_ascii_uppercase()
            && prev.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit())
            && !cur.is_empty()
        {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c);
        prev = Some(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Never written to a file, and never read from one: secrets anywhere in the name, as a word of it, or its ending.
pub fn is_secret(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if SECRET.iter().any(|s| lower.contains(s)) {
        return true;
    }
    if words(name)
        .iter()
        .any(|w| SECRET_WORDS.contains(&w.to_ascii_lowercase().as_str()))
    {
        return true;
    }
    SECRET_WORDS.iter().any(|w| lower.ends_with(w))
}

/// `word` somewhere in `l`, at the start or after `_`, and at the end or before `_`.
fn underscored(l: &str, word: &str) -> bool {
    l.match_indices(word).any(|(i, _)| {
        let before = i == 0 || l.as_bytes().get(i - 1) == Some(&b'_');
        let end = i + word.len();
        let after = end == l.len() || l.as_bytes().get(end) == Some(&b'_');
        before && after
    })
}

const PHONE_STATE_KEYS: &[&str] = &[
    // the privacy round (17 December 2026): offline mode and the proxy are about this phone and its network, and a
    // file setting a proxy could send the app's requests somewhere else
    "plenty_offline",
    "plenty_proxy",
    "app_run_count",
    "support_prompt_first_launch_timestamp",
    "had_thank_you_installed",
    "is_using_modified_app_icon",
    "initial_widget_height",
    "widget_id_to_measure",
    "app_sideloading_status",
    "color_picker_recent_colors",
    "favorites_custom_order_selected",
    "auto_backup_folder",
    "custom_font_file_name",
    "your_alarm_sounds",
    "text_color",
    "background_color",
    "primary_color_2",
    "accent_color",
    "app_icon_color",
    "is_global_theme_enabled",
    "is_using_system_theme",
    "plenty_bin_told",
    "plenty_bin_tell_pending",
    "plenty_open_by_default_asked",
];

fn this_phone_only_rule(l: &str) -> bool {
    l.contains("root")
        || underscored(l, "uri")
        || underscored(l, "tree")
        || l.contains("otg")
        || l.starts_with("sd_")
        || [
            "sd_card",
            "storage_volume",
            "volume_id",
            "volume_uuid",
            "volume_name",
            "volume_path",
            "internal_storage",
            "external_storage",
            "_path_",
            "temporarily",
        ]
        .iter()
        .any(|s| l.contains(s))
        || l.ends_with("_path")
        || [
            "path_",
            "was_",
            "last_",
            "plenty_connect",
            "plenty_welcome",
            "plenty_sync_peer",
            "plenty_folder_sync",
        ]
        .iter()
        .any(|s| l.starts_with(s))
}

fn phone_state_rule(l: &str) -> bool {
    [
        "run_count",
        "launch_count",
        "first_launch",
        "launch_timestamp",
        "open_count",
        "whats_new",
        "what_s_new",
        "rate_prompt",
        "rate_us",
        "rating_prompt",
        "donation_prompt",
        "_version_seen",
        "seen_version",
    ]
    .iter()
    .any(|s| l.contains(s))
        || ["_shown", "_asked", "_told", "_seen", "_dismissed"]
            .iter()
            .any(|s| l.ends_with(s))
        || l.starts_with("remember_sim_")
        || l == "version_code"
}

/// About this phone only (folders, storage, root, what happened last, counters, one-time markers): never sent
/// anywhere, never taken from a file.
pub fn is_this_phone_only(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    PHONE_STATE_KEYS.contains(&name) || this_phone_only_rule(&l) || phone_state_rule(&l)
}

/// The same, or one of the app's own this-phone-only settings (exact keys, or a prefix ending in `*`).
pub fn is_this_phone_only_for(name: &str, app_phone_only: &[String]) -> bool {
    is_this_phone_only(name)
        || app_phone_only.iter().any(|p| {
            p == name
                || p.strip_suffix('*')
                    .is_some_and(|start| !start.is_empty() && name.starts_with(start))
        })
}

fn range(key: &str) -> Option<(i32, i32)> {
    match key {
        "font_size" | "plenty_theme_mode" | "plenty_roundness" => Some((0, 3)),
        "plenty_style" | "plenty_tab_labels" => Some((0, 1)),
        "plenty_density" => Some((0, 2)),
        "first_day_of_week" => Some((1, 7)),
        _ => None,
    }
}

/// A choice kept in range, whatever a file says.
pub fn clamp(key: &str, v: i32) -> i32 {
    range(key).map(|(lo, hi)| v.clamp(lo, hi)).unwrap_or(v)
}

/// The date formats a phone can use.
pub const DATE_FORMATS: &[&str] = &[
    "dd.MM.yyyy",
    "dd/MM/yyyy",
    "MM/dd/yyyy",
    "yyyy-MM-dd",
    "d MMMM yyyy",
    "MMMM d yyyy",
    "MM-dd-yyyy",
    "dd-MM-yyyy",
    "yyyyMMdd",
];

fn upper(v: &str, n: usize) -> bool {
    v.len() == n && v.bytes().all(|b| b.is_ascii_uppercase())
}

/// The shared text settings whose values the shared code knows.
fn shared_text_rule(key: &str) -> Option<fn(&str) -> bool> {
    Some(match key {
        "date_format" => |v| DATE_FORMATS.contains(&v),
        "plenty_region_date" => |v| v.is_empty() || DATE_FORMATS.contains(&v),
        "plenty_region_hours" => |v| ["", "12", "24"].contains(&v),
        "plenty_region_week" => {
            |v| v.is_empty() || (1..=7).contains(&v.parse::<i32>().unwrap_or(0))
        }
        "plenty_region_units" => |v| ["", "metric", "imperial"].contains(&v),
        "plenty_region_country" => |v| v.is_empty() || upper(v, 2),
        "plenty_format_currency" => |v| v.is_empty() || upper(v, 3),
        "plenty_format_temperature" => |v| ["", "c", "f"].contains(&v),
        "plenty_format_cooking" => |v| ["", "metric", "us", "uk"].contains(&v),
        _ => return None,
    })
}

/// An app's own rule for one of its text settings.
pub type TextRule = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// What [accept] needs to know about the app and this settings file.
#[derive(Default)]
pub struct Rules {
    /// The app's own rules for its text settings.
    pub app_text: HashMap<String, TextRule>,
    /// A file of entries rather than settings (Talk's call notes): new keys are taken.
    pub any_keys: bool,
    /// The app's settings in this file, each with its default (its kind).
    pub defaults: BTreeMap<String, Setting>,
    /// Settings that keep you safe, each with its safe value (`None`: never changed by a file).
    pub guarded: BTreeMap<String, Option<Setting>>,
    /// The app's own this-phone-only settings in this file.
    pub phone_only: Vec<String>,
}

/// Text Java counts by UTF-16 units: so does this.
fn text_len(v: &str) -> usize {
    v.encode_utf16().count()
}

fn plain_text(v: &str) -> bool {
    text_len(v) <= MAX_TEXT
        && !v
            .encode_utf16()
            .any(|c| c < 0x20 && c != u16::from(b'\n') && c != u16::from(b'\t'))
}

impl Rules {
    /// Whether a text value is one the app can use: a known key's rule, else short, plain text. A rule that panics
    /// says no.
    pub fn text_ok(&self, key: &str, v: &str) -> bool {
        if let Some(rule) = shared_text_rule(key) {
            return rule(v);
        }
        if let Some(rule) = self.app_text.get(key) {
            return std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rule(v)))
                .unwrap_or(false);
        }
        plain_text(v)
    }

    fn known_text(&self, key: &str) -> bool {
        shared_text_rule(key).is_some() || self.app_text.contains_key(key)
    }
}

fn ok_key(key: &str) -> bool {
    !key.is_empty() && text_len(key) <= 200 && !key.encode_utf16().any(|c| c < 0x20)
}

/// Kotlin's `same`: numbers compared as numbers (as decimals if either is a Float, else as whole numbers).
fn same(a: &Setting, b: &Setting) -> bool {
    use Setting::*;
    let whole = |s: &Setting| match s {
        Int(v) => Some(i64::from(*v)),
        Long(v) => Some(*v),
        _ => None,
    };
    let dec = |s: &Setting| match s {
        Int(v) => Some(f64::from(*v)),
        Long(v) => Some(*v as f64),
        Float(v) => Some(f64::from(*v)),
        _ => None,
    };
    match (whole(a), whole(b), dec(a), dec(b)) {
        (Some(x), Some(y), _, _) => x == y,
        (_, _, Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

fn fits_int(v: i64) -> Option<i32> {
    i32::try_from(v).ok()
}

fn whole(v: &Value) -> Option<i64> {
    match v {
        Value::Whole(w) => Some(*w),
        // Kotlin: finite, a whole number, inside Long's range
        Value::Decimal(d)
            if d.is_finite()
                && *d == d.round_ties_even()
                && *d >= i64::MIN as f64
                && *d <= i64::MAX as f64 =>
        {
            Some(*d as i64)
        }
        _ => None,
    }
}

fn decimal(v: &Value) -> Option<f64> {
    let d = match v {
        Value::Decimal(d) => *d,
        Value::Whole(w) => *w as f64,
        _ => return None,
    };
    (d.is_finite() && d.abs() <= f64::from(f32::MAX)).then_some(d)
}

fn texts(v: &Value) -> Option<Vec<String>> {
    let Value::Texts(set) = v else { return None };
    if set.len() > MAX_SET {
        return None;
    }
    Some(set.iter().filter(|t| plain_text(t)).cloned().collect())
}

fn take(rules: &Rules, k: &str, now: Option<&Setting>, v: &Value) -> Option<Setting> {
    match now {
        Some(Setting::Bool(_)) => match v {
            Value::Bool(b) => Some(Setting::Bool(*b)),
            _ => None,
        },
        Some(Setting::Int(_)) => whole(v)
            .and_then(fits_int)
            .map(|w| Setting::Int(clamp(k, w))),
        Some(Setting::Long(_)) => whole(v).map(Setting::Long),
        Some(Setting::Float(_)) => decimal(v).map(|d| Setting::Float(d as f32)),
        Some(Setting::Text(_)) => match v {
            Value::Text(t) if rules.text_ok(k, t) => Some(Setting::Text(t.clone())),
            _ => None,
        },
        Some(Setting::Texts(_)) => texts(v).map(Setting::Texts),
        None if rules.known_text(k) => match v {
            Value::Text(t) if rules.text_ok(k, t) => Some(Setting::Text(t.clone())),
            _ => None,
        },
        None if rules.any_keys => match v {
            Value::Bool(b) => Some(Setting::Bool(*b)),
            Value::Whole(w) => Some(fits_int(*w).map(Setting::Int).unwrap_or(Setting::Long(*w))),
            Value::Decimal(d) => d.is_finite().then_some(Setting::Float(*d as f32)),
            Value::Text(t) => rules.text_ok(k, t).then(|| Setting::Text(t.clone())),
            Value::Texts(_) => texts(v).map(Setting::Texts),
        },
        None if k.starts_with("plenty_") => match v {
            Value::Bool(b) => Some(Setting::Bool(*b)),
            Value::Whole(w) => fits_int(*w).map(|i| Setting::Int(clamp(k, i))),
            _ => None,
        },
        None => None,
    }
}

/// What to write: the `incoming` settings this phone takes, each as the kind `current` already has (or, for one
/// this phone hasn't set, its default's kind), in the order they came.
pub fn accept(
    current: &BTreeMap<String, Setting>,
    incoming: &[(String, Value)],
    rules: &Rules,
) -> Vec<(String, Setting)> {
    let mut out: Vec<(String, Setting)> = Vec::new();
    for (k, v) in incoming {
        if !ok_key(k) || is_secret(k) || is_this_phone_only_for(k, &rules.phone_only) {
            continue;
        }
        let now = current.get(k).or_else(|| rules.defaults.get(k));
        let Some(taken) = take(rules, k, now, v) else {
            continue;
        };
        let privacy = privacy_guard(k);
        if let Some(safe) = rules.guarded.get(k).or(privacy.as_ref()) {
            // only ever to the safe value, and only when it's a change
            let Some(safe) = safe else { continue };
            if !same(&taken, safe) || current.get(k).is_some_and(|c| same(c, safe)) {
                continue;
            }
        }
        out.retain(|(kk, _)| kk != k);
        out.push((k.clone(), taken));
    }
    out
}

/// The privacy round's switches a file may only turn on, never off (`plenty_privacy::switches::guarded`), for every
/// app without it asking: a crafted file can't quietly stop Share privately and the rest.
///
/// ```
/// use plenty_backup::settings::{privacy_guard, Setting};
/// assert_eq!(privacy_guard("plenty_share_privately"), Some(Some(Setting::Bool(true))));
/// assert_eq!(privacy_guard("font_size"), None);
/// ```
pub fn privacy_guard(key: &str) -> Option<Option<Setting>> {
    const ON_ONLY: [&str; 5] = [
        "plenty_share_privately",
        "plenty_plain_names",
        "plenty_rough_location",
        "plenty_private_notifications",
        "plenty_lock_exports",
    ];
    ON_ONLY.contains(&key).then_some(Some(Setting::Bool(true)))
}

/// The kind of every shared setting people can change in the shared Settings pages, as its default.
pub fn shared_kinds() -> BTreeMap<String, Setting> {
    use Setting::*;
    let list: Vec<(&str, Setting)> = vec![
        ("plenty_theme_mode", Int(0)),
        ("plenty_style", Int(0)),
        ("plenty_true_black", Bool(true)),
        ("plenty_band", Bool(true)),
        ("plenty_ha_colour", Int(0)),
        ("plenty_family_colours", Bool(false)),
        ("plenty_accent_color", Int(0)),
        ("plenty_bar_color", Int(0)),
        ("plenty_icon", Int(0)),
        ("plenty_roundness", Int(2)),
        ("plenty_density", Int(1)),
        ("plenty_tab_labels", Int(0)),
        ("font_size", Int(1)),
        ("plenty_bold", Bool(false)),
        ("plenty_high_contrast", Bool(false)),
        ("plenty_spacing", Bool(false)),
        ("show_checkmarks_on_switches", Bool(false)),
        ("plenty_big_touch", Bool(false)),
        ("plenty_no_swiping", Bool(false)),
        ("plenty_reduce_motion", Bool(false)),
        ("plenty_long_messages", Bool(false)),
        ("plenty_region_country", Text(String::new())),
        ("plenty_region_units", Text(String::new())),
        ("plenty_format_temperature", Text(String::new())),
        ("plenty_format_currency", Text(String::new())),
        ("plenty_format_cooking", Text(String::new())),
        ("plenty_region_date", Text(String::new())),
        ("plenty_region_hours", Text(String::new())),
        ("plenty_region_week", Text(String::new())),
        ("date_format", Text("dd/MM/yyyy".into())),
        ("use_24_hour_format", Bool(false)),
        ("sunday_first", Bool(false)),
        ("first_day_of_week", Int(1)),
        ("plenty_secure_screen", Bool(false)),
        // the privacy round (docs/PRIVACY-ROUND.md; starting values from Declan's answer P4)
        ("plenty_share_privately", Bool(true)),
        ("plenty_plain_names", Bool(true)),
        ("plenty_rough_location", Bool(true)),
        ("plenty_clipboard_clear_ms", Long(60_000)),
        ("plenty_private_notifications", Bool(false)),
        ("plenty_lock_exports", Bool(false)),
        ("plenty_keep_for_days", Int(0)),
        ("unlock_timeout_duration_ms", Long(30_000)),
        ("keep_last_modified", Bool(true)),
        ("use_english", Bool(false)),
        ("sort_order", Int(0)),
        ("skip_delete_confirmation", Bool(false)),
        ("enable_pull_to_refresh", Bool(true)),
        ("scroll_horizontally", Bool(false)),
        ("prevent_phone_from_sleeping", Bool(true)),
        ("use_same_snooze", Bool(true)),
        ("snooze_delay", Int(10)),
        ("vibrate_on_button_press", Bool(false)),
        ("block_unknown_numbers", Bool(false)),
        ("block_hidden_numbers", Bool(false)),
        ("default_tab", Int(0)),
        ("start_name_with_surname", Bool(false)),
        ("show_call_confirmation", Bool(false)),
        ("show_contact_thumbnails", Bool(true)),
        ("show_phone_numbers", Bool(false)),
        ("format_phone_numbers", Bool(true)),
        ("show_only_contacts_with_numbers", Bool(false)),
        ("on_contact_click", Int(0)),
        ("show_dialpad_button", Bool(true)),
        ("show_private_contacts", Bool(true)),
        ("merge_duplicate_contacts", Bool(true)),
        ("view_type", Int(0)),
        ("contacts_grid_column_count", Int(4)),
        ("show_info_bubble", Bool(true)),
        ("use_binary_storage_units", Bool(false)),
    ];
    list.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// A typed value from a settings JSON (`{"t": "b"|"i"|"l"|"f"|"s"|"set", "v": …}`), or `None`.
pub fn typed_value(o: &Json) -> Option<Value> {
    let v = o.get("v")?;
    match o.get("t").and_then(Json::as_str).unwrap_or("") {
        "b" => v.as_bool().map(Value::Bool),
        "i" | "l" => match v {
            Json::Number(n) if n.is_i64() => n.as_i64().map(Value::Whole),
            Json::Number(n) => n.as_f64().map(Value::Decimal),
            _ => None,
        },
        "f" => v.as_f64().map(Value::Decimal),
        "s" => v.as_str().map(|s| Value::Text(s.to_string())),
        "set" => {
            let a = v.as_array()?;
            if a.len() > MAX_SET {
                return None;
            }
            let mut out: Vec<String> = Vec::new();
            for x in a {
                let s = x.as_str()?.to_string();
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            Some(Value::Texts(out))
        }
        _ => None,
    }
}

/// One settings file's settings as the typed JSON an Export everything file carries, by key, leaving out secrets
/// and this phone's own (`stays_here`).
pub fn file_json(
    settings: &BTreeMap<String, Setting>,
    stays_here: &dyn Fn(&str) -> bool,
) -> Map<String, Json> {
    let mut out = Map::new();
    for (k, v) in settings {
        if is_secret(k) || stays_here(k) {
            continue;
        }
        let typed = match v {
            Setting::Bool(b) => json!({ "t": "b", "v": b }),
            Setting::Int(i) => json!({ "t": "i", "v": i }),
            Setting::Long(l) => json!({ "t": "l", "v": l }),
            Setting::Float(f) => json!({ "t": "f", "v": f64::from(*f) }),
            Setting::Text(s) => json!({ "t": "s", "v": s }),
            Setting::Texts(t) => json!({ "t": "set", "v": t }),
        };
        out.insert(k.clone(), typed);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    //! The Kotlin `PlentySettingsRulesTest`, case for case.
    use super::*;
    use Setting as S;
    use Value as V;

    fn cur(list: &[(&str, Setting)]) -> BTreeMap<String, Setting> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }
    fn inc(list: &[(&str, Value)]) -> Vec<(String, Value)> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }
    fn get<'a>(out: &'a [(String, Setting)], k: &str) -> Option<&'a Setting> {
        out.iter().find(|(kk, _)| kk == k).map(|(_, v)| v)
    }
    fn plain(current: &[(&str, Setting)], incoming: &[(&str, Value)]) -> Vec<(String, Setting)> {
        accept(&cur(current), &inc(incoming), &Rules::default())
    }
    fn todo() -> BTreeMap<String, Setting> {
        cur(&[
            ("look", S::Text("sticky".into())),
            ("list_sort", S::Text("custom".into())),
            ("grid", S::Bool(true)),
            ("new_at_top", S::Bool(true)),
            ("ticked_to_bottom", S::Bool(true)),
            ("day_reminder_at", S::Int(540)),
            ("notify_changes", S::Bool(true)),
            ("notify_new_lists", S::Bool(true)),
            ("shopping_tab", S::Bool(false)),
            ("share_today", S::Bool(true)),
        ])
    }
    fn with_defaults(d: BTreeMap<String, Setting>) -> Rules {
        Rules {
            defaults: d,
            ..Rules::default()
        }
    }

    #[test]
    fn takes_known_settings_as_the_same_kind() {
        let out = plain(
            &[
                ("show_week_numbers", S::Bool(false)),
                ("font_size", S::Int(1)),
                ("last_backup_count", S::Long(5)),
                ("zoom", S::Float(1.0)),
                ("sort_by", S::Text("name".into())),
            ],
            &[
                ("show_week_numbers", V::Bool(true)),
                ("font_size", V::Whole(2)),
                ("zoom", V::Decimal(1.5)),
                ("sort_by", V::Text("date".into())),
            ],
        );
        assert_eq!(get(&out, "show_week_numbers"), Some(&S::Bool(true)));
        assert_eq!(get(&out, "font_size"), Some(&S::Int(2)));
        assert_eq!(get(&out, "zoom"), Some(&S::Float(1.5)));
        assert_eq!(get(&out, "sort_by"), Some(&S::Text("date".into())));
    }

    #[test]
    fn refuses_a_change_of_kind() {
        assert!(plain(
            &[
                ("show_week_numbers", S::Bool(false)),
                ("font_size", S::Int(1))
            ],
            &[
                ("show_week_numbers", V::Text("yes".into())),
                ("font_size", V::Bool(true))
            ]
        )
        .is_empty());
    }

    #[test]
    fn never_takes_secrets_or_this_phones_own_settings() {
        let c = [
            ("app_password_hash", S::Text("x".into())),
            ("pin", S::Text("1".into())),
            ("tree_uri", S::Text("content://a".into())),
            ("sd_card_path", S::Text("/x".into())),
            ("last_folder", S::Text("/y".into())),
            ("plenty_connect_server", S::Text("s".into())),
            ("was_shown", S::Bool(false)),
        ];
        let i = [
            ("app_password_hash", V::Text("evil".into())),
            ("pin", V::Text("0000".into())),
            ("tree_uri", V::Text("content://b".into())),
            ("sd_card_path", V::Text("/z".into())),
            ("last_folder", V::Text("/q".into())),
            ("plenty_connect_server", V::Text("t".into())),
            ("was_shown", V::Bool(true)),
        ];
        assert!(plain(&c, &i).is_empty());
    }

    #[test]
    fn only_known_keys() {
        let out = plain(
            &[],
            &[
                ("some_other_apps_flag", V::Bool(true)),
                ("plenty_new_switch", V::Bool(true)),
                ("plenty_new_text", V::Text("hi".into())),
            ],
        );
        assert_eq!(out, vec![("plenty_new_switch".to_string(), S::Bool(true))]);
    }

    #[test]
    fn shared_text_settings_only_with_good_values() {
        let out = plain(
            &[],
            &[
                ("plenty_region_date", V::Text("dd/MM/yyyy".into())),
                ("plenty_region_hours", V::Text("25".into())),
                ("plenty_region_country", V::Text("AU".into())),
                ("plenty_format_currency", V::Text("dollars".into())),
            ],
        );
        assert_eq!(
            out,
            vec![
                (
                    "plenty_region_date".to_string(),
                    S::Text("dd/MM/yyyy".into())
                ),
                ("plenty_region_country".to_string(), S::Text("AU".into()))
            ]
        );
        assert!(plain(
            &[("date_format", S::Text("dd/MM/yyyy".into()))],
            &[("date_format", V::Text("'unterminated".into()))]
        )
        .is_empty());
        assert!(plain(
            &[("plenty_region_date", S::Text(String::new()))],
            &[("plenty_region_date", V::Text("QQQQ".into()))]
        )
        .is_empty());
    }

    #[test]
    fn choices_are_kept_in_range() {
        assert_eq!(
            get(
                &plain(&[("font_size", S::Int(1))], &[("font_size", V::Whole(99))]),
                "font_size"
            ),
            Some(&S::Int(3))
        );
        assert_eq!(
            get(
                &plain(
                    &[("plenty_theme_mode", S::Int(1))],
                    &[("plenty_theme_mode", V::Whole(-4))]
                ),
                "plenty_theme_mode"
            ),
            Some(&S::Int(0))
        );
    }

    #[test]
    fn numbers_must_fit() {
        assert!(plain(&[("count", S::Int(1))], &[("count", V::Whole(i64::MAX))]).is_empty());
        assert_eq!(
            get(
                &plain(&[("count", S::Int(1))], &[("count", V::Decimal(2.0))]),
                "count"
            ),
            Some(&S::Int(2))
        );
        assert!(plain(&[("count", S::Int(1))], &[("count", V::Decimal(2.5))]).is_empty());
        assert!(plain(
            &[("zoom", S::Float(1.0))],
            &[("zoom", V::Decimal(f64::NAN))]
        )
        .is_empty());
        assert!(plain(&[("zoom", S::Float(1.0))], &[("zoom", V::Decimal(1e300))]).is_empty());
        assert_eq!(
            get(
                &plain(&[("since", S::Long(1))], &[("since", V::Whole(7))]),
                "since"
            ),
            Some(&S::Long(7))
        );
    }

    #[test]
    fn text_must_be_sane() {
        assert!(plain(
            &[("name", S::Text("a".into()))],
            &[("name", V::Text("x".repeat(MAX_TEXT + 1)))]
        )
        .is_empty());
        assert!(plain(
            &[("name", S::Text("a".into()))],
            &[("name", V::Text("bad\u{0}value".into()))]
        )
        .is_empty());
        assert_eq!(
            get(
                &plain(
                    &[("name", S::Text("a".into()))],
                    &[("name", V::Text("two\nlines".into()))]
                ),
                "name"
            ),
            Some(&S::Text("two\nlines".into()))
        );
    }

    #[test]
    fn sets_only_for_sets_and_not_too_big() {
        assert_eq!(
            get(
                &plain(
                    &[("tabs", S::Texts(vec!["x".into()]))],
                    &[("tabs", V::Texts(vec!["a".into(), "b".into()]))]
                ),
                "tabs"
            ),
            Some(&S::Texts(vec!["a".into(), "b".into()]))
        );
        let big: Vec<String> = (0..=MAX_SET).map(|i| i.to_string()).collect();
        assert!(plain(
            &[("tabs", S::Texts(vec!["x".into()]))],
            &[("tabs", V::Texts(big))]
        )
        .is_empty());
        assert!(plain(
            &[("tabs", S::Text("x".into()))],
            &[("tabs", V::Texts(vec!["a".into()]))]
        )
        .is_empty());
    }

    #[test]
    fn entries_files_take_new_keys() {
        let rules = Rules {
            any_keys: true,
            ..Rules::default()
        };
        let out = accept(
            &BTreeMap::new(),
            &inc(&[
                ("call_123", V::Text("Rang about the car".into())),
                ("pin", V::Text("1234".into())),
            ]),
            &rules,
        );
        assert_eq!(
            out,
            vec![("call_123".to_string(), S::Text("Rang about the car".into()))]
        );
    }

    #[test]
    fn an_apps_own_rule_is_used_and_never_crashes() {
        let mut rules = Rules::default();
        rules
            .app_text
            .insert("plenty_my_mode".into(), Box::new(|v| v == "a" || v == "b"));
        rules
            .app_text
            .insert("plenty_broken".into(), Box::new(|_| panic!("boom")));
        assert_eq!(
            get(
                &accept(
                    &BTreeMap::new(),
                    &inc(&[("plenty_my_mode", V::Text("a".into()))]),
                    &rules
                ),
                "plenty_my_mode"
            ),
            Some(&S::Text("a".into()))
        );
        assert!(accept(
            &BTreeMap::new(),
            &inc(&[("plenty_my_mode", V::Text("c".into()))]),
            &rules
        )
        .is_empty());
        assert!(!rules.text_ok("plenty_broken", "x"));
        assert!(accept(&cur(&[("", S::Int(1))]), &inc(&[("", V::Whole(2))]), &rules).is_empty());
    }

    #[test]
    fn a_fresh_phone_takes_the_apps_settings_as_their_kinds() {
        let incoming = inc(&[
            ("look", V::Text("classic".into())),
            ("list_sort", V::Text("name".into())),
            ("grid", V::Bool(false)),
            ("new_at_top", V::Bool(false)),
            ("ticked_to_bottom", V::Bool(false)),
            ("day_reminder_at", V::Whole(480)),
            ("notify_changes", V::Bool(false)),
            ("notify_new_lists", V::Bool(false)),
            ("shopping_tab", V::Bool(true)),
            ("share_today", V::Bool(false)),
        ]);
        let out = accept(&BTreeMap::new(), &incoming, &with_defaults(todo()));
        assert_eq!(out.len(), 10);
        assert_eq!(get(&out, "day_reminder_at"), Some(&S::Int(480)));
        assert_eq!(get(&out, "look"), Some(&S::Text("classic".into())));
        assert!(accept(&BTreeMap::new(), &incoming, &Rules::default()).is_empty());
    }

    #[test]
    fn a_fresh_phone_refuses_the_wrong_kind() {
        let out = accept(
            &BTreeMap::new(),
            &inc(&[
                ("grid", V::Text("yes".into())),
                ("day_reminder_at", V::Text("9am".into())),
                ("look", V::Bool(true)),
                ("list_sort", V::Whole(2)),
                ("day_reminder_at_2", V::Whole(1)),
                ("not_ours", V::Bool(true)),
            ]),
            &with_defaults(todo()),
        );
        assert!(out.is_empty(), "{out:?}");
        assert!(accept(
            &BTreeMap::new(),
            &inc(&[("day_reminder_at", V::Whole(i64::MAX))]),
            &with_defaults(todo())
        )
        .is_empty());
        let kinds = cur(&[
            ("since", S::Long(0)),
            ("zoom", S::Float(1.0)),
            ("tabs", S::Texts(vec!["a".into()])),
        ]);
        let more = accept(
            &BTreeMap::new(),
            &inc(&[
                ("since", V::Whole(7)),
                ("zoom", V::Whole(2)),
                ("tabs", V::Texts(vec!["b".into()])),
            ]),
            &with_defaults(kinds),
        );
        assert_eq!(
            more,
            vec![
                ("since".to_string(), S::Long(7)),
                ("zoom".to_string(), S::Float(2.0)),
                ("tabs".to_string(), S::Texts(vec!["b".into()]))
            ]
        );
        assert!(accept(
            &cur(&[("grid", S::Text("x".into()))]),
            &inc(&[("grid", V::Bool(true))]),
            &with_defaults(todo())
        )
        .is_empty());
    }

    #[test]
    fn a_fresh_phone_still_refuses_secrets_this_phone_only_and_bad_text() {
        let mut d = todo();
        for k in [
            "app_pin",
            "box_key",
            "tree_uri",
            "last_list",
            "plenty_connect_server",
            "folder_path",
        ] {
            d.insert(k.into(), S::Text(String::new()));
        }
        let mut rules = with_defaults(d);
        rules
            .app_text
            .insert("look".into(), Box::new(|v| v == "sticky" || v == "classic"));
        let out = accept(
            &BTreeMap::new(),
            &inc(&[
                ("app_pin", V::Text("1234".into())),
                ("box_key", V::Text("k".into())),
                ("tree_uri", V::Text("content://x".into())),
                ("last_list", V::Text("a".into())),
                ("plenty_connect_server", V::Text("s".into())),
                ("folder_path", V::Text("/x".into())),
                ("look", V::Text("neon".into())),
                ("list_sort", V::Text("bad\u{0}".into())),
            ]),
            &rules,
        );
        assert!(out.is_empty(), "{out:?}");
        assert_eq!(
            get(
                &accept(
                    &BTreeMap::new(),
                    &inc(&[("look", V::Text("classic".into()))]),
                    &with_defaults(todo())
                ),
                "look"
            ),
            Some(&S::Text("classic".into()))
        );
        assert_eq!(
            get(
                &accept(
                    &BTreeMap::new(),
                    &inc(&[("font_size", V::Whole(99))]),
                    &with_defaults(shared_kinds())
                ),
                "font_size"
            ),
            Some(&S::Int(3))
        );
    }

    #[test]
    fn a_file_cant_turn_privacy_off_or_set_a_proxy() {
        let on = BTreeMap::from([("plenty_share_privately".to_string(), S::Bool(true))]);
        let rules = with_defaults(shared_kinds());
        let out = accept(
            &on,
            &inc(&[
                ("plenty_share_privately", V::Bool(false)),
                ("plenty_proxy", V::Text("socks5://203.0.113.9:1080".into())),
                ("plenty_offline", V::Bool(true)),
            ]),
            &rules,
        );
        assert!(out.is_empty(), "{out:?}");
        let off = BTreeMap::from([("plenty_lock_exports".to_string(), S::Bool(false))]);
        let out = accept(
            &off,
            &inc(&[("plenty_lock_exports", V::Bool(true))]),
            &rules,
        );
        assert_eq!(get(&out, "plenty_lock_exports"), Some(&S::Bool(true)));
    }

    #[test]
    fn every_shared_setting_comes_to_a_fresh_phone() {
        let shared = shared_kinds();
        let rules = with_defaults(shared.clone());
        for (k, v) in &shared {
            assert!(!is_secret(k), "{k} counts as secret");
            assert!(!is_this_phone_only(k), "{k} counts as this phone only");
            let incoming = match v {
                // the privacy switches come only the safe way (on)
                S::Bool(b) => V::Bool(privacy_guard(k).is_some() || !b),
                S::Int(_) => V::Whole(if k == "first_day_of_week" { 2 } else { 1 }),
                S::Long(_) => V::Whole(60_000),
                _ => V::Text(if k == "date_format" {
                    "yyyy-MM-dd".into()
                } else {
                    String::new()
                }),
            };
            assert_eq!(
                accept(&BTreeMap::new(), &[(k.clone(), incoming)], &rules).len(),
                1,
                "{k}"
            );
        }
        assert_eq!(
            get(
                &accept(
                    &BTreeMap::new(),
                    &inc(&[("unlock_timeout_duration_ms", V::Whole(60_000))]),
                    &rules
                ),
                "unlock_timeout_duration_ms"
            ),
            Some(&S::Long(60_000))
        );
        for k in [
            "font_size",
            "show_checkmarks_on_switches",
            "unlock_timeout_duration_ms",
            "plenty_theme_mode",
            "plenty_accent_color",
            "plenty_bar_color",
            "plenty_region_country",
            "plenty_format_currency",
            "plenty_secure_screen",
            "plenty_high_contrast",
        ] {
            assert!(shared.contains_key(k), "{k}");
        }
    }

    #[test]
    fn ordinary_names_are_not_secrets() {
        for n in [
            "shopping_tab",
            "prevent_phone_from_sleeping",
            "notify_hourly",
            "pinned_lists",
            "keyboard_sound",
            "volume_buttons",
            "hashtags_on",
        ] {
            assert!(!is_secret(n), "{n}");
            assert!(!is_this_phone_only(n), "{n}");
        }
        for n in [
            "pin",
            "app_pin",
            "lockpin",
            "pin_hash",
            "app_password_hash",
            "box_key",
            "boxKey",
            "folderkeys",
            "plenty_sync_keys",
            "ai_key",
            "ha_url",
            "baseUrl",
            "home_address",
            "warranty_server",
            "mail_passphrase",
            "protected_folder_type_/storage/x",
            "password_retry_count",
        ] {
            assert!(is_secret(n), "{n}");
        }
        for n in [
            "storage_volume",
            "volume_uuid",
            "otg_real_path_2",
            "sd_card_path_2",
            "last_folder",
            "protected_folder_path_/x",
        ] {
            assert!(is_secret(n) || is_this_phone_only(n), "{n}");
        }
    }

    #[test]
    fn protected_settings_only_ever_turn_on() {
        let guard = |safe: Option<Setting>| Rules {
            guarded: BTreeMap::from([("lock_id_cards".to_string(), safe)]),
            ..Rules::default()
        };
        let on = guard(Some(S::Bool(true)));
        assert!(accept(
            &cur(&[("lock_id_cards", S::Bool(true))]),
            &inc(&[("lock_id_cards", V::Bool(false))]),
            &on
        )
        .is_empty());
        let mut fresh = guard(Some(S::Bool(true)));
        fresh.defaults.insert("lock_id_cards".into(), S::Bool(true));
        assert!(accept(
            &BTreeMap::new(),
            &inc(&[("lock_id_cards", V::Bool(false))]),
            &fresh
        )
        .is_empty());
        assert_eq!(
            get(
                &accept(
                    &cur(&[("lock_id_cards", S::Bool(false))]),
                    &inc(&[("lock_id_cards", V::Bool(true))]),
                    &on
                ),
                "lock_id_cards"
            ),
            Some(&S::Bool(true))
        );
        assert!(accept(
            &cur(&[("lock_id_cards", S::Bool(true))]),
            &inc(&[("lock_id_cards", V::Bool(true))]),
            &on
        )
        .is_empty());
        let never = Rules {
            guarded: BTreeMap::from([("lock_after".to_string(), None)]),
            ..Rules::default()
        };
        assert!(accept(
            &cur(&[("lock_after", S::Int(5))]),
            &inc(&[("lock_after", V::Whole(60))]),
            &never
        )
        .is_empty());
        let out = accept(
            &cur(&[("lock_id_cards", S::Bool(true)), ("grid", S::Bool(true))]),
            &inc(&[("lock_id_cards", V::Bool(false)), ("grid", V::Bool(false))]),
            &on,
        );
        assert_eq!(out, vec![("grid".to_string(), S::Bool(false))]);
    }

    #[test]
    fn counters_and_one_time_markers_stay_on_this_phone() {
        for n in [
            "app_run_count",
            "last_version",
            "was_rate_prompt_shown",
            "was_donation_prompt_shown",
            "support_prompt_first_launch_timestamp",
            "had_thank_you_installed",
            "plenty_bin_told",
            "plenty_bin_tell_pending",
            "plenty_open_by_default_asked",
            "text_color",
            "background_color",
            "primary_color_2",
            "accent_color",
            "app_icon_color",
            "is_using_system_theme",
            "whats_new_version",
            "events_seen",
            "hide_folder_tooltip_shown",
            "was_local_account_initialized",
        ] {
            assert!(is_this_phone_only(n), "{n}");
        }
        let out = plain(
            &[
                ("app_run_count", S::Int(3)),
                ("text_color", S::Int(1)),
                ("grid", S::Bool(true)),
            ],
            &[
                ("app_run_count", V::Whole(99)),
                ("text_color", V::Whole(5)),
                ("grid", V::Bool(false)),
            ],
        );
        assert_eq!(out, vec![("grid".to_string(), S::Bool(false))]);
        for n in [
            "show_info_bubble",
            "contacts_grid_column_count",
            "plenty_accent_color",
            "widget_bg_color",
            "use_english",
        ] {
            assert!(!is_this_phone_only(n), "{n}");
        }
    }

    #[test]
    fn apps_mark_their_own_this_phone_only_settings() {
        let mine = vec!["start_folder".to_string(), "folder_view_*".to_string()];
        assert!(is_this_phone_only_for("start_folder", &mine));
        assert!(is_this_phone_only_for(
            "folder_view_/storage/emulated/0/DCIM",
            &mine
        ));
        assert!(!is_this_phone_only_for("folder_view", &mine));
        assert!(!is_this_phone_only_for("grid", &mine));
        assert!(!is_this_phone_only_for("grid", &["*".to_string()]));
        let rules = Rules {
            phone_only: mine,
            ..Rules::default()
        };
        let out = accept(
            &cur(&[
                ("start_folder", S::Text("a".into())),
                ("grid", S::Bool(true)),
                ("folder_view_x", S::Int(1)),
            ]),
            &inc(&[
                ("start_folder", V::Text("b".into())),
                ("grid", V::Bool(false)),
                ("folder_view_x", V::Whole(2)),
            ]),
            &rules,
        );
        assert_eq!(out, vec![("grid".to_string(), S::Bool(false))]);
    }

    #[test]
    fn the_sim_chosen_for_a_number_is_this_phones_own() {
        assert!(is_this_phone_only("remember_sim_0412345678"));
        assert!(is_this_phone_only("remember_sim_"));
        assert!(!is_this_phone_only("show_sim_in_list"));
    }

    #[test]
    fn typed_values_read_back() {
        let m = file_json(
            &cur(&[
                ("grid", S::Bool(true)),
                ("app_pin", S::Text("1".into())),
                ("zoom", S::Float(1.5)),
                ("tabs", S::Texts(vec!["a".into()])),
            ]),
            &|_| false,
        );
        assert!(!m.contains_key("app_pin"));
        assert_eq!(typed_value(&m["grid"]), Some(V::Bool(true)));
        assert_eq!(typed_value(&m["zoom"]), Some(V::Decimal(1.5)));
        assert_eq!(typed_value(&m["tabs"]), Some(V::Texts(vec!["a".into()])));
        assert_eq!(
            typed_value(&json!({ "t": "i", "v": 2.0 })),
            Some(V::Decimal(2.0))
        );
        assert_eq!(typed_value(&json!({ "t": "set", "v": ["a", 1] })), None);
        assert_eq!(typed_value(&json!({ "t": "x", "v": 1 })), None);
    }
}
