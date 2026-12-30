#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use gpui_kit::Keystroke;

use crate::keys::{Command, KeyProblem, Keys, check, fixed_key, has_modifier, without_alt_gr};

pub struct Draft {
    keys: BTreeMap<Command, String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Pressed {
    Nothing,
    Refused(KeyProblem),
    Chosen,
}

impl Draft {
    pub fn new(keys: &Keys) -> Self {
        let keys = Command::ALL.map(|command| (command, keys.key(command).to_string()));
        Self { keys: keys.into() }
    }

    pub fn key(&self, command: Command) -> &str {
        &self.keys[&command]
    }

    pub fn press(&mut self, command: Command, key: &Keystroke) -> Pressed {
        let key = &without_alt_gr(key);
        if key.is_modifier_key() || key.key.is_empty() {
            return Pressed::Nothing;
        }
        if has_modifier(key) {
            return Pressed::Refused(KeyProblem::NotSingle);
        }
        let name = key.key.to_ascii_lowercase();
        if let Some(fixed) = fixed_key(&name) {
            return Pressed::Refused(KeyProblem::Fixed(fixed));
        }
        self.keys.insert(command, name);
        Pressed::Chosen
    }

    pub fn is_default(&self, command: Command) -> bool {
        self.key(command) == command.default_key()
    }

    pub fn reset(&mut self, command: Command) {
        self.keys.insert(command, command.default_key().to_string());
    }

    pub fn reset_all(&mut self) {
        for command in Command::ALL {
            self.reset(command);
        }
    }

    pub fn problems(&self) -> BTreeMap<Command, KeyProblem> {
        check(&self.keys).into_iter().collect()
    }

    pub fn is_changed(&self, now: &Keys) -> bool {
        self.keys
            .iter()
            .any(|(command, key)| now.key(*command) != key)
    }

    pub fn can_save(&self, now: &Keys) -> bool {
        self.is_changed(now) && check(&self.keys).is_empty()
    }

    pub fn shortcuts(&self) -> BTreeMap<String, String> {
        self.keys
            .iter()
            .filter(|(command, _)| !self.is_default(**command))
            .map(|(command, key)| (command.id().to_string(), key.clone()))
            .collect()
    }
}
