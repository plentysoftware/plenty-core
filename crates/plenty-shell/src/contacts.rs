//! Contacts' birthdays and anniversaries, read only (docs/SHELL.md "Contacts"; Plenty Calendar design handover 1.0.0
//! §12 item 4, branch `calendar-core`; Talk will read contacts through here too). Only with `READ_CONTACTS`, asked
//! for first with a plain reason, and where new contacts go ([`Account`]). Names are personal: never logged.

use serde::Deserialize;

/// A contact's date.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct ContactDate {
    /// Their name.
    #[serde(default)]
    pub name: String,
    /// The date as the contact has it (`1986-12-14`, `--12-14`…).
    #[serde(default)]
    pub date: String,
    /// "birthday" or "anniversary".
    #[serde(default)]
    pub kind: String,
    /// The contact's lookup key.
    #[serde(default)]
    pub contact: String,
}

/// The dates from the Java side's JSON (bad entries left out).
pub fn parse(json: &str) -> Vec<ContactDate> {
    serde_json::from_str::<Vec<serde_json::Value>>(json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// An account contacts are kept in (Plenty Core 0.34.6).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    /// Its name (an address, for a Google account).
    pub name: String,
    /// Its type (`com.google`).
    pub kind: String,
}

impl Account {
    /// From the Java side's words: `None` for the phone itself (no account).
    pub fn parse(json: &str) -> Option<Account> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let name = v.get("name")?.as_str()?.to_string();
        let kind = v.get("type")?.as_str()?.to_string();
        (!name.is_empty() && !kind.is_empty()).then_some(Account { name, kind })
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::{parse, ContactDate};
    use crate::phone::{class, Phone};

    /// Reading contacts.
    pub const PERMISSION: &str = "android.permission.READ_CONTACTS";

    /// Changing contacts (Talk; through `rows`).
    pub const WRITE: &str = "android.permission.WRITE_CONTACTS";

    /// Whether the app may change contacts.
    pub fn may_write(phone: &Phone) -> bool {
        crate::permission::has(phone, WRITE)
    }

    /// Asks to read and change contacts (Android's own question, once for both). Needs the app open.
    pub fn ask_both(phone: &Phone) -> Result<(), String> {
        crate::permission::ask(phone, &[PERMISSION, WRITE])
    }

    /// Whether the app may read contacts.
    pub fn allowed(phone: &Phone) -> bool {
        crate::permission::has(phone, PERMISSION)
    }

    /// Asks for it (Android's own question). Needs the app open.
    pub fn ask(phone: &Phone) -> Result<(), String> {
        crate::permission::ask(phone, &[PERMISSION])
    }

    /// Where a new contact goes (Plenty Core 0.34.6): the phone's default account for new contacts (Android 14 and
    /// later), or `None` for the phone itself. Put new contacts in it: one with no account where the default is a
    /// Google account may be refused or hidden on Android 16.
    pub fn default_account(phone: &Phone) -> Option<super::Account> {
        let t = crate::jcall::text(
            phone,
            "org.plentysoftware.shell.PlentyContacts",
            "defaultAccount",
            true,
            &[],
        )?;
        super::Account::parse(&t)
    }

    /// Every birthday and anniversary in the contacts (empty without permission).
    pub fn dates(phone: &Phone) -> Vec<ContactDate> {
        if !allowed(phone) {
            return Vec::new();
        }
        let text = phone
            .with("the contacts couldn't be read", |env, c| {
                let cls = class(env, c, "org.plentysoftware.shell.PlentyContacts")?;
                let r = env
                    .call_static_method(
                        &cls,
                        "dates",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if r.is_null() {
                    return Ok(String::new());
                }
                let s: String = env.get_string(&JString::from(r))?.into();
                Ok(s)
            })
            .unwrap_or_default();
        parse(&text)
    }
}

#[cfg(target_os = "android")]
pub use android::{allowed, ask, ask_both, dates, default_account, may_write, PERMISSION, WRITE};

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_default_account_or_the_phone() {
        assert_eq!(
            Account::parse(r#"{"name":"someone@example.com","type":"com.google"}"#),
            Some(Account {
                name: "someone@example.com".into(),
                kind: "com.google".into(),
            })
        );
        assert_eq!(Account::parse(""), None);
        assert_eq!(Account::parse(r#"{"name":"","type":"com.google"}"#), None);
    }

    #[test]
    fn reads_dates() {
        let d = parse(r#"[{"name":"Sam","date":"--12-14","kind":"birthday","contact":"k1"},5]"#);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].kind, "birthday");
        assert!(parse("junk").is_empty());
    }
}
