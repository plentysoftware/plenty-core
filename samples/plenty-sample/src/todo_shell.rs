//! The sample's try-out of the shell's To Do pieces (docs/SHELL.md "Reminders", "Widgets with a list" and "A table for
//! other Plenty apps"), reported in the phone's log (tag `plenty`, ids and counts only). A reminder in a minute, with
//! Mark done:
//!
//! ```text
//! adb shell am start -n org.plentysoftware.sample/android.app.NativeActivity --es plenty_open remind:60
//! adb shell content query --uri content://org.plentysoftware.sample.today/due
//! ```
//!
//! (The `content query` is refused from adb's shell: the table is guarded by the signature-only permission, as To
//! Do's is; another app signed with the sample's key can read it.)

use std::time::{SystemTime, UNIX_EPOCH};

use plenty_shell::notify;
use plenty_shell::phone::Phone;
use plenty_shell::remind::{self, Button, Event, Reminder};
use plenty_shell::table::{Cell, Table};
use plenty_shell::widget::{WidgetRow, WidgetView};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// To Do 0.20.4's notification number: the to-do id's Java hash code.
fn java_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

fn test_reminder(id: &str, secs: i64) -> Reminder {
    Reminder {
        title: "Put the bins out".into(),
        text: "House".into(),
        channel: "due".into(),
        open: "list:House".into(),
        buttons: vec![Button::new(&format!("done:{id}"), "Mark done")],
        ..Reminder::new(id, now() + secs * 1000, java_hash(id))
    }
}

/// Opened at a place from adb: `remind:<secs>` sets a reminder; `remindplan` sets three at once; `remindcancel:<id>`
/// takes one away. True when it was one of these.
pub fn try_out(phone: &Phone, place: &str) -> bool {
    let (what, arg) = place.split_once(':').unwrap_or((place, ""));
    let _ = notify::channel(phone, "due", "Reminders", true);
    match what {
        "remind" => {
            let secs = arg.parse::<i64>().unwrap_or(60);
            let r = remind::set(phone, &test_reminder("todo-1", secs));
            phone.log(&format!(
                "remind: set in {secs} s: {:?}, exact {}, planned {}",
                r.is_ok(),
                remind::exact_allowed(phone),
                remind::planned(phone).reminders.len()
            ));
        }
        "remindplan" => {
            let r = remind::plan(
                phone,
                &[
                    test_reminder("a", 120),
                    test_reminder("b", 180),
                    test_reminder("c", 240),
                ],
            );
            phone.log(&format!(
                "remind: plan of 3: {:?}, planned {}",
                r.is_ok(),
                remind::planned(phone).reminders.len()
            ));
        }
        "remindcancel" => {
            let _ = remind::cancel(phone, arg);
            phone.log(&format!(
                "remind: cancelled, planned {}",
                remind::planned(phone).reminders.len()
            ));
        }
        _ => return false,
    }
    true
}

/// The sample's `reminder` hook: logs each event (To Do plans its next 40 here).
pub fn reminder_event(event: &Event, phone: &Phone) {
    let what = match event {
        Event::Shown { .. } => "shown",
        Event::Late { .. } => "late",
        Event::Missed { .. } => "missed",
        Event::Reset { .. } => "reset",
        Event::Older { .. } => "older",
    };
    phone.log(&format!("remind: event {what}"));
}

/// The sample's `table` hook: To Do's today door, with its columns and two made-up rows.
pub fn table(path: &str, _phone: &Phone) -> Option<Table> {
    if path != "due" {
        return None;
    }
    let mut t = Table::new(&["title", "list", "due", "has_time"]);
    let _ = t.row(vec![
        Cell::text("Renew the car rego"),
        Cell::text("House"),
        Cell::Int(now() - 86_400_000),
        Cell::Int(0),
    ]);
    let _ = t.row(vec![
        Cell::text("Put the bins out"),
        Cell::text("House"),
        Cell::Int(now() + 3_600_000),
        Cell::Int(1),
    ]);
    Some(t)
}

/// The sample's list widget (`SampleListWidget`): four to-dos to tick, kept in a small file; a tap on the words opens
/// the sample at the to-do.
pub fn list_widget(tap: Option<&str>, phone: &Phone) -> Option<WidgetView> {
    let file = phone.files()?.join("widget_ticks.txt");
    let mut ticked: Vec<String> = std::fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    if let Some(id) = tap.and_then(|t| t.strip_prefix("tick:")) {
        if ticked.iter().any(|t| t == id) {
            ticked.retain(|t| t != id);
        } else {
            ticked.push(id.to_string());
        }
        let _ = std::fs::write(&file, ticked.join("\n"));
    }
    let items = [
        ("milk", "Milk"),
        ("bread", "Bread"),
        ("bananas", "Bananas"),
        ("coffee", "Coffee beans"),
    ];
    let open = items
        .iter()
        .filter(|(id, _)| !ticked.iter().any(|t| t == id))
        .count();
    let rows = items
        .iter()
        .map(|(id, title)| {
            let done = ticked.iter().any(|t| t == id);
            WidgetRow::new()
                .text("row_title", title)
                .crossed_out("row_title", done)
                .image(
                    "row_tick",
                    if done {
                        "sample_tick_on"
                    } else {
                        "sample_tick_off"
                    },
                )
                .spoken(
                    "row_tick",
                    &format!("{} {title}", if done { "Untick" } else { "Tick" }),
                )
                .tap("row_tick", &format!("tick:{id}"))
                .open("row_title", &format!("todo:{id}"))
        })
        .collect();
    Some(
        WidgetView::new("sample_list_widget")
            .text("list_name", "Groceries")
            .text("list_count", &format!("{open} to do"))
            .open("list_name", "list:Groceries")
            .empty("list_rows", "list_empty")
            .rows("list_rows", "sample_list_row", rows),
    )
}
