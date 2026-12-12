//! A problem talking to the server, always with plain words to show (the Kotlin `ConnectException`).

/// What went wrong, with the server's code (or one of the phone's own: `unreachable`, `box`, `insecure`...), plain
/// words, and the HTTP status (0 when the server didn't answer).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct SyncError {
    /// The code.
    pub code: String,
    /// Plain words to show.
    pub message: String,
    /// The HTTP status, or 0.
    pub status: u16,
}

impl SyncError {
    /// A problem found on the phone.
    pub fn new(code: &str, message: impl Into<String>) -> SyncError {
        SyncError {
            code: code.to_string(),
            message: message.into(),
            status: 0,
        }
    }

    /// The same with the server's status.
    pub fn with_status(mut self, status: u16) -> SyncError {
        self.status = status;
        self
    }

    pub(crate) fn not_joined() -> SyncError {
        SyncError::new(
            "not-joined",
            "This phone isn't connected to a Plenty Connect server.",
        )
    }

    pub(crate) fn store(e: impl std::fmt::Display) -> SyncError {
        SyncError::new(
            "store",
            format!("This phone couldn't save its Plenty Connect details ({e})."),
        )
    }

    pub(crate) fn unreadable() -> SyncError {
        SyncError::new("server", "The server's answer couldn't be read.")
    }
}
