//! Error type. `Display` gives the same text the Electron app showed in its failure toast.

use std::fmt;

/// Errors returned by this crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// An argument failed the IPC-boundary checks (main.cjs:500-503, `str()`): too long or wrong shape.
    InvalidArgument,
    /// `close_app` got a name outside `^[\w.\- ]{1,80}$` (helper.ps1:216).
    InvalidProcessName,
    /// `open_app` got an id that is not in the app index (main.cjs:516-518).
    UnknownApplication,
    /// `open_url` got a scheme other than http, https or ms-settings (main.cjs:538-544).
    BlockedUrl,
    /// `open_url` got something `new URL()` would reject.
    InvalidUrl,
    /// `open_path` on a path that does not exist (Electron's `shell.openPath` message).
    PathDoesNotExist,
    /// Any other OS failure, with the system's message.
    Os(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidArgument => f.write_str("Invalid argument"),
            Error::InvalidProcessName => f.write_str("Invalid process name"),
            Error::UnknownApplication => f.write_str("Unknown application"),
            Error::BlockedUrl => f.write_str("Blocked URL"),
            Error::InvalidUrl => f.write_str("Invalid URL"),
            Error::PathDoesNotExist => f.write_str("The specified path does not exist."),
            Error::Os(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        let msg = e.message();
        Error::Os(if msg.is_empty() { format!("{e}") } else { msg })
    }
}
