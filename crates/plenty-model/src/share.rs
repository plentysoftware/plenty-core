//! Share strings: who a record is shared with (protocol.md "Sharing"; `plenty-connect/src/store.mjs` `parseShare`,
//! `formatShare`, `rightOf`, `viewOnlyShare`). Read and written back exactly as the Node server does
//! (`vectors/share/`); where the Kotlin shared code reads an odd share differently, Rust follows the server
//! (`vectors/share/known-differences.json`, Declan's decision of 12 December 2026).
//!
//! ```
//! use plenty_model::share::{Share, Right};
//! let s = Share::parse(Some("people:per_bob00001,per_carol001:view"));
//! assert_eq!(s.format(), "people:per_bob00001=view,per_carol001=view");
//! assert_eq!(s.right_of("per_bob00001"), Some(Right::View));
//! ```

/// What someone can do with a shared record (not counting owning it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    /// Add, change and delete what's in it.
    Edit,
    /// Only see it.
    View,
}

impl Right {
    /// The word used in share strings: `edit` or `view`.
    ///
    /// ```
    /// assert_eq!(plenty_model::share::Right::View.as_str(), "view");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Right::Edit => "edit",
            Right::View => "view",
        }
    }
}

/// The three kinds of share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Only its owner.
    Private,
    /// Everyone on the server, with exceptions.
    Household,
    /// Just the people listed.
    People,
}

/// A parsed share string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    /// Which kind of share.
    pub kind: Kind,
    /// For a household share: everyone only sees it. For a people share: nobody listed can change it.
    pub view: bool,
    /// The people named, in the order they were first named, each with their right.
    pub people: Vec<(String, Right)>,
}

/// A person id the server accepts inside a share string: `^[A-Za-z0-9_-]{1,64}$` (ASCII only).
fn valid_person(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Share {
    /// Only the owner.
    ///
    /// ```
    /// assert_eq!(plenty_model::share::Share::private().format(), "private");
    /// ```
    pub fn private() -> Self {
        Share {
            kind: Kind::Private,
            view: false,
            people: Vec::new(),
        }
    }

    /// Reads a share string; `None` means `private`. Anything it doesn't understand is private, never an error.
    ///
    /// ```
    /// use plenty_model::share::{Share, Kind};
    /// assert_eq!(Share::parse(Some("household:view")).kind, Kind::Household);
    /// assert_eq!(Share::parse(Some("everyone")).kind, Kind::Private);
    /// ```
    pub fn parse(share: Option<&str>) -> Self {
        let raw = share.unwrap_or("private");
        let mut parts = raw.split(';');
        let base = parts.next().unwrap_or("");
        let extra = parts.next().unwrap_or("");
        let (base, view) = match base.strip_suffix(":view") {
            Some(b) => (b, true),
            None => (base, false),
        };
        let default = if view { Right::View } else { Right::Edit };
        let mut people: Vec<(String, Right)> = Vec::new();
        let mut add = |part: &str| {
            let mut bits = part.split('=');
            let id = bits.next().unwrap_or("");
            if !valid_person(id) {
                return;
            }
            let right = match bits.next() {
                Some("view") => Right::View,
                Some("edit") => Right::Edit,
                _ => default,
            };
            match people.iter_mut().find(|(p, _)| p == id) {
                Some(entry) => entry.1 = right,
                None => people.push((id.to_string(), right)),
            }
        };
        if base == "household" {
            extra
                .split(',')
                .filter(|p| !p.is_empty())
                .for_each(&mut add);
            return Share {
                kind: Kind::Household,
                view,
                people,
            };
        }
        if let Some(list) = base.strip_prefix("people:") {
            list.split(',').filter(|p| !p.is_empty()).for_each(&mut add);
            let view = !people.is_empty() && people.iter().all(|(_, r)| *r == Right::View);
            return Share {
                kind: Kind::People,
                view,
                people,
            };
        }
        Share::private()
    }

    /// The tidy form the server keeps: `people:a,b:view` becomes `people:a=view,b=view`.
    ///
    /// ```
    /// use plenty_model::share::Share;
    /// assert_eq!(Share::parse(Some("household:view;per_bob00001=view")).format(), "household:view");
    /// ```
    pub fn format(&self) -> String {
        match self.kind {
            Kind::Household => {
                let base = if self.view { Right::View } else { Right::Edit };
                let ex: Vec<String> = self
                    .people
                    .iter()
                    .filter(|(_, r)| *r != base)
                    .map(|(p, r)| format!("{p}={}", r.as_str()))
                    .collect();
                let mut out = String::from("household");
                if self.view {
                    out.push_str(":view");
                }
                if !ex.is_empty() {
                    out.push(';');
                    out.push_str(&ex.join(","));
                }
                out
            }
            Kind::People if !self.people.is_empty() => {
                let list: Vec<String> = self
                    .people
                    .iter()
                    .map(|(p, r)| format!("{p}={}", r.as_str()))
                    .collect();
                format!("people:{}", list.join(","))
            }
            _ => "private".to_string(),
        }
    }

    /// What `person` can do with something shared this way (not counting owning it).
    ///
    /// ```
    /// use plenty_model::share::{Share, Right};
    /// assert_eq!(Share::parse(Some("household")).right_of("per_anyone01"), Some(Right::Edit));
    /// assert_eq!(Share::parse(Some("private")).right_of("per_anyone01"), None);
    /// ```
    pub fn right_of(&self, person: &str) -> Option<Right> {
        let named = self
            .people
            .iter()
            .find(|(p, _)| p == person)
            .map(|(_, r)| *r);
        match self.kind {
            Kind::Household => {
                Some(named.unwrap_or(if self.view { Right::View } else { Right::Edit }))
            }
            Kind::People => named,
            Kind::Private => None,
        }
    }

    /// The same people, every one of them view only (a calendar link's events come from its website).
    ///
    /// ```
    /// use plenty_model::share::Share;
    /// assert_eq!(Share::parse(Some("people:per_bob00001=edit")).view_only().format(), "people:per_bob00001=view");
    /// ```
    pub fn view_only(&self) -> Share {
        if self.kind == Kind::Private {
            return Share::private();
        }
        Share {
            kind: self.kind,
            view: true,
            people: self
                .people
                .iter()
                .map(|(p, _)| (p.clone(), Right::View))
                .collect(),
        }
    }

    /// Whether anyone besides the owner can see it.
    ///
    /// ```
    /// assert!(!plenty_model::share::Share::parse(Some("people:")).is_shared());
    /// ```
    pub fn is_shared(&self) -> bool {
        match self.kind {
            Kind::Household => true,
            Kind::People => !self.people.is_empty(),
            Kind::Private => false,
        }
    }
}

/// The people a share names as **log only** (`<person>=log`, Plenty Connect's level for Little Joey's children,
/// branch `joey-core`): they may add records inside it and see it, never change or delete what others added.
/// [`Share::parse`] reads `=log` the way the server always read a word it didn't know (the share's own default), so
/// an app that knows nothing of it is unchanged; an app that has a log level asks here first.
///
/// ```
/// use plenty_model::share::log_people;
/// assert_eq!(log_people(Some("people:per_sarah0001=edit,per_daycare01=log")), vec!["per_daycare01".to_string()]);
/// assert_eq!(log_people(Some("household;per_daycare01=log")), vec!["per_daycare01".to_string()]);
/// assert!(log_people(Some("private")).is_empty());
/// ```
pub fn log_people(share: Option<&str>) -> Vec<String> {
    let raw = share.unwrap_or("private");
    let mut parts = raw.split(';');
    let base = parts.next().unwrap_or("");
    let extra = parts.next().unwrap_or("");
    let base = base.strip_suffix(":view").unwrap_or(base);
    let list = if base == "household" {
        extra
    } else if let Some(l) = base.strip_prefix("people:") {
        l
    } else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for part in list.split(',').filter(|p| !p.is_empty()) {
        let mut bits = part.split('=');
        let id = bits.next().unwrap_or("");
        let is_log = bits.next() == Some("log");
        if !valid_person(id) {
            continue;
        }
        // the last word for a person wins, as in [`Share::parse`]
        out.retain(|p| p != id);
        if is_log {
            out.push(id.to_string());
        }
    }
    out
}

/// A share written with some people as **log only**: `share`'s own form, then each of `log` as `<person>=log`
/// (taking the place of any right they had in it). Nobody else changes.
///
/// ```
/// use plenty_model::share::{with_log, Share};
/// let s = Share::parse(Some("people:per_sarah0001=edit"));
/// assert_eq!(with_log(&s, &["per_daycare01".into()]), "people:per_sarah0001=edit,per_daycare01=log");
/// assert_eq!(with_log(&Share::private(), &["per_daycare01".into()]), "people:per_daycare01=log");
/// assert_eq!(with_log(&Share::parse(Some("household")), &["per_daycare01".into()]), "household;per_daycare01=log");
/// ```
pub fn with_log(share: &Share, log: &[String]) -> String {
    let log: Vec<&String> = log.iter().filter(|p| valid_person(p)).collect();
    let mut rest = share.clone();
    rest.people.retain(|(p, _)| !log.iter().any(|l| *l == p));
    if log.is_empty() {
        return rest.format();
    }
    let tail: Vec<String> = log.iter().map(|p| format!("{p}=log")).collect();
    let tail = tail.join(",");
    match rest.kind {
        Kind::Household => {
            let f = rest.format();
            if f.contains(';') {
                format!("{f},{tail}")
            } else {
                format!("{f};{tail}")
            }
        }
        _ => {
            let f = rest.format();
            match f.strip_prefix("people:") {
                Some(list) => format!("people:{list},{tail}"),
                None => format!("people:{tail}"),
            }
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};
    use proptest::prelude::*;

    fn right(v: &serde_json::Value) -> Option<Right> {
        match v.as_str() {
            Some("edit") => Some(Right::Edit),
            Some("view") => Some(Right::View),
            _ => None,
        }
    }

    #[test]
    fn every_share_vector_from_the_node_server() {
        let v = load("share", Writer::Node).unwrap().json;
        let mut n = 0;
        for c in v["cases"].as_array().unwrap() {
            let s = Share::parse(c["share"].as_str());
            let label = format!("{:?}", c["share"]);
            assert_eq!(
                s.format(),
                c["formatted"].as_str().unwrap(),
                "format {label}"
            );
            assert_eq!(
                Share::parse(c["share"].as_str()).view_only().format(),
                c["view_only"].as_str().unwrap(),
                "view only {label}"
            );
            let parsed = &c["parsed"];
            let kind = match s.kind {
                Kind::Household => "household",
                Kind::People => "people",
                Kind::Private => "private",
            };
            assert_eq!(kind, parsed["kind"].as_str().unwrap(), "kind {label}");
            assert_eq!(s.view, parsed["view"].as_bool().unwrap(), "view {label}");
            let ids: Vec<&str> = s.people.iter().map(|(p, _)| p.as_str()).collect();
            let want: Vec<&str> = parsed["people"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_str().unwrap())
                .collect();
            assert_eq!(ids, want, "people {label}");
            for (who, r) in c["right_of"].as_object().unwrap() {
                assert_eq!(s.right_of(who), right(r), "right of {who} in {label}");
            }
            n += 1;
        }
        assert!(n >= 30);
    }

    #[test]
    fn the_known_kotlin_differences_follow_node() {
        let path = plenty_testkit::vectors_dir().join("share/known-differences.json");
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(v["rust_follows"], "node");
        for c in v["cases"].as_array().unwrap() {
            assert_eq!(
                Share::parse(c["share"].as_str()).format(),
                c["node"].as_str().unwrap()
            );
        }
    }

    proptest! {
        #[test]
        fn any_text_reads_without_panicking_and_its_tidy_form_is_stable(s in ".{0,80}") {
            let once = Share::parse(Some(&s)).format();
            prop_assert_eq!(Share::parse(Some(&once)).format(), once);
        }

        #[test]
        fn real_shares_survive_a_round_trip(ids in prop::collection::vec("per_[A-Za-z0-9_-]{8}", 1..5), view in any::<bool>()) {
            let list: Vec<String> = ids.iter().map(|i| format!("{i}={}", if view { "view" } else { "edit" })).collect();
            let s = format!("people:{}", list.join(","));
            let parsed = Share::parse(Some(&s));
            for i in &ids {
                prop_assert_eq!(parsed.right_of(i), Some(if view { Right::View } else { Right::Edit }));
            }
        }
    }
}
