//! Writes `plenty_model::family::FAMILY`, `SYNCING`, `NEEDS` and `ROWS` from `family.toml` (Plenty Core 0.34.0, plans 1.4 and
//! 3.2), so the family's app list is typed once. Only the little TOML that file uses is read (tables `[[app]]`, strings, `true` and
//! `false`, one-line lists of strings, `#` comments), so plenty-model gains no build dependency: the Connect server
//! pins this crate too.

use std::fmt::Write as _;

/// One `[[app]]` as read.
#[derive(Default)]
struct App {
    package: Option<String>,
    short: Option<String>,
    slug: Option<String>,
    setup_needs: Vec<String>,
    first_use_needs: Vec<String>,
    syncs: bool,
    door: bool,
    key: Option<String>,
    collections: Vec<String>,
    restore_checked: bool,
    format_rows: Option<Vec<String>>,
    hide_rows: Vec<String>,
}

/// The Format page's rows an app may list in `format_rows` (Plenty Core 0.34.3); plenty-ui's tests check each is a
/// row of its Format page.
const FORMAT_ROWS: [&str; 8] = [
    "units",
    "temperature",
    "currency",
    "thousands",
    "energy",
    "date",
    "time",
    "first_day",
];

/// A value on the right of `=`.
enum Value {
    Text(String),
    Bool(bool),
    List(Vec<String>),
}

fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed=family.toml");
    println!("cargo:rerun-if-changed=build.rs");
    let dir = std::env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?;
    let source = std::fs::read_to_string(std::path::Path::new(&dir).join("family.toml"))
        .map_err(|e| format!("family.toml couldn't be read: {e}"))?;
    let apps = read(&source)?;
    let out = std::env::var("OUT_DIR").map_err(|e| e.to_string())?;
    std::fs::write(std::path::Path::new(&out).join("family.rs"), write(&apps)?)
        .map_err(|e| format!("family.rs couldn't be written: {e}"))
}

/// The text before a `#` that isn't inside a string.
fn without_comment(line: &str) -> &str {
    let mut in_text = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_text = !in_text,
            '#' if !in_text => return line.get(..i).unwrap_or(line),
            _ => {}
        }
    }
    line
}

/// A string in double quotes, without escapes (family.toml needs none).
fn text(s: &str, at: usize) -> Result<String, String> {
    let inner = s
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| {
            format!("family.toml line {at}: expected a string in double quotes, found {s}")
        })?;
    if inner.contains('"') || inner.contains('\\') {
        return Err(format!(
            "family.toml line {at}: quotes and backslashes aren't read here"
        ));
    }
    Ok(inner.to_string())
}

fn value(s: &str, at: usize) -> Result<Value, String> {
    match s {
        "true" => Ok(Value::Bool(true)),
        "false" => Ok(Value::Bool(false)),
        _ if s.starts_with('[') => {
            let inner = s
                .strip_prefix('[')
                .and_then(|s| s.strip_suffix(']'))
                .ok_or_else(|| {
                    format!("family.toml line {at}: a list must close on its own line")
                })?;
            inner
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| text(s, at))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        _ => text(s, at).map(Value::Text),
    }
}

fn read(source: &str) -> Result<Vec<App>, String> {
    let mut apps: Vec<App> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let at = n + 1;
        let line = without_comment(line).trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[app]]" {
            apps.push(App::default());
            continue;
        }
        let (name, v) = line
            .split_once('=')
            .ok_or_else(|| format!("family.toml line {at}: expected [[app]] or name = value"))?;
        let app = apps
            .last_mut()
            .ok_or_else(|| format!("family.toml line {at}: a value before the first [[app]]"))?;
        match (name.trim(), value(v.trim(), at)?) {
            ("package", Value::Text(t)) => app.package = Some(t),
            ("short", Value::Text(t)) => app.short = Some(t),
            ("slug", Value::Text(t)) => app.slug = Some(t),
            ("setup_needs", Value::List(l)) => app.setup_needs = need_names(l, at)?,
            ("first_use_needs", Value::List(l)) => app.first_use_needs = need_names(l, at)?,
            ("key", Value::Text(t)) => app.key = Some(t),
            ("syncs", Value::Bool(b)) => app.syncs = b,
            ("door", Value::Bool(b)) => app.door = b,
            ("collections", Value::List(l)) => app.collections = l,
            ("restore_checked", Value::Bool(b)) => app.restore_checked = b,
            ("format_rows", Value::List(l)) => {
                for n in &l {
                    if !FORMAT_ROWS.contains(&n.as_str()) {
                        return Err(format!(
                            "family.toml line {at}: {n} isn't one of Format's rows ({})",
                            FORMAT_ROWS.join(", ")
                        ));
                    }
                }
                app.format_rows = Some(need_names(l, at)?);
            }
            ("hide_rows", Value::List(l)) => app.hide_rows = need_names(l, at)?,
            (other, _) => {
                return Err(format!(
                    "family.toml line {at}: {other} isn't known here, or has the wrong kind of value (add it to \
                     plenty-model's build.rs and FamilyApp)"
                ))
            }
        }
    }
    Ok(apps)
}

/// A list of needs' names (plan 3.2): lower case and underscores, each once. plenty-shell's tests check each is a
/// `permission::Need` it knows.
fn need_names(names: Vec<String>, at: usize) -> Result<Vec<String>, String> {
    for (i, n) in names.iter().enumerate() {
        if n.is_empty() || !n.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            return Err(format!(
                "family.toml line {at}: {n} isn't a need's name (lower case and _)"
            ));
        }
        if names.iter().take(i).any(|m| m == n) {
            return Err(format!("family.toml line {at}: {n} is listed twice"));
        }
    }
    Ok(names)
}

/// One app's needs as Rust.
fn needs_line(package: &str, app: &App) -> String {
    let list = |l: &[String]| {
        l.iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "    AppNeeds {{ package: {package:?}, setup: &[{}], first_use: &[{}] }},\n",
        list(&app.setup_needs),
        list(&app.first_use_needs)
    )
}

/// One app's shared rows as Rust.
fn rows_line(package: &str, app: &App) -> String {
    let list = |l: &[String]| {
        l.iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let format = match &app.format_rows {
        Some(l) => format!("Some(&[{}])", list(l)),
        None => "None".to_string(),
    };
    format!(
        "    AppRows {{ package: {package:?}, format: {format}, hidden: &[{}] }},\n",
        list(&app.hide_rows)
    )
}

fn write(apps: &[App]) -> Result<String, String> {
    let mut out = String::from(
        "/// Every Plenty app, from `family.toml`, in the order \"Use Plenty Connect?\" may ask.\n\
         pub const FAMILY: &[FamilyApp] = &[\n",
    );
    let mut syncing = String::from(
        "/// The packages of the apps that sync, in `family.toml`'s order: first the apps that \
         synced before the move to Rust, in their old order, then the newer apps.\npub const SYNCING: &[&str] = &[\n",
    );
    let mut needs = String::from(
        "/// What each app asks for during setup and at first use (plan 3.2), in `family.toml`'s order.\n\
         pub const NEEDS: &[AppNeeds] = &[\n",
    );
    let mut rows = String::from(
        "/// Which shared Settings rows each app shows (Plenty Core 0.34.3), in `family.toml`'s order.\n\
         pub const ROWS: &[AppRows] = &[\n",
    );
    for (i, app) in apps.iter().enumerate() {
        let missing = |what: &str| format!("family.toml's app number {} has no {what}", i + 1);
        let package = app.package.as_deref().ok_or_else(|| missing("package"))?;
        let short = app.short.as_deref().ok_or_else(|| missing("short"))?;
        let slug = app.slug.as_deref().ok_or_else(|| missing("slug"))?;
        let key = match app.key.as_deref() {
            None | Some("plenty") => "SigningKey::Plenty",
            Some("restock") => "SigningKey::Restock",
            Some(other) => return Err(format!("{package}: key {other} isn't plenty or restock")),
        };
        let collections: Vec<String> = app.collections.iter().map(|c| format!("{c:?}")).collect();
        writeln!(
            out,
            "    FamilyApp {{ package: {package:?}, short: {short:?}, slug: {slug:?}, syncs: {}, door: {}, key: {key}, \
             collections: &[{}], restore_checked: {} }},",
            app.syncs,
            app.door,
            collections.join(", "),
            app.restore_checked
        )
        .map_err(|e| e.to_string())?;
        if app.syncs {
            writeln!(syncing, "    {package:?},").map_err(|e| e.to_string())?;
        }
        needs.push_str(&needs_line(package, app));
        rows.push_str(&rows_line(package, app));
    }
    out.push_str("];\n");
    syncing.push_str("];\n");
    needs.push_str("];\n");
    out.push_str(&syncing);
    rows.push_str("];\n");
    out.push_str(&needs);
    out.push_str(&rows);
    Ok(out)
}
