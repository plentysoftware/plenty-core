//! The recycle bin's selecting and its big jobs (Plenty Core 0.34.9; Declan's phone, 26 Dec 2026: a big bin froze
//! the app): a hold or ⋮ › Select, Select all, Bring back or Delete for good for what's chosen, and Empty bin with
//! its count, each run off the screen's thread in chunks of 400 with "Deleting 400 of 3,000…". Settings › Sample
//! checks › Core 0.34.8 pieces › Empty a big recycle bin fills it with 3,000 made-up things; the screens walk selects all,
//! deletes them, fills it again and empties it.

use std::time::Duration;

use plenty_ui::bulk::grouped;
use plenty_ui::words::fill;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{BinItem, SampleWindow};

/// How long each made-up chunk of 400 takes, so the progress line shows.
const PAUSE: Duration = Duration::from_millis(60);

/// The made-up things in the big bin.
pub const BIG: usize = 3_000;

fn items(w: &SampleWindow) -> ModelRc<BinItem> {
    w.get_bin_items()
}

fn picked(w: &SampleWindow) -> ModelRc<bool> {
    w.get_bin_picked()
}

fn set_picked(w: &SampleWindow, rows: Vec<bool>) {
    let model = picked(w);
    match model.as_any().downcast_ref::<VecModel<bool>>() {
        Some(m) => m.set_vec(rows),
        None => w.set_bin_picked(ModelRc::new(VecModel::from(rows))),
    }
}

fn set_items(w: &SampleWindow, rows: Vec<BinItem>) {
    let model = items(w);
    match model.as_any().downcast_ref::<VecModel<BinItem>>() {
        Some(m) => m.set_vec(rows),
        None => w.set_bin_items(ModelRc::new(VecModel::from(rows))),
    }
}

/// The bar's count, and whether everything is chosen.
fn count(w: &SampleWindow) {
    let p = picked(w);
    let n = p.iter().filter(|on| *on).count();
    let total = p.row_count();
    w.set_bin_count(fill("plenty_core_select_count", &[&grouped(n)]).into());
    w.set_bin_all(total > 0 && n == total);
}

fn close(w: &SampleWindow) {
    w.set_bin_selecting(false);
    set_picked(w, Vec::new());
}

/// Fills the bin with [`BIG`] made-up things and opens it.
pub fn open_big(w: &SampleWindow) {
    let now = 1_797_134_700_000i64;
    let rows = (0..BIG)
        .map(|i| BinItem {
            title: format!("Made-up note {}", i + 1).into(),
            line: plenty_ui::bin::line(
                now - (i as i64 % 29 + 1) * 86_400_000,
                now,
                660,
                "dd/MM/yyyy",
                false,
            )
            .into(),
        })
        .collect();
    close(w);
    set_items(w, rows);
    w.set_screen(3);
    crate::core0347::phone_log("bin: 3,000 made-up things");
}

/// Deletes (or brings back) these rows of the bin off the screen's thread, in chunks of 400, saying how far it is.
fn job(w: &SampleWindow, rows: Vec<usize>, back: bool) {
    let ids: Vec<String> = rows.iter().map(|i| i.to_string()).collect();
    let work = move |tell: &mut dyn FnMut(usize, usize)| {
        let remove = |chunk: &[String]| {
            std::thread::sleep(PAUSE);
            Some(chunk.len())
        };
        let gone = plenty_shell::bulk::in_chunks(&ids, remove, tell);
        (gone.done, gone.failed.len())
    };
    let progress = move |w: &SampleWindow, n: usize, of: usize| {
        let said = if back {
            plenty_ui::bin::restoring(n, of)
        } else {
            plenty_ui::bulk::deleting(n, of)
        };
        w.set_message(said.into());
    };
    let finished = move |w: &SampleWindow, done: usize, failed: usize| {
        let gone: std::collections::BTreeSet<usize> = rows.into_iter().collect();
        let kept: Vec<BinItem> = items(w)
            .iter()
            .enumerate()
            .filter(|(i, _)| !gone.contains(i))
            .map(|(_, it)| it)
            .collect();
        set_items(w, kept);
        close(w);
        w.set_bin_busy(false);
        let said = if back {
            plenty_ui::bin::restored(done)
        } else {
            plenty_ui::bulk::deleted(done, failed)
        };
        crate::core0347::phone_log(&format!("bin: {said}"));
        w.set_message(said.into());
    };
    w.set_bin_busy(true);
    crate::run_bulk(w, work, progress, finished);
}

/// The chosen rows.
fn chosen(w: &SampleWindow) -> Vec<usize> {
    picked(w)
        .iter()
        .enumerate()
        .filter(|(_, on)| *on)
        .map(|(i, _)| i)
        .collect()
}

/// Asks first with the count (`bin::empty_sure`), then deletes these rows for good.
fn ask_then_delete(w: &SampleWindow, rows: Vec<usize>) {
    if rows.is_empty() {
        return;
    }
    let (title, body, yes, no) = plenty_ui::bin::empty_sure(rows.len());
    let weak = w.as_weak();
    let then = move |sure: bool| {
        if let (true, Some(w)) = (sure, weak.upgrade()) {
            job(&w, rows, false);
        }
    };
    crate::open_confirm(w, &title, &body, &yes, &no, true, then);
}

/// Wires the bin's selecting, Empty bin and the big jobs, once at start.
pub fn wire(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_bin_select_start(move |i| {
        let Some(w) = weak.upgrade() else { return };
        let n = items(&w).row_count();
        if n == 0 {
            return;
        }
        let mut rows = vec![false; n];
        if let Some(on) = usize::try_from(i).ok().and_then(|i| rows.get_mut(i)) {
            *on = true;
        }
        set_picked(&w, rows);
        w.set_bin_selecting(true);
        count(&w);
    });
    let weak = w.as_weak();
    w.on_bin_toggled(move |i| {
        let Some(w) = weak.upgrade() else { return };
        let p = picked(&w);
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        if let Some(on) = p.row_data(i) {
            p.set_row_data(i, !on);
        }
        count(&w);
    });
    let weak = w.as_weak();
    w.on_bin_select_all(move || {
        let Some(w) = weak.upgrade() else { return };
        set_picked(&w, vec![true; items(&w).row_count()]);
        count(&w);
    });
    let weak = w.as_weak();
    w.on_bin_select_none(move || {
        let Some(w) = weak.upgrade() else { return };
        set_picked(&w, vec![false; items(&w).row_count()]);
        count(&w);
    });
    let weak = w.as_weak();
    w.on_bin_select_close(move || {
        if let Some(w) = weak.upgrade() {
            close(&w);
        }
    });
    let weak = w.as_weak();
    w.on_bin_restore_chosen(move || {
        let Some(w) = weak.upgrade() else { return };
        let rows = chosen(&w);
        if !rows.is_empty() {
            job(&w, rows, true);
        }
    });
    let weak = w.as_weak();
    w.on_bin_delete_chosen(move || {
        let Some(w) = weak.upgrade() else { return };
        let rows = chosen(&w);
        ask_then_delete(&w, rows);
    });
    let weak = w.as_weak();
    w.on_bin_empty(move || {
        let Some(w) = weak.upgrade() else { return };
        let rows = (0..items(&w).row_count()).collect();
        ask_then_delete(&w, rows);
    });
}
