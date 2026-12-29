//! The classes of a folder and what the user set for them.

#[cfg(test)]
mod tests;

use std::io;
use std::path::{Path, PathBuf};

use ml_files::ClassSettings;
use ml_label::{REDACT, append_class_name, parse_class_names};
use ml_session::Saver;

use crate::texts;

const CLASSES_FILE: &str = "class.name";

pub fn classes_file(root: &Path) -> PathBuf {
    root.join(CLASSES_FILE)
}

/// Until they are read there are no names, and nothing is set.
#[derive(Default)]
pub struct Classes {
    /// In the order of their numbers.
    pub names: Vec<String>,
    pub names_read: Reading,
    pub settings: ClassSettings,
    pub settings_read: Reading,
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
        let text = saver.read(&classes_file(root));
        let settings = saver.read_class_settings(root);
        Self {
            names_read: reading(&text),
            names: parse_class_names(&text.ok().flatten().unwrap_or_default()),
            settings_read: reading(&settings),
            settings: settings.unwrap_or_default(),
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

fn reading<T>(result: &io::Result<T>) -> Reading {
    match result {
        Ok(_) => Reading::Done,
        Err(_) => Reading::Failed,
    }
}

#[derive(Debug, PartialEq)]
pub struct Added {
    /// All of them, with the new one.
    pub names: Vec<String>,
    pub class: u32,
    /// `None` when somebody else has added the class already.
    pub text: Option<String>,
}

/// `text` is what the file says now, and `known` are the names that were read
/// from it before. `None` when they are not at its start any more: the numbers
/// in the labels would mean other classes then.
pub fn add_class(text: &str, known: &[String], name: &str) -> Option<Added> {
    let mut names = parse_class_names(text);
    if !names.starts_with(known) {
        return None;
    }
    let wanted = name.to_lowercase();
    let same = names
        .iter()
        .position(|other| other.to_lowercase() == wanted);
    let text = same.is_none().then(|| {
        names.push(name.to_string());
        append_class_name(text, name)
    });
    let class = same.unwrap_or(names.len() - 1);
    Some(Added {
        class: u32::try_from(class).ok()?,
        names,
        text,
    })
}
