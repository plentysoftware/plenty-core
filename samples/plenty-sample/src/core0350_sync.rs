//! Plenty Core 0.35.0's sync pieces in the sample (Settings › Sample checks), each with made-up data: the brake's
//! question, a sync clash, Undo of a bulk change on a real store, Keep changes for…, a fetch that never reaches a home
//! address, a new password that seals data, and a transcript's language label. Each tap says what it did.

use std::cell::Cell;

use plenty_sync::brake::Held;
use plenty_sync::clash::Clash;
use plenty_ui::settings::Row;
use plenty_ui::words::word;
use serde_json::json;

use crate::SampleWindow;

const ROWS: [(&str, &str); 7] = [
    ("sample_c350_brake", "Delete 55 of 60 contacts"),
    ("sample_c350_clash", "A sync clash: two versions"),
    ("sample_c350_undo", "Undo a bulk delete"),
    ("sample_c350_keep", "Keep changes for"),
    ("sample_c350_local", "Fetch a home address from outside"),
    ("sample_c350_password", "A new password that seals data"),
    ("sample_c350_language", "A transcript's language"),
];

thread_local! {
    /// Taps so far, so two taps never say the same.
    static TAPS: Cell<usize> = const { Cell::new(0) };
}

fn tap() -> usize {
    TAPS.with(|t| {
        t.set(t.get() + 1);
        t.get()
    })
}

/// The rows, at the end of Sample checks.
pub fn rows(rows: &mut Vec<Row>) {
    for (id, title) in ROWS {
        rows.push(Row::Action {
            title: title.into(),
            info: None,
            id,
            value: None,
            danger: false,
            icon: None,
        });
    }
}

/// Whether the row is one of these.
pub fn handles(id: &str) -> bool {
    ROWS.iter().any(|(r, _)| *r == id)
}

/// A row tapped.
pub fn tapped(w: &SampleWindow, id: &str) {
    match id {
        "sample_c350_brake" => brake(w),
        "sample_c350_clash" => clash(w),
        "sample_c350_undo" => undo(w),
        "sample_c350_keep" => keep(w),
        "sample_c350_local" => local(w),
        "sample_c350_password" => password(w),
        _ => language(w),
    }
}

fn say(w: &SampleWindow, said: String) {
    w.set_message(format!("{said} ({})", tap()).into());
}

fn brake(w: &SampleWindow) {
    let held = Held {
        c: "contacts".into(),
        count: 55,
        total: 60,
        hold: None,
    };
    let (title, body, go, keep) = plenty_ui::brake::question(&held, "contacts");
    let weak = slint::ComponentHandle::as_weak(w);
    crate::open_confirm(w, &title, &body, &go, &keep, true, move |yes| {
        if let Some(w) = weak.upgrade() {
            if yes {
                say(&w, "55 contacts deleted".into());
            } else {
                say(&w, plenty_ui::brake::kept(55, "contacts"));
            }
        }
    });
}

fn made_up_clash() -> Clash {
    Clash {
        c: "contacts".into(),
        id: "nan".into(),
        mine: json!({ "name": "Grandma June", "mobile": "0400 000 003", "address": "4 Example St" }),
        theirs: json!({ "name": "Grandma June", "mobile": "0400 000 002", "address": "4 Example St" }),
        at: 0,
    }
}

fn clash(w: &SampleWindow) {
    let c = made_up_clash();
    let labels = |k: &str| match k {
        "name" => "Name".to_string(),
        "mobile" => "Mobile".to_string(),
        "address" => "Address".to_string(),
        _ => String::new(),
    };
    let (mine, theirs) = plenty_ui::clash::sides(&c, "9:58 am", "10:12 am", &labels);
    let differ: Vec<String> = mine
        .lines
        .iter()
        .zip(theirs.lines.iter())
        .filter(|(a, _)| a.changed)
        .map(|(a, b)| format!("{}: {} · {}", a.label, a.value, b.value))
        .collect();
    let body = format!(
        "{}\n{}\n{}",
        plenty_ui::clash::explain("Grandma June", "contact"),
        differ.join("\n"),
        word("plenty_core_clash_after")
    );
    let weak = slint::ComponentHandle::as_weak(w);
    crate::open_confirm(
        w,
        word("plenty_core_clash_title"),
        &body,
        plenty_ui::clash::keep_label(0),
        plenty_ui::clash::keep_label(1),
        false,
        move |mine| {
            if let Some(w) = weak.upgrade() {
                say(
                    &w,
                    plenty_ui::clash::keep_label(if mine { 0 } else { 1 }).to_string(),
                );
            }
        },
    );
}

/// A store of the sample's own for Undo, in the app's cache (beside the shared folder), as Warranty pieces' is.
fn store_here() -> Option<plenty_store::Store> {
    let phone = crate::system::phone()?;
    let shared = plenty_shell::files::shared_file(phone, "probe")?;
    let dir = shared.parent()?.parent()?.join("core0350-undo");
    plenty_store::Store::open(&dir).ok()
}

thread_local! {
    /// The bulk delete waiting for Undo.
    static BATCH: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn undo(w: &SampleWindow) {
    let Some(store) = store_here() else {
        say(w, "There's no room for a store here".into());
        return;
    };
    let now = 1_000;
    let waiting = BATCH.with(|b| b.borrow_mut().take());
    let said = match waiting {
        Some(batch) => match store.undo_batch(&batch, now) {
            Ok(n) => plenty_ui::history::undone(n),
            Err(e) => e.to_string(),
        },
        None => {
            let names = ["Alex", "Sam", "Riley"];
            let deleted = delete_three(&store, &names, now);
            match deleted {
                Ok(batch) => {
                    BATCH.with(|b| *b.borrow_mut() = Some(batch));
                    format!(
                        "{} · tap again to {}",
                        plenty_ui::history::moved_to_bin(names.len()),
                        plenty_ui::history::buttons().0
                    )
                }
                Err(e) => e.to_string(),
            }
        }
    };
    say(w, said);
}

/// Three made-up contacts, then deleted together as one bulk change.
fn delete_three(
    store: &plenty_store::Store,
    names: &[&str],
    now: i64,
) -> Result<String, plenty_store::StoreError> {
    for n in names {
        store.put("contacts", n, json!({ "name": n }), now)?;
    }
    let batch = store.begin_batch("Deleted 3 contacts", now)?;
    for n in names {
        store.delete("contacts", n, now)?;
    }
    store.end_batch()?;
    Ok(batch)
}

fn keep(w: &SampleWindow) {
    let choices: Vec<String> = plenty_ui::history::keep_choices()
        .into_iter()
        .map(|(words, _, default)| {
            if default {
                format!("{words} ({})", word("plenty_core_history_default"))
            } else {
                words
            }
        })
        .collect();
    say(
        w,
        format!(
            "{}: {}",
            word("plenty_core_history_keep_title"),
            choices.join(" · ")
        ),
    );
}

fn local(w: &SampleWindow) {
    let got = plenty_sync::http::fetch_outside(
        "https://192.168.1.20/pass.pkpass",
        plenty_sync::http::FetchLimits::WEATHER,
        &[],
    );
    say(
        w,
        match got {
            Ok(_) => "Fetched (it shouldn't have been)".into(),
            Err(e) => e.to_string(),
        },
    );
}

fn password(w: &SampleWindow) {
    let weak = slint::ComponentHandle::as_weak(w);
    crate::open_new_password(
        w,
        word("plenty_backup_password"),
        word("plenty_backup_password_info"),
        move |pw| {
            if let Some(w) = weak.upgrade() {
                say(
                    &w,
                    match pw {
                        Some(p) => format!("A password of {} characters", p.chars().count()),
                        None => "No password set".into(),
                    },
                );
            }
        },
    );
}

fn language(w: &SampleWindow) {
    use plenty_transcribe::runner::{Language, SHOW_FLOOR};
    say(
        w,
        format!(
            "{} · lines under {}% sure are shown quieter",
            word(Language::EnglishOnly.word_key()),
            SHOW_FLOOR / 10
        ),
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_row_is_answered() {
        for (id, _) in super::ROWS {
            assert!(super::handles(id));
        }
        assert!(!super::handles("sample_bulk"));
    }
}
