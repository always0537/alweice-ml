//! The class settings while the user changes them.

#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;
use ml_files::ClassSettings;

use crate::keys::TAKEN_KEYS;

pub struct Draft {
    /// The classes in the order of their numbers.
    names: Vec<String>,
    /// Also what belongs to classes that are not in the list. It stays.
    settings: ClassSettings,
    /// The class that did not get the last key, because the key is taken.
    refused: Option<u32>,
}

impl Draft {
    pub fn new(names: Vec<String>, settings: ClassSettings) -> Self {
        Self {
            names,
            settings,
            refused: None,
        }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn settings(&self) -> &ClassSettings {
        &self.settings
    }

    pub fn is_enabled(&self, name: &str) -> bool {
        !self.settings.disabled.iter().any(|other| other == name)
    }

    pub fn set_enabled(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.settings.disabled.retain(|other| other != name);
        } else if self.is_enabled(name) {
            self.settings.disabled.push(name.to_string());
        }
    }

    pub fn set_all_enabled(&mut self, enabled: bool) {
        for name in self.names.clone() {
            self.set_enabled(&name, enabled);
        }
    }

    pub fn shortcut(&self, class: u32) -> Option<char> {
        self.settings.shortcuts.get(&class).copied()
    }

    /// Whether the key of the class, or the one that it just did not get, does
    /// something else.
    pub fn is_taken(&self, class: u32) -> bool {
        let shortcut = self.shortcut(class);
        self.refused == Some(class) || shortcut.is_some_and(|key| TAKEN_KEYS.contains(&key))
    }

    /// Returns whether the key was one for the shortcut of the class.
    pub fn press(&mut self, class: u32, key: &Keystroke) -> bool {
        let modifiers = key.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return false;
        }
        let name = key.key.to_ascii_lowercase();
        if matches!(name.as_str(), "backspace" | "delete") {
            self.settings.shortcuts.remove(&class);
            self.refused = None;
            return true;
        }
        let mut chars = name.chars();
        let (Some(key), None) = (chars.next(), chars.next()) else {
            return false;
        };
        if !key.is_ascii_lowercase() && !key.is_ascii_digit() {
            return false;
        }
        if TAKEN_KEYS.contains(&key) {
            self.refused = Some(class);
            return true;
        }
        self.settings.shortcuts.retain(|_, other| *other != key);
        self.settings.shortcuts.insert(class, key);
        self.refused = None;
        true
    }
}

/// The class for new boxes once the settings were read or changed. A disabled class is
/// replaced by the first one that is not, or by 0 when there is none.
pub fn drawing_class(class: u32, names: &[String], settings: &ClassSettings) -> u32 {
    let is_enabled = |name: &String| !settings.disabled.contains(name);
    if names.get(class as usize).is_none_or(is_enabled) {
        return class;
    }
    (0..)
        .zip(names)
        .find(|(_, name)| is_enabled(name))
        .map_or(0, |(class, _)| class)
}
