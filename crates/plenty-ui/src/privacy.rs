//! The privacy round's rows in Settings › Privacy and security (docs/PRIVACY-ROUND.md). Each row shows only when the
//! app turns its piece on ([`Pieces`], in `shared::Ctx::privacy`): "a camera app doesn't need a URL cleaner" (Declan's
//! answer P1). The switches' keys and starting values are `plenty_privacy::switches`' (P4); [`crate::shared::Shared`]
//! keeps their values.
//!
//! ```
//! use plenty_ui::privacy::{Pieces, Privacy};
//! use plenty_ui::shared::Shared;
//! let none = Privacy::default();
//! assert!(plenty_ui::privacy::sections(&none, &Shared::default()).is_empty());
//! let weather = Privacy { pieces: Pieces { rough_location: true, offline: true, ..Pieces::default() }, ..Privacy::default() };
//! let s = plenty_ui::privacy::sections(&weather, &Shared::default());
//! assert_eq!(s.iter().map(|s| s.rows.len()).sum::<usize>(), 2);
//! ```

use crate::settings::{Page, Row, Section, Value};
use crate::shared::Shared;
use crate::words::{fill, word};

/// The page What this app sent opens.
pub const SENT_PAGE: &str = "privacy_sent";
/// The action id of What this app sent's Clear this list.
pub const CLEAR_SENT: &str = "privacy_clear_sent";

/// Which pieces the app turns on (all off to start; each app picks its own, as the plan's table says).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pieces {
    /// Share privately (apps that share files or pictures).
    pub share_privately: bool,
    /// Plain file names when sharing.
    pub plain_names: bool,
    /// Rough location for outside services (Weather, Refuel).
    pub rough_location: bool,
    /// Clipboard clear (Wallet, Code Scanner, Notes).
    pub clipboard: bool,
    /// Private notifications (Talk, Find, Health, Little Joey, Calendar).
    pub private_notifications: bool,
    /// Lock exports and backups (apps with Export).
    pub lock_exports: bool,
    /// Offline mode (every app that goes online).
    pub offline: bool,
    /// A proxy or Tor (apps with outside services).
    pub proxy: bool,
    /// Keep for (apps where things pile up).
    pub keep_for: bool,
    /// What this app sent (apps with outside services).
    pub sent: bool,
}

/// One outside address in What this app sent (from `plenty_privacy::sent::SentLog::summary`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentLine {
    /// The host.
    pub host: String,
    /// Times this month.
    pub times: u32,
    /// The last time (ms since 1970).
    pub last: i64,
}

/// What the Privacy and security page and About need about the privacy round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Privacy {
    /// The pieces this app turns on.
    pub pieces: Pieces,
    /// Is this app genuine? (from `plenty_privacy::genuine::verdict`): Some(true) yes, Some(false) not Plenty
    /// Software's own build, None when the app hasn't asked (no row).
    pub genuine: Option<bool>,
    /// What this app sent, the most recent first.
    pub sent: Vec<SentLine>,
    /// Now (ms since 1970) and the phone's offset from UTC (ms), for the days in What this app sent.
    pub now: (i64, i64),
}

fn w(k: &str) -> String {
    word(k).to_string()
}

fn toggle(title: &str, info: &str, key: &'static str, on: bool) -> Row {
    Row::Toggle {
        title: w(title),
        info: Some(w(info)),
        key,
        on,
        summary: None,
    }
}

fn choice(
    title: &str,
    info: &str,
    key: &'static str,
    options: Vec<(Value, String)>,
    chosen: Value,
) -> Row {
    Row::Choice {
        title: w(title),
        info: Some(w(info)),
        key,
        options,
        chosen,
    }
}

fn nearest(options: &[i64], v: i64) -> i64 {
    options
        .iter()
        .copied()
        .min_by_key(|o| (o - v).abs())
        .unwrap_or(0)
}

/// The privacy round's sections for Privacy and security (empty when the app turns none on): Sharing, Going
/// online's extra rows, and Keeping things.
pub fn sections(p: &Privacy, s: &Shared) -> Vec<Section> {
    let k = &p.pieces;
    let mut out = Vec::new();

    let mut sharing = Vec::new();
    if k.share_privately {
        sharing.push(toggle(
            "plenty_core_priv_share_privately",
            "plenty_core_priv_share_privately_info",
            "plenty_share_privately",
            s.share_privately,
        ));
    }
    if k.plain_names {
        sharing.push(toggle(
            "plenty_core_priv_plain_names",
            "plenty_core_priv_plain_names_info",
            "plenty_plain_names",
            s.plain_names,
        ));
    }
    if k.lock_exports {
        sharing.push(toggle(
            "plenty_core_priv_lock_exports",
            "plenty_core_priv_lock_exports_info",
            "plenty_lock_exports",
            s.lock_exports,
        ));
    }
    if !sharing.is_empty() {
        out.push(Section {
            label: Some(w("plenty_core_priv_sharing")),
            rows: sharing,
        });
    }

    let mut online = Vec::new();
    if k.offline {
        online.push(toggle(
            "plenty_core_priv_offline",
            "plenty_core_priv_offline_info",
            "plenty_offline",
            s.offline,
        ));
    }
    if k.proxy {
        let mut options = vec![
            (Value::Text(String::new()), w("plenty_core_priv_proxy_off")),
            (
                Value::Text("orbot".into()),
                w("plenty_core_priv_proxy_orbot"),
            ),
        ];
        if !s.proxy.is_empty() && !s.proxy.eq_ignore_ascii_case("orbot") {
            options.push((Value::Text(s.proxy.clone()), s.proxy.clone()));
        }
        let chosen = if s.proxy.eq_ignore_ascii_case("orbot") {
            "orbot".to_string()
        } else {
            s.proxy.clone()
        };
        online.push(choice(
            "plenty_core_priv_proxy",
            "plenty_core_priv_proxy_info",
            "plenty_proxy",
            options,
            Value::Text(chosen),
        ));
    }
    if k.rough_location {
        online.push(toggle(
            "plenty_core_priv_rough",
            "plenty_core_priv_rough_info",
            "plenty_rough_location",
            s.rough_location,
        ));
    }
    if k.sent {
        online.push(Row::Page {
            title: w("plenty_core_priv_sent"),
            icon: "globe",
            page: SENT_PAGE.into(),
            summary: Some(match p.sent.len() {
                0 => w("plenty_core_priv_sent_none_short"),
                1 => w("plenty_core_priv_sent_one"),
                n => fill("plenty_core_priv_sent_many", &[&n.to_string()]),
            }),
        });
    }
    if !online.is_empty() {
        out.push(Section {
            label: Some(w("plenty_core_priv_online")),
            rows: online,
        });
    }

    let mut keeping = Vec::new();
    if k.private_notifications {
        keeping.push(toggle(
            "plenty_core_priv_notifications",
            "plenty_core_priv_notifications_info",
            "plenty_private_notifications",
            s.private_notifications,
        ));
    }
    if k.clipboard {
        let opts: [(i64, &str); 5] = [
            (0, "plenty_core_priv_never"),
            (30_000, "plenty_core_priv_30_sec"),
            (60_000, "plenty_core_priv_1_min"),
            (120_000, "plenty_core_priv_2_min"),
            (300_000, "plenty_core_priv_5_min"),
        ];
        let values: Vec<i64> = opts.iter().map(|(v, _)| *v).collect();
        keeping.push(choice(
            "plenty_core_priv_clipboard",
            "plenty_core_priv_clipboard_info",
            "plenty_clipboard_clear_ms",
            opts.iter().map(|(v, t)| (Value::Int(*v), w(t))).collect(),
            Value::Int(nearest(&values, s.clipboard_clear_ms)),
        ));
    }
    if k.keep_for {
        let opts: [(i64, &str); 5] = [
            (0, "plenty_core_priv_keep_all"),
            (7, "plenty_core_priv_keep_week"),
            (30, "plenty_core_priv_keep_month"),
            (90, "plenty_core_priv_keep_3_months"),
            (365, "plenty_core_priv_keep_year"),
        ];
        let values: Vec<i64> = opts.iter().map(|(v, _)| *v).collect();
        keeping.push(choice(
            "plenty_core_priv_keep_for",
            "plenty_core_priv_keep_for_info",
            "plenty_keep_for_days",
            opts.iter().map(|(v, t)| (Value::Int(*v), w(t))).collect(),
            Value::Int(nearest(&values, s.keep_for_days)),
        ));
    }
    if !keeping.is_empty() {
        out.push(Section {
            label: Some(w("plenty_core_priv_keeping")),
            rows: keeping,
        });
    }
    out
}

/// What this app sent: every outside address this month, how often and when; nothing personal. Clear this list
/// comes back to the app as [`CLEAR_SENT`].
pub fn sent_page(p: &Privacy) -> Page {
    let (now, offset) = p.now;
    let mut rows: Vec<Row> = vec![Row::Note {
        text: w("plenty_core_priv_sent_intro"),
    }];
    if p.sent.is_empty() {
        rows.push(Row::Note {
            text: w("plenty_core_priv_sent_none"),
        });
    }
    let list: Vec<Row> = p
        .sent
        .iter()
        .map(|l| Row::Fixed {
            title: l.host.clone(),
            info: None,
            value: if l.times == 1 {
                fill(
                    "plenty_core_priv_sent_once",
                    &[&crate::when::day(l.last, now, offset)],
                )
            } else {
                fill(
                    "plenty_core_priv_sent_times",
                    &[&l.times.to_string(), &crate::when::day(l.last, now, offset)],
                )
            },
        })
        .collect();
    let mut sections = vec![Section { label: None, rows }];
    if !list.is_empty() {
        sections.push(Section {
            label: Some(w("plenty_core_priv_sent_addresses")),
            rows: list,
        });
        sections.push(Section {
            label: None,
            rows: vec![Row::Action {
                title: w("plenty_core_priv_sent_clear"),
                info: None,
                id: CLEAR_SENT,
                value: None,
                danger: true,
                icon: None,
            }],
        });
    }
    Page {
        id: SENT_PAGE.into(),
        title: w("plenty_core_priv_sent"),
        description: w("plenty_core_priv_sent_desc"),
        sections,
    }
}

/// About's Is this app genuine? row, when the app asked.
pub fn genuine_row(p: &Privacy) -> Option<Row> {
    let yes = p.genuine?;
    Some(Row::Fixed {
        title: w("plenty_core_priv_genuine"),
        info: Some(w(if yes {
            "plenty_core_priv_genuine_yes_info"
        } else {
            "plenty_core_priv_genuine_no_info"
        })),
        value: w(if yes {
            "plenty_core_priv_genuine_yes"
        } else {
            "plenty_core_priv_genuine_no"
        }),
    })
}

/// Your data with the export lock (Plenty Core 0.33.0): in an app that turns on Lock exports and backups
/// ([`Pieces::lock_exports`]), the same switch shows under Choose what to export too, where it's needed. When it's on,
/// the app asks for a password (Plenty Core's `PasswordFields`) and locks the export in the open age format
/// (`plenty_shell::privacy_round::lock_file`), which the free age tools open on any computer.
///
/// ```
/// use plenty_ui::privacy::{with_export_lock, Pieces, Privacy};
/// let page = plenty_ui::settings::your_data(vec![]);
/// let before = page.sections[1].rows.len();
/// let p = Privacy { pieces: Pieces { lock_exports: true, ..Pieces::default() }, ..Privacy::default() };
/// assert_eq!(with_export_lock(page.clone(), &p, true).sections[1].rows.len(), before + 1);
/// assert_eq!(with_export_lock(page, &Privacy::default(), true).sections[1].rows.len(), before);
/// ```
pub fn with_export_lock(mut page: Page, p: &Privacy, on: bool) -> Page {
    if !p.pieces.lock_exports {
        return page;
    }
    let export = w("plenty_data_export_label");
    if let Some(sec) = page
        .sections
        .iter_mut()
        .find(|s| s.label.as_deref() == Some(export.as_str()))
    {
        sec.rows.push(toggle(
            "plenty_core_priv_lock_exports",
            "plenty_core_priv_lock_exports_info",
            "plenty_lock_exports",
            on,
        ));
    }
    page
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn all() -> Pieces {
        Pieces {
            share_privately: true,
            plain_names: true,
            rough_location: true,
            clipboard: true,
            private_notifications: true,
            lock_exports: true,
            offline: true,
            proxy: true,
            keep_for: true,
            sent: true,
        }
    }

    #[test]
    fn every_row_has_its_words_and_declans_starting_values() {
        let p = Privacy {
            pieces: all(),
            ..Privacy::default()
        };
        let s = sections(&p, &Shared::default());
        let rows: Vec<&Row> = s.iter().flat_map(|s| s.rows.iter()).collect();
        assert_eq!(rows.len(), 10);
        for r in &rows {
            assert!(!r.title().starts_with("plenty_core_priv"), "{}", r.title());
            if let Some(i) = r.info() {
                assert!(!i.starts_with("plenty_core_priv"), "{i}");
            }
        }
        for sec in &s {
            assert!(!sec
                .label
                .as_deref()
                .unwrap_or("")
                .starts_with("plenty_core"));
        }
        let on = |key: &str| {
            rows.iter().find_map(|r| match r {
                Row::Toggle { key: k, on, .. } if *k == key => Some(*on),
                _ => None,
            })
        };
        assert_eq!(on("plenty_share_privately"), Some(true));
        assert_eq!(on("plenty_plain_names"), Some(true));
        assert_eq!(on("plenty_rough_location"), Some(true));
        assert_eq!(on("plenty_private_notifications"), Some(false));
        assert_eq!(on("plenty_lock_exports"), Some(false));
        assert_eq!(on("plenty_offline"), Some(false));
        let chosen = |key: &str| {
            rows.iter().find_map(|r| match r {
                Row::Choice { key: k, chosen, .. } if *k == key => Some(chosen.clone()),
                _ => None,
            })
        };
        assert_eq!(
            chosen("plenty_clipboard_clear_ms"),
            Some(Value::Int(60_000))
        );
        assert_eq!(chosen("plenty_keep_for_days"), Some(Value::Int(0)));
        assert_eq!(chosen("plenty_proxy"), Some(Value::Text(String::new())));
    }

    #[test]
    fn a_typed_proxy_is_offered_as_it_is() {
        let mut s = Shared::default();
        assert!(s.set(
            "plenty_proxy",
            &Value::Text("socks5://10.0.0.2:1080".into())
        ));
        let p = Privacy {
            pieces: Pieces {
                proxy: true,
                ..Pieces::default()
            },
            ..Privacy::default()
        };
        match &sections(&p, &s)[0].rows[0] {
            Row::Choice {
                options, chosen, ..
            } => {
                assert_eq!(options.len(), 3);
                assert_eq!(chosen, &Value::Text("socks5://10.0.0.2:1080".into()));
            }
            r => panic!("{r:?}"),
        }
    }

    #[test]
    fn what_this_app_sent() {
        let day = 86_400_000;
        let p = Privacy {
            sent: vec![
                SentLine {
                    host: "api.open-meteo.com".into(),
                    times: 12,
                    last: 20 * day,
                },
                SentLine {
                    host: "tile.openstreetmap.org".into(),
                    times: 1,
                    last: 19 * day,
                },
            ],
            now: (20 * day + 1000, 0),
            ..Privacy::default()
        };
        let page = sent_page(&p);
        assert!(!page.title.starts_with("plenty_core"));
        let list = &page.sections[1].rows;
        assert_eq!(list[0].title(), "api.open-meteo.com");
        match &list[0] {
            Row::Fixed { value, .. } => assert!(value.starts_with("12 ")),
            r => panic!("{r:?}"),
        }
        assert_eq!(
            page.sections[2].rows[0].title(),
            word("plenty_core_priv_sent_clear")
        );
        let empty = sent_page(&Privacy::default());
        assert_eq!(empty.sections.len(), 1);
    }

    #[test]
    fn genuine_shows_only_when_asked() {
        assert_eq!(genuine_row(&Privacy::default()), None);
        let yes = genuine_row(&Privacy {
            genuine: Some(true),
            ..Privacy::default()
        })
        .unwrap();
        assert_eq!(yes.title(), word("plenty_core_priv_genuine"));
    }
}
