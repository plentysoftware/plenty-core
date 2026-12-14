//! The sample's "Budget pieces" screen (Settings › Sample checks): Plenty Budget's Plenty Core pieces with made-up
//! numbers: chips in the top bar, the period switcher, Left to spend's bar with the "over" and money-in colours, the
//! donut beside its list and the bar rows (each with what a screen reader hears), the colour swatches, and first
//! open's two step screens (choice cards, then a tick list with Write your own).

use std::sync::Mutex;

use plenty_ui::chart;
use plenty_ui::setup::{self, TickList};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{BarRowData, DonutSlice, PlentyTheme, SampleWindow, TickRowData};

static TICKS: Mutex<Option<(TickList, u32)>> = Mutex::new(None);
static MONTH: Mutex<i32> = Mutex::new(0);

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn dark(w: &SampleWindow) -> bool {
    let c = w.global::<PlentyTheme>().get_card();
    let rgb = (u32::from(c.red()) << 16) | (u32::from(c.green()) << 8) | u32::from(c.blue());
    plenty_ui::theme::luminance(rgb) < 0.5
}

fn colour(c: u32) -> slint::Color {
    slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}

fn show_ticks(w: &SampleWindow) {
    let g = TICKS.lock().ok();
    let Some((list, _)) = g.as_ref().and_then(|g| g.as_ref()) else {
        return;
    };
    let rows: Vec<TickRowData> = list
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| TickRowData {
            title: r.title.clone().into(),
            line: r.line.clone().into(),
            ticked: r.ticked,
            own: r.own,
            remove_spoken: list.remove_spoken(i).into(),
        })
        .collect();
    w.set_bg_ticks(ModelRc::new(VecModel::from(rows)));
}

fn with_ticks(w: &SampleWindow, f: impl FnOnce(&mut TickList, &mut u32) -> Result<(), String>) {
    let problem = match TICKS.lock() {
        Ok(mut g) => match g.as_mut() {
            Some((l, n)) => f(l, n).err().unwrap_or_default(),
            None => String::new(),
        },
        Err(_) => String::new(),
    };
    w.set_bg_problem(problem.into());
    show_ticks(w);
}

/// Opens the Budget pieces screen.
pub fn open(w: &SampleWindow) {
    let d = dark(w);
    // Where it went: made-up spending
    let cats: [(&str, i64); 6] = [
        ("Groceries", 41200),
        ("Fuel", 21300),
        ("Bills", 18000),
        ("Pets", 14900),
        ("Eating out", 9700),
        ("Other", 17500),
    ];
    let values: Vec<i64> = cats.iter().map(|c| c.1).collect();
    let paths = chart::donut(&values);
    let total: i64 = values.iter().sum();
    let pct: Vec<i64> = values.iter().map(|v| v * 100 / total.max(1)).collect();
    let dollars = |c: i64| format!("${}", c / 100);
    let slices: Vec<DonutSlice> = cats
        .iter()
        .enumerate()
        .map(|(i, (name, c))| DonutSlice {
            path: paths.get(i).cloned().unwrap_or_default().into(),
            colour: colour(chart::colour(d, i)),
            name: (*name).into(),
            value: format!("{} · {}%", dollars(*c), pct.get(i).copied().unwrap_or(0)).into(),
        })
        .collect();
    let said: Vec<(String, String, i64)> = cats
        .iter()
        .enumerate()
        .map(|(i, (n, c))| (n.to_string(), dollars(*c), pct.get(i).copied().unwrap_or(0)))
        .collect();
    let said_refs: Vec<(&str, &str, i64)> = said
        .iter()
        .map(|(a, b, c)| (a.as_str(), b.as_str(), *c))
        .collect();
    w.set_bg_slices(ModelRc::new(VecModel::from(slices)));
    w.set_bg_centre(dollars(total).into());
    w.set_bg_spoken(chart::donut_spoken(&format!("Out {}.", dollars(total)), &said_refs).into());
    let accounts = [("Spending", 72200, 59), ("Bills", 41000, 33)];
    let bars: Vec<BarRowData> = accounts
        .iter()
        .enumerate()
        .map(|(i, (n, c, p))| BarRowData {
            name: (*n).into(),
            value: format!("{} · {p}%", dollars(*c)).into(),
            colour: colour(chart::colour(d, i)),
            fraction: chart::bar_fraction(*c, 72200),
            spoken: chart::bar_spoken(n, &dollars(*c), *p).into(),
        })
        .collect();
    w.set_bg_bars(ModelRc::new(VecModel::from(bars)));
    w.set_bg_used(0.59);
    w.set_bg_used_spoken("59 percent of the spending plan used".into());
    let swatches = [
        0x6E1F33, 0x3F5BA9, 0x2E7D5B, 0xD2566B, 0x8A6D3B, 0x5E8C9A, 0x7A5CA8, 0xB5651D,
    ];
    w.set_bg_swatches(ModelRc::new(VecModel::from(
        swatches.iter().map(|c| colour(*c)).collect::<Vec<_>>(),
    )));
    let spoken_for = move |chosen: usize| {
        strings(
            (0..swatches.len())
                .map(|i| setup::swatch_spoken(i, swatches.len(), i == chosen))
                .collect(),
        )
    };
    w.set_bg_swatch(3);
    w.set_bg_swatch_spoken(spoken_for(3));
    w.set_bg_step1(setup::step_label(1, 2).into());
    w.set_bg_step2(setup::step_label(2, 2).into());
    w.set_bg_message(Default::default());
    if let Ok(mut g) = TICKS.lock() {
        *g = Some((
            TickList::new(vec![
                ("a_bills", "Bills", "", true),
                (
                    "a_spending",
                    "Spending",
                    "Counts towards Left to spend",
                    true,
                ),
                ("a_savings", "Savings", "Saving account", true),
                ("a_investments", "Investments", "Saving account", false),
            ]),
            0,
        ));
    }
    if let Ok(mut m) = MONTH.lock() {
        *m = 11;
    }
    w.set_bg_period("December 2026".into());
    show_ticks(w);
    w.set_screen(20);

    let weak = w.as_weak();
    w.on_bg_step(move |by| {
        let Some(w) = weak.upgrade() else { return };
        if let Ok(mut m) = MONTH.lock() {
            *m += by;
            let year = 2026 + m.div_euclid(12);
            let name = MONTHS.get(m.rem_euclid(12) as usize).copied().unwrap_or("");
            w.set_bg_period(format!("{name} {year}").into());
        }
    });
    let weak = w.as_weak();
    w.on_bg_chip_chosen(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_bg_message(format!("Chip {} chosen", i + 1).into());
        }
    });
    let weak = w.as_weak();
    w.on_bg_swatch_picked(move |i| {
        if let Some(w) = weak.upgrade() {
            w.set_bg_swatch_spoken(spoken_for(i.max(0) as usize));
        }
    });
    let weak = w.as_weak();
    w.on_bg_toggled(move |i| {
        if let Some(w) = weak.upgrade() {
            with_ticks(&w, |l, _| {
                l.toggle(i.max(0) as usize);
                Ok(())
            });
        }
    });
    let weak = w.as_weak();
    w.on_bg_removed(move |i| {
        if let Some(w) = weak.upgrade() {
            with_ticks(&w, |l, _| {
                l.remove(i.max(0) as usize);
                Ok(())
            });
        }
    });
    let weak = w.as_weak();
    w.on_bg_added(move |text| {
        let Some(w) = weak.upgrade() else { return };
        let mut ok = false;
        with_ticks(&w, |l, n| {
            *n += 1;
            let r = l.add(&format!("a_own{n}"), &text, "Your own");
            ok = r.is_ok();
            r
        });
        if ok {
            w.set_bg_own(Default::default());
        }
    });
    let weak = w.as_weak();
    w.on_bg_done(move || {
        let Some(w) = weak.upgrade() else { return };
        let done = TICKS.lock().ok().and_then(|g| {
            g.as_ref().map(|(l, _)| {
                l.done("Tick at least one account.").map(|t| {
                    t.iter()
                        .map(|r| r.title.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
            })
        });
        match done {
            Some(Ok(names)) => {
                w.set_bg_ticks_problem(Default::default());
                w.set_bg_message(format!("Accounts: {names}").into());
                w.set_screen(20);
            }
            Some(Err(e)) => w.set_bg_ticks_problem(e.into()),
            None => {}
        }
    });
}
