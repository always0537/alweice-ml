//! The class settings while the user changes them.

#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;
use ml_files::ClassSettings;

use ml_ui::keys::{Command, Keys, fixed_key, without_alt_gr};

use crate::keys::is_free;

pub struct Draft {
    /// The classes in the order of their numbers.
    names: Vec<String>,
    /// Also what belongs to classes that are not in the list. It stays.
    settings: ClassSettings,
    /// The keys of the commands.
    keys: Keys,
    /// The class that did not get the last key, and that key.
    refused: Option<(u32, char)>,
}

/// What the user should know about the shortcut of a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The class did not get the key.
    Refused(User),
    /// The key is in the file, but it does not choose the class.
    NoEffect(User),
    /// The class has the key, so the command does not have it any more.
    Replaces(Command),
}

/// What else a key is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum User {
    /// One of the keys that are always the same.
    Fixed(&'static str),
    Command(Command),
}

impl Draft {
    pub fn new(names: Vec<String>, settings: ClassSettings, keys: Keys) -> Self {
        Self {
            names,
            settings,
            keys,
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

    pub fn problem(&self, class: u32) -> Option<Problem> {
        if let Some((_, key)) = self.refused.filter(|(refused, _)| *refused == class) {
            return self.user(key).map(Problem::Refused);
        }
        let key = self.shortcut(class)?;
        match self.user(key)? {
            User::Command(command) if is_free(key, &self.keys) => Some(Problem::Replaces(command)),
            user => Some(Problem::NoEffect(user)),
        }
    }

    fn user(&self, key: char) -> Option<User> {
        let name = key.to_string();
        if let Some(command) = self.keys.user_of(&name) {
            return Some(User::Command(command));
        }
        if is_free(key, &self.keys) {
            return None;
        }
        fixed_key(&name).map(User::Fixed)
    }

    /// Returns whether the key was one for the shortcut of the class.
    pub fn press(&mut self, class: u32, key: &Keystroke) -> bool {
        let key = &without_alt_gr(key);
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
        if !is_free(key, &self.keys) {
            self.refused = Some((class, key));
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
