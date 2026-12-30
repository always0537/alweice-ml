#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

use ml_files::{AppState, ClassSettings};

use super::apply;

const CLASS_SETTINGS_FILE: &str = ".labeler.conf";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    Position {
        key: String,
        root: PathBuf,
        index: usize,
    },
    State(AppState),
    Text {
        key: String,
        file: PathBuf,
        text: Option<String>,
    },
    ClassSettings {
        key: String,
        root: PathBuf,
        settings: ClassSettings,
    },
    Elapsed {
        key: String,
        root: PathBuf,
        milliseconds: u64,
    },
}

impl Write {
    fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Position { key: a, .. }, Self::Position { key: b, .. })
            | (Self::Text { key: a, .. }, Self::Text { key: b, .. })
            | (Self::ClassSettings { key: a, .. }, Self::ClassSettings { key: b, .. })
            | (Self::Elapsed { key: a, .. }, Self::Elapsed { key: b, .. }) => a == b,
            (Self::State(_), Self::State(_)) => true,
            _ => false,
        }
    }

    fn is_text_of(&self, file_key: &str) -> bool {
        matches!(self, Self::Text { key, .. } if key == file_key)
    }

    fn reported_file(&self) -> Option<PathBuf> {
        match self {
            Self::Text { file, .. } => Some(file.clone()),
            Self::ClassSettings { root, .. } => Some(root.join(CLASS_SETTINGS_FILE)),
            Self::Position { .. } | Self::State(_) | Self::Elapsed { .. } => None,
        }
    }
}

#[derive(Default)]
pub struct Queue {
    waiting: VecDeque<Write>,
    current: Option<Write>,
    failed: Vec<Write>,
    failed_elapsed: HashMap<String, u64>,
    elapsed_started: u64,
    closed: bool,
    ended: bool,
}

impl Queue {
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
            (
                Some(Write::Elapsed { milliseconds, .. }),
                Write::Elapsed {
                    milliseconds: more, ..
                },
            ) => *milliseconds = milliseconds.saturating_add(more),
            (Some(waiting), write) => *waiting = write,
            (None, write) => self.waiting.push_back(write),
        }
    }

    pub fn start_next(&mut self) -> Option<Write> {
        self.current = self.waiting.pop_front();
        if let Some(Write::Elapsed {
            key, milliseconds, ..
        }) = &mut self.current
        {
            self.elapsed_started += 1;
            let failed = self.failed_elapsed.remove(key).unwrap_or(0);
            *milliseconds = milliseconds.saturating_add(failed);
        }
        self.current.clone()
    }

    pub fn end_current(&mut self, written: bool) -> bool {
        let Some(write) = self.current.take() else {
            return false;
        };
        if let Write::Elapsed {
            key, milliseconds, ..
        } = write
        {
            if !written {
                self.failed_elapsed.insert(key, milliseconds);
            }
            return false;
        }
        let failed_before = self
            .failed
            .iter()
            .position(|failed| failed.same_target(&write));
        match failed_before {
            Some(index) if written => {
                self.failed.remove(index);
                true
            }
            None if !written && write.reported_file().is_some() && !self.is_waiting(&write) => {
                self.failed.push(write);
                true
            }
            _ => false,
        }
    }

    pub fn retry(&mut self) {
        for failed in &self.failed {
            if !self.is_waiting(failed) {
                self.waiting.push_back(failed.clone());
            }
        }
    }

    pub fn retry_text(&mut self, file_key: &str) {
        let failed = self
            .failed
            .iter()
            .find(|failed| failed.is_text_of(file_key));
        if let Some(failed) = failed
            && !self.is_waiting(failed)
        {
            self.waiting.push_back(failed.clone());
        }
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    pub fn end(&mut self) {
        self.ended = true;
    }

    pub fn has_ended(&self) -> bool {
        self.ended
    }

    pub fn should_wait(&self) -> bool {
        self.waiting.is_empty() && !self.closed
    }

    pub fn is_done(&self) -> bool {
        self.waiting.is_empty() && self.current.is_none()
    }

    pub fn has_position(&self, folder_key: &str) -> bool {
        self.waiting
            .iter()
            .chain(&self.current)
            .any(|write| matches!(write, Write::Position { key, .. } if key == folder_key))
    }

    pub fn has_text(&self, file_key: &str) -> bool {
        self.waiting
            .iter()
            .chain(&self.current)
            .any(|write| write.is_text_of(file_key))
    }

    pub fn unwritten_text(&self, file_key: &str) -> Option<&Option<String>> {
        self.unwritten().find_map(|write| match write {
            Write::Text { key, text, .. } if key == file_key => Some(text),
            _ => None,
        })
    }

    pub fn unwritten_class_settings(&self, folder_key: &str) -> Option<&ClassSettings> {
        self.unwritten().find_map(|write| match write {
            Write::ClassSettings { key, settings, .. } if key == folder_key => Some(settings),
            _ => None,
        })
    }

    pub fn unwritten_elapsed(&self, folder_key: &str) -> u64 {
        let waiting = self.waiting.iter().find_map(|write| match write {
            Write::Elapsed {
                key, milliseconds, ..
            } if key == folder_key => Some(*milliseconds),
            _ => None,
        });
        let failed = self.failed_elapsed.get(folder_key).copied();
        waiting.unwrap_or(0).saturating_add(failed.unwrap_or(0))
    }

    pub fn is_writing_elapsed(&self, folder_key: &str) -> bool {
        matches!(&self.current, Some(Write::Elapsed { key, .. }) if key == folder_key)
    }

    pub fn elapsed_started(&self) -> u64 {
        self.elapsed_started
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

    fn unwritten(&self) -> impl Iterator<Item = &Write> {
        self.waiting.iter().chain(&self.current).chain(&self.failed)
    }
}
