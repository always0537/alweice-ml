#[cfg(test)]
mod tests;

use std::io;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    NoKey,
    Offline(String),
    NotFound,
    Invalid,
    NoSpace,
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
