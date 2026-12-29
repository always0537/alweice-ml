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
}

/// The writes that wait, at most one per file, and the one being done now.
#[derive(Default)]
pub struct Queue {
    waiting: VecDeque<Write>,
    current: Option<Write>,
    closed: bool,
}

impl Queue {
    /// A newer position replaces one that still waits. State changes are put
    /// together, so that the modes of folders opened in a row all stay.
    pub fn push(&mut self, write: Write) {
        match write {
            Write::Position { key, root, index } => {
                let same_file = self.waiting.iter_mut().find_map(|waiting| match waiting {
                    Write::Position {
                        key: waiting_key,
                        index,
                        ..
                    } if *waiting_key == key => Some(index),
                    _ => None,
                });
                match same_file {
                    Some(waiting_index) => *waiting_index = index,
                    None => self.waiting.push_back(Write::Position { key, root, index }),
                }
            }
            Write::State(change) => {
                let same_file = self.waiting.iter_mut().find_map(|waiting| match waiting {
                    Write::State(state) => Some(state),
                    Write::Position { .. } => None,
                });
                match same_file {
                    Some(state) => apply(state, change),
                    None => self.waiting.push_back(Write::State(change)),
                }
            }
        }
    }

    pub fn start_next(&mut self) -> Option<Write> {
        self.current = self.waiting.pop_front();
        self.current.clone()
    }

    pub fn end_current(&mut self) {
        self.current = None;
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
}
