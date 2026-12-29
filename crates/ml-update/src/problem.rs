#[cfg(test)]
mod tests;

use std::io;

/// The texts are messages of the system or of a library, only for people to
/// read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// This build has no public key, so it cannot trust any update.
    NoKey,
    /// No connection, a connection that broke, or a server that failed.
    Offline(String),
    /// The server does not have the file. Before the first release this is the
    /// answer to every check.
    NotFound,
    /// The content is not what we published.
    Invalid,
    /// The disk is full.
    NoSpace,
    /// Another failure to read or write a file, or to start the installer.
    Io(String),
    Cancelled,
}

impl Problem {
    /// Only for files. An error of the network can be an `io::Error` too, but it
    /// is `Offline`.
    pub(crate) fn file(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull => Self::NoSpace,
            _ => Self::Io(error.to_string()),
        }
    }
}
