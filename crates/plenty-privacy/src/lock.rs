//! The file lock (Files, Notes, Gallery, Voice Recorder, and Lock exports and backups): a file locked with a
//! password in the open age format (age-encryption.org/v1, a passphrase "scrypt" stanza), so free tools on any
//! computer (`age -d`, `rage`) open it. Streamed in pieces, so a big file never sits whole in memory.
//!
//! ```no_run
//! use plenty_privacy::lock::{lock, unlock, is_locked};
//! let mut locked = Vec::new();
//! lock("kettle reef harbour", &b"our will"[..], &mut locked).unwrap();
//! assert!(is_locked(&locked));
//! let mut back = Vec::new();
//! unlock("kettle reef harbour", &locked[..], &mut back).unwrap();
//! assert_eq!(back, b"our will");
//! assert!(unlock("wrong", &locked[..], &mut Vec::new()).is_err());
//! ```

use std::io::{Read, Write};

use age::secrecy::SecretString;

use crate::PrivacyError;

/// What a locked file starts with.
pub const MAGIC: &[u8] = b"age-encryption.org/v1\n";
/// The ending a locked file gets.
pub const EXTENSION: &str = "age";
/// scrypt's work for new locks: 2^16 (64 MB of memory, about a second on a phone). age's own tools pick about a
/// second on a computer, so files locked here open quickly there too.
pub const WORK: u8 = 16;
/// The most work a file from elsewhere may ask for: 2^20 (1 GB of memory). More would tie the phone up.
pub const MAX_WORK: u8 = 20;

/// Whether `head` (the file's first bytes) is a locked file.
pub fn is_locked(head: &[u8]) -> bool {
    head.starts_with(MAGIC)
}

/// The locked file's name: `name.age`.
///
/// ```
/// assert_eq!(plenty_privacy::lock::locked_name("will.pdf"), "will.pdf.age");
/// assert_eq!(plenty_privacy::lock::unlocked_name("will.pdf.age"), "will.pdf");
/// assert_eq!(plenty_privacy::lock::unlocked_name("will"), "will");
/// ```
pub fn locked_name(name: &str) -> String {
    format!("{name}.{EXTENSION}")
}

/// The name a locked file opens as.
pub fn unlocked_name(name: &str) -> String {
    name.strip_suffix(".age")
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
        .to_string()
}

/// Locks `input` into `output` with `password`. Gives how many bytes were locked.
pub fn lock(password: &str, input: impl Read, output: impl Write) -> Result<u64, PrivacyError> {
    lock_with(password, WORK, input, output)
}

pub(crate) fn lock_with(
    password: &str,
    work: u8,
    mut input: impl Read,
    output: impl Write,
) -> Result<u64, PrivacyError> {
    if password.is_empty() {
        return Err(PrivacyError::NoPassword);
    }
    let mut recipient = age::scrypt::Recipient::new(SecretString::from(password.to_owned()));
    recipient.set_work_factor(work.clamp(1, MAX_WORK));
    let encryptor =
        age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
            .map_err(|_| PrivacyError::NoPassword)?;
    let mut writer = encryptor.wrap_output(output)?;
    let n = std::io::copy(&mut input, &mut writer)?;
    writer.finish()?;
    Ok(n)
}

/// Opens a locked `input` into `output` with `password`. Gives how many bytes came out. Nothing is trusted until
/// it checks: a wrong password or a changed file is an error, and the caller throws away what was written.
pub fn unlock(
    password: &str,
    input: impl Read,
    mut output: impl Write,
) -> Result<u64, PrivacyError> {
    if password.is_empty() {
        return Err(PrivacyError::NoPassword);
    }
    // a file that doesn't start as a locked file is said so plainly, before age reads any of it
    let mut input = input;
    let mut head = [0u8; 22];
    let mut n = 0;
    while n < head.len() {
        let Some(rest) = head.get_mut(n..) else { break };
        match input.read(rest) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(PrivacyError::Io(e)),
        }
    }
    let got = head.get(..n).unwrap_or(&[]);
    if !is_locked(got) {
        return Err(PrivacyError::NotLocked);
    }
    let input = std::io::Cursor::new(got.to_vec()).chain(input);
    let decryptor = age::Decryptor::new(input).map_err(map_decrypt)?;
    if !decryptor.is_scrypt() {
        // locked to someone's key rather than a password: not a lock made with a password
        return Err(PrivacyError::NotLocked);
    }
    let mut identity = age::scrypt::Identity::new(SecretString::from(password.to_owned()));
    identity.set_max_work_factor(MAX_WORK);
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(map_decrypt)?;
    let n = std::io::copy(&mut reader, &mut output).map_err(|_| PrivacyError::Broken)?;
    output.flush()?;
    Ok(n)
}

fn map_decrypt(e: age::DecryptError) -> PrivacyError {
    match e {
        age::DecryptError::ExcessiveWork { .. } => PrivacyError::TooHardToOpen,
        age::DecryptError::InvalidHeader | age::DecryptError::UnknownFormat => {
            PrivacyError::NotLocked
        }
        age::DecryptError::DecryptionFailed
        | age::DecryptError::KeyDecryptionFailed
        | age::DecryptError::NoMatchingKeys => PrivacyError::WrongPassword,
        age::DecryptError::Io(e) => PrivacyError::Io(e),
        _ => PrivacyError::Broken,
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_big_file_goes_through_in_pieces() {
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let mut locked = Vec::new();
        assert_eq!(
            lock_with("pw", 10, &data[..], &mut locked).unwrap(),
            300_000
        );
        assert!(locked.starts_with(MAGIC));
        assert!(String::from_utf8_lossy(&locked[..120]).contains("scrypt"));
        let mut back = Vec::new();
        unlock("pw", &locked[..], &mut back).unwrap();
        assert_eq!(back, data);
    }

    #[test]
    fn changed_files_and_strangers_are_refused() {
        let mut locked = Vec::new();
        lock_with("pw", 10, &b"hello there"[..], &mut locked).unwrap();
        let mut bad = locked.clone();
        let last = bad.len() - 3;
        bad[last] ^= 1;
        assert!(unlock("pw", &bad[..], &mut Vec::new()).is_err());
        assert!(matches!(
            unlock("pw", &b"PK\x03\x04 not locked"[..], &mut Vec::new()),
            Err(PrivacyError::NotLocked)
        ));
        assert!(matches!(
            unlock("nope", &locked[..], &mut Vec::new()),
            Err(PrivacyError::WrongPassword)
        ));
        assert!(matches!(
            lock("", &b""[..], &mut Vec::new()),
            Err(PrivacyError::NoPassword)
        ));
    }

    #[test]
    fn too_much_work_is_refused() {
        // a header asking for 2^40 work: refused before any work is done
        let mut locked = Vec::new();
        lock_with("pw", 10, &b"x"[..], &mut locked).unwrap();
        let at = locked.windows(4).position(|w| w == b" 10\n").unwrap();
        let mut changed = locked.clone();
        changed.splice(at..at + 4, b" 40\n".iter().copied());
        assert!(matches!(
            unlock("pw", &changed[..], &mut Vec::new()),
            Err(PrivacyError::TooHardToOpen) | Err(PrivacyError::Broken)
        ));
    }
}
