//! The Plenty account on the phone (Plenty Core 0.34.9; Talk 0.25.0): one local Android account, type
//! [`TYPE`], named "Plenty", that every Plenty app signed with the family key may keep its copy of contacts under.
//! Android 16 refuses new contacts in the phone itself when the default account is a cloud one (Google); an app's
//! own account isn't affected, the cloud doesn't take its contacts, and the person removes it, and everything under
//! it, in one place (Android's Settings › Accounts). It holds no password and syncs nothing (the shell's
//! `PlentyAuthenticator` answers Android for it).

/// The account's type, the same in every Plenty app.
pub const TYPE: &str = "org.plentysoftware.account";

/// The account's name, as Android's Settings › Accounts shows it.
pub const NAME: &str = "Plenty";

/// The Plenty account as contacts take it.
///
/// ```
/// let a = plenty_shell::accounts::plenty();
/// assert_eq!((a.name.as_str(), a.kind.as_str()), ("Plenty", "org.plentysoftware.account"));
/// ```
pub fn plenty() -> crate::contacts::Account {
    crate::contacts::Account {
        name: NAME.to_string(),
        kind: TYPE.to_string(),
    }
}

#[cfg(target_os = "android")]
mod android {
    use crate::jcall;
    use crate::phone::Phone;

    const ACCOUNTS: &str = "org.plentysoftware.shell.PlentyAccounts";

    /// Makes the Plenty account if it isn't there yet (any Plenty app may have made it), and gives it; or why Android
    /// said no (the failure's kind and words, digits hidden), safe for the app's log and its words.
    pub fn ensure_plenty_account(phone: &Phone) -> Result<crate::contacts::Account, String> {
        let made = jcall::text(phone, ACCOUNTS, "ensure", true, &[]).unwrap_or_default();
        if let Some(account) = crate::contacts::Account::parse(&made) {
            return Ok(account);
        }
        let why = jcall::text(phone, ACCOUNTS, "lastFailure", false, &[]).unwrap_or_default();
        if why.trim().is_empty() {
            return Err("the Plenty account couldn't be made (Android gave no reason)".to_string());
        }
        Err(why)
    }
}

#[cfg(target_os = "android")]
pub use android::ensure_plenty_account;
