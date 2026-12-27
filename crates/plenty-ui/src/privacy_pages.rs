//! Plenty Connect's privacy pages, opened from every app's Privacy and security once it's joined (Plenty Core 0.35.0,
//! bundle 3: F1 to F10; design pages 25 to 28): the roles in plain words (F1), Who can see my things (F2), Who saw
//! what (F3), Safety reset (F4), Keep for… (F5), a child's limits (F6), Emergency access, nobody by default (F7),
//! Download everything (F8), Sharing asks first (F9: built, dormant until Plenty 1.0, shown greyed with the reason)
//! and the plain-words data map (F10, every place on a rounded-square icon tile).
//!
//! Each page is a Settings page made from what the app fetched with `plenty_sync::privacy` on a background thread:
//! the app answers these page ids in Settings' `own` pages, and the rows' action ids below.
//!
//! ```
//! use plenty_ui::privacy_pages::{connect_section, consent_page, ids};
//! let s = connect_section(true);
//! assert!(s.rows.iter().any(|r| matches!(r, plenty_ui::settings::Row::Page { page, .. } if page == ids::WHO_SAW)));
//! assert_eq!(consent_page().id, ids::CONSENT);
//! assert!(!plenty_ui::privacy_pages::consent_asks(), "dormant until Plenty 1.0");
//! ```

use plenty_sync::privacy::{Emergency, Named, Reset, Role, SeenList};

use crate::format::count;
use crate::settings::{Page, Row, Section, Value};
use crate::words::{fill, word};

/// The pages' ids.
pub mod ids {
    /// What your role can do (F1).
    pub const ROLE: &str = "plenty_privacy_role";
    /// An admin picks someone's role (F1).
    pub const ROLES: &str = "plenty_privacy_roles";
    /// Who can see my things (F2).
    pub const WHO_SEES: &str = "plenty_privacy_who_sees";
    /// Who saw what (F3).
    pub const WHO_SAW: &str = "plenty_privacy_who_saw";
    /// Safety reset (F4).
    pub const SAFETY: &str = "plenty_privacy_safety";
    /// Keep for… (F5).
    pub const KEEP: &str = "plenty_privacy_keep";
    /// A child's limits (F6).
    pub const CHILD: &str = "plenty_privacy_child";
    /// Emergency access (F7).
    pub const EMERGENCY: &str = "plenty_privacy_emergency";
    /// One person named for emergency access (F7).
    pub const EMERGENCY_PERSON: &str = "plenty_privacy_emergency_person";
    /// Sharing asks first (F9).
    pub const CONSENT: &str = "plenty_privacy_consent";
    /// Where my data lives (F10).
    pub const MAP: &str = "plenty_privacy_map";
    /// One kind on the data map (F10).
    pub const MAP_KIND: &str = "plenty_privacy_map_kind";
}

/// The rows' action ids, for the app to answer.
pub mod actions {
    /// Download everything (F8): Core's download of the person's own things.
    pub const DOWNLOAD_ALL: &str = "plenty_privacy_download_all";
    /// Download one kind, from the data map (F8, F10).
    pub const DOWNLOAD_KIND: &str = "plenty_privacy_download_kind";
    /// Opens a shared thing's sharing (F2).
    pub const OPEN_SHARING: &str = "plenty_privacy_open_sharing";
    /// Ask an admin why they downloaded your data (F3): a request in the Plenty Connect app.
    pub const ASK_WHY: &str = "plenty_privacy_ask_why";
    /// Reset now (F4): asks with [`super::reset_confirm`], then `plenty_sync::privacy::safety_reset`.
    pub const RESET: &str = "plenty_privacy_reset";
    /// Leave and take my things (F4, PRIV-02): Plenty Connect's Leave this server.
    pub const LEAVE: &str = "plenty_privacy_leave";
    /// Add a person for emergency access (F7).
    pub const EMERGENCY_ADD: &str = "plenty_privacy_emergency_add";
    /// Say no to an ask for emergency access (F7).
    pub const EMERGENCY_REFUSE: &str = "plenty_privacy_emergency_refuse";
    /// Ask for emergency access to someone who named you (F7).
    pub const EMERGENCY_ASK: &str = "plenty_privacy_emergency_ask";
    /// Take someone off emergency access (F7).
    pub const EMERGENCY_REMOVE: &str = "plenty_privacy_emergency_remove";
    /// A place on the data map (F10): says how it's protected there (the row's value), as a message.
    pub const MAP_PLACE: &str = "plenty_privacy_map_place";
    /// Choose which apps a child has (F6).
    pub const CHILD_APPS: &str = "plenty_privacy_child_apps";
}

/// The settings keys of the pages' own switches and choices.
pub mod keys {
    /// Safety reset: stop all my sharing (on).
    pub const RESET_SHARING: &str = "plenty_privacy_reset_sharing";
    /// Safety reset: sign out my other phones (on).
    pub const RESET_PHONES: &str = "plenty_privacy_reset_phones";
    /// An admin's pick of someone's role.
    pub const ROLE: &str = "plenty_privacy_role_pick";
    /// A child's calls and texts: from everyone, contacts only, or family only.
    pub const CHILD_REACH: &str = "plenty_privacy_child_reach";
    /// A child's unknown numbers blocked (on for a child).
    pub const CHILD_BLOCK_UNKNOWN: &str = "plenty_privacy_child_block_unknown";
    /// A child's quiet hours (on; family can always call).
    pub const CHILD_QUIET: &str = "plenty_privacy_child_quiet";
    /// The wait before an emergency contact gets access, in days.
    pub const EMERGENCY_WAIT: &str = "plenty_privacy_emergency_wait";
}

/// Whether Sharing asks first (F9) asks yet: built and tested, switched on with Plenty 1.0 (Declan, 26 Dec).
pub const CONSENT_ON: bool = false;

/// Whether anything new being shared asks first now ([`CONSENT_ON`]).
pub fn consent_asks() -> bool {
    CONSENT_ON
}

fn w(k: &str) -> String {
    word(k).to_string()
}

fn page(id: &str, title: &str, description: &str, sections: Vec<Section>) -> Page {
    Page {
        id: id.into(),
        title: w(title),
        description: w(description),
        sections,
    }
}

fn section(label: Option<&str>, rows: Vec<Row>) -> Section {
    Section {
        label: label.map(w),
        rows,
    }
}

fn note(text: String) -> Row {
    Row::Note { text }
}

fn fixed(title: String, value: String) -> Row {
    Row::Fixed {
        title,
        info: None,
        value,
    }
}

fn action(title: String, id: &'static str, value: Option<String>, danger: bool) -> Row {
    Row::Action {
        title,
        info: None,
        id,
        value,
        danger,
        icon: None,
    }
}

fn opens(title: &str, icon: &'static str, page: &str) -> Row {
    Row::Page {
        title: w(title),
        icon,
        page: page.into(),
        summary: None,
    }
}

/// A role's name ("Teen").
pub fn role_name(r: Role) -> String {
    w(match r {
        Role::Admin => "plenty_core_role_admin",
        Role::Adult => "plenty_core_role_adult",
        Role::Teen => "plenty_core_role_teen",
        Role::Child => "plenty_core_role_child",
        Role::Guest => "plenty_core_role_guest",
        Role::Carer => "plenty_core_role_carer",
    })
}

/// A role's one plain line ("Every app. Sharing to people outside home needs an adult's OK.").
pub fn role_line(r: Role) -> String {
    w(match r {
        Role::Admin => "plenty_core_role_admin_line",
        Role::Adult => "plenty_core_role_adult_line",
        Role::Teen => "plenty_core_role_teen_line",
        Role::Child => "plenty_core_role_child_line",
        Role::Guest => "plenty_core_role_guest_line",
        Role::Carer => "plenty_core_role_carer_line",
    })
}

/// What a role can do, needs the admin's OK for, and can't (word keys), in that order.
fn role_rules(r: Role) -> (Vec<&'static str>, Vec<&'static str>, Vec<&'static str>) {
    match r {
        Role::Admin => (
            vec![
                "plenty_core_can_every_app",
                "plenty_core_can_add_people",
                "plenty_core_can_download_anyone",
            ],
            vec![],
            vec!["plenty_core_cant_unseen_download"],
        ),
        Role::Adult => (
            vec![
                "plenty_core_can_every_app",
                "plenty_core_can_share_home",
                "plenty_core_can_share_outside",
                "plenty_core_can_download_own",
            ],
            vec![],
            vec!["plenty_core_cant_see_others"],
        ),
        Role::Teen => (
            vec![
                "plenty_core_can_every_app",
                "plenty_core_can_share_home",
                "plenty_core_can_download_own",
            ],
            vec![
                "plenty_core_can_share_outside",
                "plenty_core_can_delete_shared",
            ],
            vec![
                "plenty_core_cant_see_others",
                "plenty_core_cant_change_rules",
            ],
        ),
        Role::Child => (
            vec!["plenty_core_can_picked_apps", "plenty_core_can_call_family"],
            vec![
                "plenty_core_can_share_outside",
                "plenty_core_can_delete_shared",
            ],
            vec![
                "plenty_core_cant_see_others",
                "plenty_core_cant_change_rules",
            ],
        ),
        Role::Guest => (
            vec!["plenty_core_can_shared_only"],
            vec![],
            vec!["plenty_core_cant_see_others", "plenty_core_cant_after_end"],
        ),
        Role::Carer => (
            vec![
                "plenty_core_can_every_app",
                "plenty_core_can_help_one",
                "plenty_core_can_download_own",
            ],
            vec![],
            vec!["plenty_core_cant_see_others"],
        ),
    }
}

/// What a role can do (F1), for the person named: Can, Needs the admin's OK, Can't, in plain words. Requests go
/// to the admin in the Plenty Connect app (and by email when Connect's email is on), never to other apps.
pub fn role_page(person: &str, r: Role) -> Page {
    let (can, ok, cant) = role_rules(r);
    let rows =
        |keys: Vec<&'static str>| -> Vec<Row> { keys.into_iter().map(|k| note(w(k))).collect() };
    let mut sections = vec![Section {
        label: None,
        rows: vec![fixed(person.to_string(), role_name(r))],
    }];
    sections.push(section(Some("plenty_core_role_can"), rows(can)));
    if !ok.is_empty() {
        let mut asks = rows(ok);
        asks.push(note(w("plenty_core_role_requests")));
        sections.push(section(Some("plenty_core_role_needs_ok"), asks));
    }
    sections.push(section(Some("plenty_core_role_cant"), rows(cant)));
    let name = role_name(r);
    let what = if name.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "plenty_core_role_what_an"
    } else {
        "plenty_core_role_what"
    };
    Page {
        id: ids::ROLE.into(),
        title: fill(what, &[&name]),
        description: role_line(r),
        sections,
    }
}

/// An admin picks someone's role (F1): the six presets, each with its line, Adult by default.
pub fn roles_page(person: &str, chosen: Role) -> Page {
    roles_page_for(person, chosen, false)
}

/// The admin's role picker, with Guest offered only when the server has guests (`guests`: its hello lists the
/// `guests` feature; Plenty Connect 0.36.2). Until then Guest and its note are hidden, unless it's the role already
/// chosen.
pub fn roles_page_for(person: &str, chosen: Role, guests: bool) -> Page {
    let options = Role::ALL
        .into_iter()
        .filter(|r| guests || *r != Role::Guest || *r == chosen)
        .map(|r| {
            (
                Value::Text(r.id().into()),
                format!("{}. {}", role_name(r), role_line(r)),
            )
        })
        .collect();
    let mut rows = vec![Row::Choice {
        title: w("plenty_core_role"),
        info: Some(w("plenty_core_role_info")),
        key: keys::ROLE,
        options,
        chosen: Value::Text(chosen.id().into()),
    }];
    if guests {
        rows.push(note(w("plenty_core_roles_guest_note")));
    }
    Page {
        id: ids::ROLES.into(),
        title: person.to_string(),
        description: w("plenty_core_roles_desc"),
        sections: vec![section(None, rows)],
    }
}

/// Privacy and security's Plenty Connect card (shown once joined): every privacy page, Download everything, and
/// Safety reset last.
pub fn connect_section(joined: bool) -> Section {
    if !joined {
        return Section {
            label: Some(w("plenty_core_privacy_connect")),
            rows: vec![note(w("plenty_core_privacy_connect_join"))],
        };
    }
    section(
        Some("plenty_core_privacy_connect"),
        vec![
            opens("plenty_core_role_yours", "person", ids::ROLE),
            opens("plenty_core_who_sees", "people", ids::WHO_SEES),
            opens("plenty_core_who_saw", "eye-log", ids::WHO_SAW),
            opens("plenty_core_keep_for", "history", ids::KEEP),
            opens("plenty_core_emergency", "sos", ids::EMERGENCY),
            opens("plenty_core_consent", "consent", ids::CONSENT),
            opens("plenty_core_data_map", "data", ids::MAP),
            Row::Action {
                title: w("plenty_core_download_all"),
                info: Some(w("plenty_core_download_all_info")),
                id: actions::DOWNLOAD_ALL,
                value: None,
                danger: false,
                icon: Some("download"),
            },
            opens("plenty_core_safety_reset", "shield", ids::SAFETY),
        ],
    )
}

/// One thing on Who can see my things: what it is, and who sees it ("Everyone at home · name and photo").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenBy {
    /// "My card", "\"Family\" calendar".
    pub what: String,
    /// "Everyone at home", "Anyone with the link", "Only you · 2,512".
    pub who: String,
}

/// Who can see my things (F2): what's shared and with whom, what's only yours, and what admins can do. Each shared
/// row opens its sharing.
pub fn who_sees_page(shared: &[SeenBy], only_me: &[SeenBy], admins: &[String]) -> Page {
    let mut sections = Vec::new();
    if !shared.is_empty() {
        sections.push(section(
            Some("plenty_core_who_sees_shared"),
            shared
                .iter()
                .map(|s| {
                    action(
                        s.what.clone(),
                        actions::OPEN_SHARING,
                        Some(s.who.clone()),
                        false,
                    )
                })
                .collect(),
        ));
    }
    let mine: Vec<Row> = if only_me.is_empty() {
        vec![note(w("plenty_core_who_sees_all_yours"))]
    } else {
        only_me
            .iter()
            .map(|s| fixed(s.what.clone(), s.who.clone()))
            .collect()
    };
    sections.push(section(Some("plenty_core_who_sees_only_me"), mine));
    if !admins.is_empty() {
        let names = crate::days::and_list(admins);
        sections.push(section(
            Some("plenty_core_who_sees_admins"),
            vec![note(fill("plenty_core_who_sees_admins_can", &[&names]))],
        ));
    }
    page(
        ids::WHO_SEES,
        "plenty_core_who_sees",
        "plenty_core_who_sees_desc",
        sections,
    )
}

/// One line of Who saw what: "Riley downloaded your contacts" (or everyone's things, or everything).
pub fn seen_line(s: &plenty_sync::privacy::Seen) -> String {
    let who = s
        .by_name
        .clone()
        .unwrap_or_else(|| w("plenty_core_who_saw_someone"));
    if s.kind == "all" {
        if s.everyone {
            fill("plenty_core_who_saw_everyones", &[&who])
        } else {
            fill("plenty_core_who_saw_everything", &[&who])
        }
    } else {
        fill("plenty_core_who_saw_kind", &[&who, &s.name.to_lowercase()])
    }
}

/// Who saw what (F3): the newest admin download as a notice at the top with Ask why, then every download grouped
/// by day, and what it can't see (PRIV-07: the server's own line). `now` and `offset` (the phone's from UTC, ms) for
/// the days; `h24` for the times.
pub fn who_saw_page(list: &SeenList, now: i64, offset: i64, h24: bool) -> Page {
    let mut sections = Vec::new();
    if let Some(top) = list.seen.first() {
        let when = format!(
            "{}, {}",
            crate::when::day(top.at, now, offset),
            crate::when::time(top.at, offset, h24)
        );
        let who = top
            .by_name
            .clone()
            .unwrap_or_else(|| w("plenty_core_who_saw_someone"));
        sections.push(Section {
            label: None,
            rows: vec![
                fixed(seen_line(top), when),
                note(w("plenty_core_who_saw_told")),
                action(
                    fill("plenty_core_who_saw_ask_why", &[&who]),
                    actions::ASK_WHY,
                    None,
                    false,
                ),
            ],
        });
    }
    let mut current: Option<(String, Vec<Row>)> = None;
    for s in &list.seen {
        let label = crate::when::label(&crate::when::group(s.at, now, offset));
        let row = fixed(seen_line(s), crate::when::time(s.at, offset, h24));
        let same = matches!(&current, Some((l, _)) if *l == label);
        if same {
            if let Some((_, rows)) = current.as_mut() {
                rows.push(row);
            }
        } else {
            if let Some((l, rows)) = current.take() {
                sections.push(Section {
                    label: Some(l),
                    rows,
                });
            }
            current = Some((label, vec![row]));
        }
    }
    if let Some((l, rows)) = current {
        sections.push(Section {
            label: Some(l),
            rows,
        });
    }
    if list.seen.is_empty() {
        sections.push(Section {
            label: None,
            rows: vec![note(fill(
                "plenty_core_who_saw_none",
                &[&list.days.to_string()],
            ))],
        });
    }
    let limit = if list.limit.is_empty() {
        w("plenty_core_who_saw_limit")
    } else {
        list.limit.clone()
    };
    sections.push(Section {
        label: None,
        rows: vec![note(limit)],
    });
    page(
        ids::WHO_SAW,
        "plenty_core_who_saw",
        "plenty_core_who_saw_desc",
        sections,
    )
}

/// Safety reset (F4): what it does, each part a switch, nothing deleted; what it can't do (PRIV-02: "This doesn't
/// stop an admin…") with Leave and take my things beside it; Reset now in red words.
pub fn safety_page(sharing: bool, phones: bool, limit: &str) -> Page {
    let limit = if limit.trim().is_empty() {
        w("plenty_core_safety_limit")
    } else {
        limit.to_string()
    };
    let toggle = |title: &str, key: &'static str, on: bool, summary: &str| Row::Toggle {
        title: w(title),
        info: None,
        key,
        on,
        summary: Some(w(summary)),
    };
    page(
        ids::SAFETY,
        "plenty_core_safety_reset",
        "plenty_core_safety_desc",
        vec![
            section(
                Some("plenty_core_safety_what"),
                vec![
                    toggle(
                        "plenty_core_safety_sharing",
                        keys::RESET_SHARING,
                        sharing,
                        "plenty_core_safety_sharing_line",
                    ),
                    toggle(
                        "plenty_core_safety_phones",
                        keys::RESET_PHONES,
                        phones,
                        "plenty_core_safety_phones_line",
                    ),
                    note(w("plenty_core_safety_nothing_deleted")),
                ],
            ),
            Section {
                label: None,
                rows: vec![
                    note(limit),
                    action(w("plenty_core_safety_leave"), actions::LEAVE, None, false),
                ],
            },
            Section {
                label: None,
                rows: vec![action(
                    w("plenty_core_safety_reset_now"),
                    actions::RESET,
                    None,
                    true,
                )],
            },
        ],
    )
}

/// Reset your sharing? with the numbers: "4 people lose access to 6 shared things now. 2 other phones are signed
/// out." (title, words, the red button's words).
pub fn reset_confirm(r: &Reset, sharing: bool, phones: bool) -> (String, String, String) {
    let n = |v: i64| u64::try_from(v.max(0)).unwrap_or(0);
    let mut words = Vec::new();
    if sharing {
        let key = if r.people == 1 {
            "plenty_core_safety_confirm_sharing_one"
        } else {
            "plenty_core_safety_confirm_sharing"
        };
        words.push(fill(
            key,
            &[
                &crate::format::plural(
                    n(r.people),
                    &w("plenty_core_person"),
                    &w("plenty_core_people"),
                ),
                &crate::format::plural(
                    n(r.things),
                    &w("plenty_core_shared_thing"),
                    &w("plenty_core_shared_things"),
                ),
            ],
        ));
    }
    if phones && r.phones == 1 {
        words.push(w("plenty_core_safety_confirm_phone_one"));
    } else if phones {
        words.push(fill(
            "plenty_core_safety_confirm_phones",
            &[&crate::format::plural(
                n(r.phones),
                &w("plenty_core_other_phone"),
                &w("plenty_core_other_phones"),
            )],
        ));
    }
    (
        w("plenty_core_safety_confirm_title"),
        words.join(" "),
        w("plenty_core_safety_confirm_yes"),
    )
}

/// One kind on Keep for…: its name, its setting's key, and the days it's kept (0: forever).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepKind {
    /// "Texts".
    pub title: String,
    /// The app's setting.
    pub key: &'static str,
    /// Days kept; 0 keeps it forever (every default).
    pub days: i64,
}

/// The lengths Keep for… offers, in days (0 forever).
pub const KEEP_CHOICES: [i64; 6] = [0, 30, 90, 180, 365, 730];

/// A length in words: "Forever", "30 days", "1 year".
pub fn keep_words(days: i64) -> String {
    match days {
        d if d <= 0 => w("plenty_core_keep_forever"),
        365 => w("plenty_core_keep_one_year"),
        d if d % 365 == 0 => fill("plenty_core_keep_years", &[&(d / 365).to_string()]),
        d => fill(
            "plenty_core_keep_days",
            &[&count(u64::try_from(d).unwrap_or(0))],
        ),
    }
}

/// Keep for… (F5): each kind with its own time; the defaults keep everything, and nothing is removed until the
/// person chooses.
pub fn keep_page(kinds: &[KeepKind]) -> Page {
    let rows = kinds
        .iter()
        .map(|k| {
            let mut options: Vec<(Value, String)> = KEEP_CHOICES
                .iter()
                .map(|d| (Value::Int(*d), keep_words(*d)))
                .collect();
            if !KEEP_CHOICES.contains(&k.days) {
                options.push((Value::Int(k.days), keep_words(k.days)));
            }
            Row::Choice {
                title: k.title.clone(),
                info: None,
                key: k.key,
                options,
                chosen: Value::Int(k.days.max(0)),
            }
        })
        .collect();
    page(
        ids::KEEP,
        "plenty_core_keep_for",
        "plenty_core_keep_desc",
        vec![
            Section { label: None, rows },
            section(None, vec![note(w("plenty_core_keep_note"))]),
        ],
    )
}

/// A child's limits as an admin set them (F6): limits that fit Plenty, not screen-time games. Family can always
/// call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildLimits {
    /// Calls and texts from: 0 everyone, 1 contacts only (the default for a child), 2 family only.
    pub reach: i64,
    /// Unknown numbers blocked (on by default for a child).
    pub block_unknown: bool,
    /// Which apps, in words ("7 of 18").
    pub apps: String,
    /// Quiet hours, on.
    pub quiet: bool,
    /// Quiet hours in words ("9 pm to 7 am").
    pub quiet_words: String,
}

impl Default for ChildLimits {
    fn default() -> Self {
        ChildLimits {
            reach: 1,
            block_unknown: true,
            apps: String::new(),
            quiet: false,
            quiet_words: String::new(),
        }
    }
}

/// A child's limits (F6), for the admin: who can reach them, which apps, deleting the family's things, quiet hours.
pub fn child_page(name: &str, l: &ChildLimits) -> Page {
    let mut time = vec![Row::Toggle {
        title: w("plenty_core_child_quiet"),
        info: None,
        key: keys::CHILD_QUIET,
        on: l.quiet,
        summary: Some(if l.quiet && !l.quiet_words.is_empty() {
            fill("plenty_core_child_quiet_on", &[&l.quiet_words])
        } else {
            w("plenty_core_child_quiet_line")
        }),
    }];
    time.push(note(w("plenty_core_child_family_calls")));
    Page {
        id: ids::CHILD.into(),
        title: fill("plenty_core_child_title", &[name]),
        description: w("plenty_core_child_desc"),
        sections: vec![
            section(
                Some("plenty_core_child_reach_label"),
                vec![
                    Row::Choice {
                        title: w("plenty_core_child_reach"),
                        info: None,
                        key: keys::CHILD_REACH,
                        options: vec![
                            (Value::Int(0), w("plenty_core_child_reach_everyone")),
                            (Value::Int(1), w("plenty_core_child_reach_contacts")),
                            (Value::Int(2), w("plenty_core_child_reach_family")),
                        ],
                        chosen: Value::Int(l.reach.clamp(0, 2)),
                    },
                    Row::Toggle {
                        title: w("plenty_core_child_block_unknown"),
                        info: None,
                        key: keys::CHILD_BLOCK_UNKNOWN,
                        on: l.block_unknown,
                        summary: Some(w("plenty_core_child_block_unknown_line")),
                    },
                ],
            ),
            section(
                Some("plenty_core_child_apps_label"),
                vec![
                    action(
                        w("plenty_core_child_apps"),
                        actions::CHILD_APPS,
                        (!l.apps.is_empty()).then(|| l.apps.clone()),
                        false,
                    ),
                    fixed(
                        w("plenty_core_child_delete"),
                        w("plenty_core_child_delete_value"),
                    ),
                ],
            ),
            section(Some("plenty_core_child_time_label"), time),
        ],
    }
}

/// "Can ask · gets everything after 3 days".
pub fn named_line(n: &Named) -> String {
    fill(
        "plenty_core_emergency_named_line",
        &[&crate::format::plural(
            u64::try_from(n.days.max(0)).unwrap_or(0),
            &w("plenty_core_a_day"),
            &w("plenty_core_n_days"),
        )],
    )
}

/// Emergency access (F7): nobody by default. Who you named (each opens their page), who asked (Say no any time
/// during the wait), and the people who named you (Ask for access).
pub fn emergency_page(e: &Emergency) -> Page {
    let mut sections = Vec::new();
    if e.named.is_empty() {
        sections.push(section(
            None,
            vec![
                fixed(
                    w("plenty_core_emergency_named"),
                    w("plenty_core_emergency_no_one"),
                ),
                note(w("plenty_core_emergency_how")),
            ],
        ));
    } else {
        sections.push(Section {
            label: Some(w("plenty_core_emergency_named")),
            rows: e
                .named
                .iter()
                .map(|n| Row::Page {
                    title: n.name.clone().unwrap_or_else(|| n.person.clone()),
                    icon: "person",
                    page: ids::EMERGENCY_PERSON.into(),
                    summary: Some(named_line(n)),
                })
                .collect(),
        });
    }
    sections.push(section(
        None,
        vec![action(
            w("plenty_core_emergency_add"),
            actions::EMERGENCY_ADD,
            None,
            false,
        )],
    ));
    let waiting: Vec<Row> = e
        .asks
        .iter()
        .filter(|a| a.status == "waiting")
        .map(|a| {
            action(
                fill(
                    "plenty_core_emergency_say_no",
                    &[&a.by_name.clone().unwrap_or_else(|| a.by.clone())],
                ),
                actions::EMERGENCY_REFUSE,
                None,
                true,
            )
        })
        .collect();
    if !waiting.is_empty() {
        sections.push(section(Some("plenty_core_emergency_asked"), waiting));
    }
    if !e.for_me.is_empty() {
        sections.push(section(
            Some("plenty_core_emergency_for_me"),
            e.for_me
                .iter()
                .map(|(n, ask)| {
                    let name = n.name.clone().unwrap_or_else(|| n.person.clone());
                    action(
                        fill("plenty_core_emergency_ask_for", &[&name]),
                        actions::EMERGENCY_ASK,
                        ask.as_ref().map(|a| a.status.clone()),
                        false,
                    )
                })
                .collect(),
        ));
    }
    page(
        ids::EMERGENCY,
        "plenty_core_emergency",
        "plenty_core_emergency_desc",
        sections,
    )
}

/// One person named for emergency access: what they get, the wait, the notice that's always on, Remove.
pub fn emergency_person_page(n: &Named, waits: &[i64]) -> Page {
    let name = n.name.clone().unwrap_or_else(|| n.person.clone());
    let mut options: Vec<(Value, String)> = waits
        .iter()
        .map(|d| {
            (
                Value::Int(*d),
                crate::format::plural(
                    u64::try_from(*d).unwrap_or(0),
                    &w("plenty_core_a_day"),
                    &w("plenty_core_n_days"),
                ),
            )
        })
        .collect();
    if options.is_empty() {
        options.push((Value::Int(n.days), n.days.to_string()));
    }
    Page {
        id: ids::EMERGENCY_PERSON.into(),
        title: fill("plenty_core_emergency_for", &[&name]),
        description: named_line(n),
        sections: vec![
            section(
                None,
                vec![
                    fixed(
                        w("plenty_core_emergency_gets"),
                        w("plenty_core_emergency_everything"),
                    ),
                    Row::Choice {
                        title: w("plenty_core_emergency_wait"),
                        info: Some(w("plenty_core_emergency_wait_info")),
                        key: keys::EMERGENCY_WAIT,
                        options,
                        chosen: Value::Int(n.days),
                    },
                    crate::settings::always_on(
                        &w("plenty_core_emergency_tell_me"),
                        &w("plenty_core_emergency_tell_me_info"),
                    ),
                ],
            ),
            Section {
                label: None,
                rows: vec![action(
                    fill("plenty_core_emergency_remove", &[&name]),
                    actions::EMERGENCY_REMOVE,
                    None,
                    true,
                )],
            },
        ],
    }
}

/// Sharing asks first (F9): built, dormant until Plenty 1.0, so it's shown with the reason and can be found now.
pub fn consent_page() -> Page {
    page(
        ids::CONSENT,
        "plenty_core_consent",
        "plenty_core_consent_desc",
        vec![section(
            None,
            vec![
                Row::Fixed {
                    title: w("plenty_core_consent_ask_first"),
                    info: Some(w("plenty_core_consent_why")),
                    value: w("plenty_core_consent_coming"),
                },
                note(w("plenty_core_consent_note")),
            ],
        )],
    )
}

/// The consent question for something new being shared (F9), once it's switched on: "Jordan wants to share a
/// calendar with you", what each side sees, Not now and the yes (title, words, no, yes).
pub fn consent_question(
    who: &str,
    what: &str,
    sees: &str,
    yes: &str,
) -> (String, String, String, String) {
    (
        fill("plenty_core_consent_question", &[who, what]),
        sees.to_string(),
        w("plenty_core_consent_not_now"),
        yes.to_string(),
    )
}

/// The places on the data map (F10), each on a rounded-square icon tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On this phone.
    Phone,
    /// On Plenty Connect at home.
    Connect,
    /// In backups.
    Backups,
    /// Anywhere else: Nowhere (the promise, shown).
    Elsewhere,
}

impl Place {
    /// Its name.
    pub fn name(self) -> String {
        w(match self {
            Place::Phone => "plenty_core_map_phone",
            Place::Connect => "plenty_core_map_connect",
            Place::Backups => "plenty_core_map_backups",
            Place::Elsewhere => "plenty_core_map_elsewhere",
        })
    }

    /// Its icon tile's icon.
    pub fn icon(self) -> &'static str {
        match self {
            Place::Phone => "mobile-data",
            Place::Connect => "home",
            Place::Backups => "backup",
            Place::Elsewhere => "globe",
        }
    }
}

/// One place on the map: how it's kept there ("Locked with this phone's key") and the kinds there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Where {
    /// The place.
    pub place: Place,
    /// How it's protected there, or "" for none said.
    pub how: String,
    /// The kinds kept there ("Contacts", "Texts").
    pub kinds: Vec<String>,
}

/// Where my data lives (F10): four plain places, each with what's there and how it's protected; "Anywhere else:
/// Nowhere" is shown as the promise. Each kind opens its own page ([`map_kind_page`]).
pub fn map_page(places: &[Where]) -> Page {
    let mut sections: Vec<Section> = places
        .iter()
        .filter(|p| p.place != Place::Elsewhere)
        .map(|p| {
            let mut rows = vec![Row::Action {
                title: p.place.name(),
                info: None,
                id: actions::MAP_PLACE,
                value: (!p.how.is_empty()).then(|| p.how.clone()),
                danger: false,
                icon: Some(p.place.icon()),
            }];
            rows.extend(p.kinds.iter().map(|k| Row::Page {
                title: k.clone(),
                icon: "data",
                page: ids::MAP_KIND.into(),
                summary: None,
            }));
            Section { label: None, rows }
        })
        .collect();
    sections.push(Section {
        label: None,
        rows: vec![Row::Fixed {
            title: Place::Elsewhere.name(),
            info: Some(w("plenty_core_map_nowhere_info")),
            value: w("plenty_core_map_nowhere"),
        }],
    });
    page(
        ids::MAP,
        "plenty_core_data_map",
        "plenty_core_data_map_desc",
        sections,
    )
}

/// One kind on the data map: where it lives, who sees it, how long it's kept, and a download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindPlace {
    /// "Texts".
    pub kind: String,
    /// The line under its title ("9,804 texts with 212 people").
    pub line: String,
    /// On this phone ("All 9,804 · locked").
    pub phone: String,
    /// On Plenty Connect ("All · encrypted at rest"), or "" when not joined.
    pub connect: String,
    /// The last backup ("Today 3:00 am"), or "" for none.
    pub backup: String,
    /// Who can see them ("Only you").
    pub who: String,
    /// How long they're kept ([`keep_words`]).
    pub kept: String,
}

/// One kind on the data map (F10, with F2, F5 and F8).
pub fn map_kind_page(k: &KindPlace) -> Page {
    let mut rows = vec![fixed(Place::Phone.name(), k.phone.clone())];
    if !k.connect.is_empty() {
        rows.push(fixed(w("plenty_core_map_connect_short"), k.connect.clone()));
    }
    if !k.backup.is_empty() {
        rows.push(fixed(w("plenty_core_map_last_backup"), k.backup.clone()));
    }
    rows.push(fixed(w("plenty_core_who_sees"), k.who.clone()));
    rows.push(fixed(w("plenty_core_map_kept"), k.kept.clone()));
    Page {
        id: ids::MAP_KIND.into(),
        title: k.kind.clone(),
        description: k.line.clone(),
        sections: vec![
            Section { label: None, rows },
            Section {
                label: None,
                rows: vec![action(
                    fill("plenty_core_map_download", &[&k.kind.to_lowercase()]),
                    actions::DOWNLOAD_KIND,
                    None,
                    false,
                )],
            },
        ],
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use plenty_sync::privacy::{Ask, Seen};

    fn rows(p: &Page) -> Vec<&Row> {
        p.sections.iter().flat_map(|s| &s.rows).collect()
    }

    fn titles(p: &Page) -> Vec<String> {
        rows(p).iter().map(|r| r.title().to_string()).collect()
    }

    #[test]
    fn every_role_has_a_name_a_line_and_its_rules() {
        for r in Role::ALL {
            assert!(!role_name(r).starts_with("plenty_"), "{r:?}");
            assert!(!role_line(r).starts_with("plenty_"), "{r:?}");
            let p = role_page("Sam", r);
            assert!(
                titles(&p).iter().all(|t| !t.starts_with("plenty_")),
                "{r:?}"
            );
        }
        let teen = role_page("Sam", Role::Teen);
        assert_eq!(teen.title, "What a Teen can do");
        assert!(teen
            .sections
            .iter()
            .any(|s| s.label.as_deref() == Some("Needs the admin's OK")));
        let roles = roles_page("Sam", Role::Adult);
        let Row::Choice {
            options, chosen, ..
        } = &roles.sections[0].rows[0]
        else {
            panic!("a choice")
        };
        assert_eq!(options.len(), 5, "Guest waits for the server");
        assert_eq!(chosen, &Value::Text("adult".into()));
    }

    #[test]
    fn the_privacy_card_once_joined() {
        let s = connect_section(true);
        assert_eq!(s.rows.len(), 9);
        assert!(matches!(s.rows.last(), Some(Row::Page { page, .. }) if page == ids::SAFETY));
        assert_eq!(connect_section(false).rows.len(), 1);
    }

    #[test]
    fn who_saw_what_by_day_with_its_limit() {
        let day = 86_400_000;
        let now = 1_796_938_200_000;
        let seen = |at: i64, kind: &str, everyone: bool| Seen {
            at,
            kind: kind.into(),
            name: if kind == "all" {
                "Everything".into()
            } else {
                "Contacts".into()
            },
            by: "per_riley01".into(),
            by_name: Some("Riley".into()),
            everyone,
            password: false,
        };
        let list = SeenList {
            seen: vec![
                seen(now - 1000, "contacts", false),
                seen(now - 900, "all", true),
                seen(now - day, "all", false),
            ],
            days: 90,
            limit: String::new(),
        };
        let p = who_saw_page(&list, now, 0, false);
        let t = titles(&p);
        assert_eq!(t[0], "Riley downloaded your contacts");
        assert!(t.contains(&"Riley downloaded everyone's things".to_string()));
        assert!(t.contains(&"Riley downloaded everything of yours".to_string()));
        assert!(p
            .sections
            .iter()
            .any(|s| s.label.as_deref() == Some("Today")));
        assert!(p
            .sections
            .iter()
            .any(|s| s.label.as_deref() == Some("Yesterday")));
        assert!(t
            .last()
            .unwrap()
            .contains("not someone opening the server's files"));
        let none = who_saw_page(&SeenList::default(), now, 0, false);
        assert!(titles(&none).iter().any(|t| t.contains("Nobody")));
    }

    #[test]
    fn safety_reset_says_what_it_cant_and_asks_with_numbers() {
        let p = safety_page(true, true, "");
        let t = titles(&p);
        assert!(t.iter().any(
            |t| t == "This doesn't stop an admin. To be safe from an admin, leave this server."
        ));
        assert!(t.iter().any(|t| t == "Leave and take my things"));
        assert!(matches!(
            rows(&p).last(),
            Some(Row::Action { danger: true, .. })
        ));
        let r = Reset {
            things: 6,
            people: 4,
            links: 2,
            phones: 2,
        };
        let (title, words, yes) = reset_confirm(&r, true, true);
        assert_eq!(title, "Reset your sharing?");
        assert_eq!(
            words,
            "4 people lose access to 6 shared things now. 2 other phones are signed out."
        );
        assert_eq!(yes, "Reset");
        let one = Reset {
            things: 1,
            people: 1,
            links: 0,
            phones: 1,
        };
        assert_eq!(
            reset_confirm(&one, false, true).1,
            "1 other phone is signed out."
        );
    }

    #[test]
    fn keep_for_starts_at_forever() {
        assert_eq!(keep_words(0), "Forever");
        assert_eq!(keep_words(365), "1 year");
        assert_eq!(keep_words(730), "2 years");
        assert_eq!(keep_words(90), "90 days");
        let p = keep_page(&[
            KeepKind {
                title: "Texts".into(),
                key: "talk_keep_texts",
                days: 0,
            },
            KeepKind {
                title: "Voicemail".into(),
                key: "talk_keep_voicemail",
                days: 45,
            },
        ]);
        let Row::Choice { options, .. } = &p.sections[0].rows[1] else {
            panic!("a choice")
        };
        assert_eq!(
            options.len(),
            KEEP_CHOICES.len() + 1,
            "a length from elsewhere is kept as a choice"
        );
    }

    #[test]
    fn emergency_access_is_nobody_by_default() {
        let e = Emergency::default();
        let p = emergency_page(&e);
        assert!(titles(&p).iter().any(|t| t == "Add a person"));
        assert!(rows(&p)
            .iter()
            .any(|r| matches!(r, Row::Fixed { value, .. } if value == "No one yet")));
        let jordan = Named {
            person: "per_jordan1".into(),
            name: Some("Jordan".into()),
            days: 3,
        };
        let e = Emergency {
            named: vec![jordan.clone()],
            asks: vec![Ask {
                id: "emg_abcdefgh".into(),
                by: "per_jordan1".into(),
                by_name: Some("Jordan".into()),
                at: 1,
                until: 2,
                status: "waiting".into(),
            }],
            for_me: vec![],
            waits: vec![1, 3, 7],
            default_wait: 7,
        };
        let p = emergency_page(&e);
        assert!(titles(&p).iter().any(|t| t == "Say no to Jordan"));
        assert_eq!(
            named_line(&jordan),
            "Can ask · gets everything after 3 days"
        );
        let one = emergency_person_page(&jordan, &e.waits);
        assert_eq!(one.title, "For Jordan");
        assert!(titles(&one).iter().any(|t| t == "Remove Jordan"));
    }

    #[test]
    fn consent_is_built_and_dormant() {
        assert!(!consent_asks());
        let p = consent_page();
        assert!(rows(&p)
            .iter()
            .any(|r| matches!(r, Row::Fixed { value, .. } if value == "Coming with 1.0")));
        let (t, ..) = consent_question("Jordan", "a calendar", "Footy training", "Add calendar");
        assert_eq!(t, "Jordan wants to share a calendar with you");
    }

    #[test]
    fn the_data_map_says_nowhere_else() {
        let p = map_page(&[
            Where {
                place: Place::Phone,
                how: "Locked with this phone's key".into(),
                kinds: vec!["Texts".into()],
            },
            Where {
                place: Place::Connect,
                how: String::new(),
                kinds: vec![],
            },
        ]);
        let all = rows(&p);
        let last = all.last().unwrap();
        assert!(matches!(last, Row::Fixed { value, .. } if value == "Nowhere"));
        assert!(rows(&p).iter().any(|r| matches!(
            r,
            Row::Action {
                icon: Some("mobile-data"),
                ..
            }
        )));
        let k = map_kind_page(&KindPlace {
            kind: "Texts".into(),
            line: "9,804 texts".into(),
            phone: "All · locked".into(),
            connect: String::new(),
            backup: String::new(),
            who: "Only you".into(),
            kept: keep_words(0),
        });
        assert!(titles(&k).iter().any(|t| t == "Download my texts"));
        assert_eq!(rows(&k).len(), 4);
    }

    #[test]
    fn who_sees_my_things() {
        let p = who_sees_page(
            &[SeenBy {
                what: "My card".into(),
                who: "Everyone at home · name and photo".into(),
            }],
            &[SeenBy {
                what: "Contacts".into(),
                who: format!("Only you · {}", count(2512)),
            }],
            &["Riley".into()],
        );
        assert_eq!(p.sections.len(), 3);
        assert!(titles(&p)
            .iter()
            .any(|t| t.starts_with("Riley can download your data")));
        let child = child_page("Sam", &ChildLimits::default());
        assert_eq!(child.title, "Sam's limits");
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod guest_tests {
    use super::*;

    #[test]
    fn guest_is_offered_only_when_the_server_has_guests() {
        let count = |p: &Page| match &p.sections[0].rows[0] {
            Row::Choice { options, .. } => options.len(),
            _ => 0,
        };
        let without = roles_page_for("Sam", Role::Adult, false);
        let with = roles_page_for("Sam", Role::Adult, true);
        assert_eq!(count(&without) + 1, count(&with));
        assert_eq!(without.sections[0].rows.len(), 1);
        assert_eq!(with.sections[0].rows.len(), 2);
        // a guest already chosen stays shown
        let guest = roles_page_for("Sam", Role::Guest, false);
        assert_eq!(count(&guest), count(&with));
    }
}
