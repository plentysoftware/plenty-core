/// What went wrong. Outside input never panics: it comes back as one of these.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    /// Not a key, or not a P-256 one.
    #[error("that isn't a P-256 key")]
    BadKey,
    /// Not base64url, or the wrong length.
    #[error("that isn't the right encoding or length")]
    BadEncoding,
    /// The header or the start of the data isn't what this format starts with.
    #[error("that isn't this kind of file or message")]
    NotThisFormat,
    /// It was changed, cut short, or isn't for this key or password.
    #[error("it didn't open: changed, cut short, or the wrong key or password")]
    DoesNotOpen,
    /// Bigger than this format allows.
    #[error("it's too big")]
    TooBig,
    /// The phone's key couldn't sign (from `plenty-shell`).
    #[error("the phone's key couldn't sign: {0}")]
    Signing(String),
}
