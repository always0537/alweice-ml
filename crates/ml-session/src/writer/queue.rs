#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::path::PathBuf;

use ml_files::AppState;

use super::apply;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    Position {
        /// The `folder_key` of `root`.
        key: String,
        root: PathBuf,
        index: usize,
    },
    /// Only what changes.
    State(AppState),
    Text {
        /// The `folder_key` of `file`.
        key: String,
        file: PathBuf,
        /// `None` deletes the file.
        text: Option<String>,
    },
}

impl Write {
    fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Position { key: a, .. }, Self::Position { key: b, .. })
            | (Self::Text { key: a, .. }, Self::Text { key: b, .. }) => a == b,
            (Self::State(_), Self::State(_)) => true,
            _ => false,
        }
    }

    /// The file to name when it cannot be written. `None` when nobody is told.
    fn reported_file(&self) -> Option<PathBuf> {
        match self {
            Self::Text { file, .. } => Some(file.clone()),
            Self::Position { .. } | Self::State(_) => None,
        }
    }
}

/// The writes that wait, at most one per file, the one being done now, and the
/// ones that failed.
#[derive(Default)]
pub struct Queue {
    waiting: VecDeque<Write>,
    current: Option<Write>,
    /// In the order of the first failure. Each holds what was saved last for
    /// its file, even when that still waits.
    failed: Vec<Write>,
    closed: bool,
}

impl Queue {
    /// A newer write replaces one that still waits. State changes are put
    /// together, so that the modes of folders opened in a row all stay.
    pub fn push(&mut self, write: Write) {
        if let Some(failed) = self
            .failed
            .iter_mut()
            .find(|failed| failed.same_target(&write))
        {
            *failed = write.clone();
        }
        let waiting = self
            .waiting
            .iter_mut()
            .find(|waiting| waiting.same_target(&write));
        match (waiting, write) {
            (Some(Write::State(state)), Write::State(change)) => apply(state, change),
            (Some(waiting), write) => *waiting = write,
            (None, write) => self.waiting.push_back(write),
        }
    }

    pub fn start_next(&mut self) -> Option<Write> {
        self.current = self.waiting.pop_front();
        self.current.clone()
    }

    pub fn end_current(&mut self, written: bool) {
        let Some(write) = self.current.take() else {
            return;
        };
        let failed_before = self
            .failed
            .iter()
            .position(|failed| failed.same_target(&write));
        match failed_before {
            Some(index) if written => {
                self.failed.remove(index);
            }
            // When a newer one waits, that one decides.
            None if !written && write.reported_file().is_some() && !self.is_waiting(&write) => {
                self.failed.push(write);
            }
            _ => {}
        }
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Whether the writing thread has nothing to do for now.
    pub fn should_wait(&self) -> bool {
        self.waiting.is_empty() && !self.closed
    }

    pub fn is_done(&self) -> bool {
        self.waiting.is_empty() && self.current.is_none()
    }

    /// Counts the write being done now too: its file may still be the old one.
    pub fn has_position(&self, folder_key: &str) -> bool {
        self.waiting
            .iter()
            .chain(&self.current)
            .any(|write| matches!(write, Write::Position { key, .. } if key == folder_key))
    }

    /// What was saved last for a file, or `None` when the disk has it. The inner
    /// `None` is a file to delete.
    pub fn unwritten_text(&self, file_key: &str) -> Option<&Option<String>> {
        self.unwritten().find_map(|write| match write {
            Write::Text { key, text, .. } if key == file_key => Some(text),
            _ => None,
        })
    }

    pub fn failures(&self) -> Vec<PathBuf> {
        self.failed
            .iter()
            .filter_map(Write::reported_file)
            .collect()
    }

    fn is_waiting(&self, write: &Write) -> bool {
        self.waiting
            .iter()
            .any(|waiting| waiting.same_target(write))
    }

    /// The newest of a file comes first.
    fn unwritten(&self) -> impl Iterator<Item = &Write> {
        self.waiting.iter().chain(&self.current).chain(&self.failed)
    }
}
