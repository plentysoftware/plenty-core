//! Credits a Core crate brings with it (Plenty Core 0.35.4): a crate that carries other people's data or code that
//! must be credited (plenty-numbers' libphonenumber data, Apache-2.0) adds its line here when it's first used or
//! when the app starts it, and Settings › About shows every line added, after the app's own credits. An app that
//! doesn't depend on that crate never adds it, so its About doesn't show it.
//!
//! ```
//! plenty_model::credits::add("Example data (Example), MIT License");
//! plenty_model::credits::add("Example data (Example), MIT License");
//! assert_eq!(plenty_model::credits::all().iter().filter(|c| c.starts_with("Example data")).count(), 1);
//! ```

use std::sync::Mutex;

static CREDITS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Adds a credit line (once, however often it's added).
pub fn add(line: &'static str) {
    let mut all = CREDITS.lock().unwrap_or_else(|e| e.into_inner());
    if !all.contains(&line) {
        all.push(line);
    }
}

/// Every credit line added, in the order they came.
pub fn all() -> Vec<&'static str> {
    CREDITS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
