//! The classes of a folder and what the user set for them.

use std::path::Path;

use ml_files::ClassSettings;
use ml_label::{REDACT, parse_class_names};
use ml_session::Saver;

use crate::texts;

const CLASSES_FILE: &str = "class.name";

/// Until they are read there are no names, and nothing is set.
#[derive(Default)]
pub struct Classes {
    /// In the order of their numbers.
    pub names: Vec<String>,
    pub names_read: Reading,
    pub settings: ClassSettings,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reading {
    #[default]
    Waiting,
    Failed,
    /// Also when there is no file.
    Done,
}

impl Classes {
    /// Reads files, so it belongs in the background.
    pub fn read(root: &Path, saver: &Saver) -> Self {
        let text = saver.read(&root.join(CLASSES_FILE));
        Self {
            names_read: match text {
                Ok(_) => Reading::Done,
                Err(_) => Reading::Failed,
            },
            names: parse_class_names(&text.ok().flatten().unwrap_or_default()),
            settings: saver.read_class_settings(root).unwrap_or_default(),
        }
    }

    /// `None` for a class that is not in the list.
    pub fn name(&self, class: u32) -> Option<&str> {
        if class == REDACT {
            return Some(texts::REDACT);
        }
        self.names.get(class as usize).map(String::as_str)
    }

    pub fn is_disabled(&self, name: &str) -> bool {
        self.settings.disabled.iter().any(|other| other == name)
    }
}
