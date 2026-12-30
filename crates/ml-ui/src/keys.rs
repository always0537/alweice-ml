#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use gpui_kit::{App, Global, Keystroke};

use crate::texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Command {
    Previous,
    Next,
    Brighter,
    Darker,
    PreviousBox,
    NextBox,
    Clear,
    Erase,
}

impl Command {
    pub const ALL: [Self; 8] = [
        Self::Previous,
        Self::Next,
        Self::Brighter,
        Self::Darker,
        Self::PreviousBox,
        Self::NextBox,
        Self::Clear,
        Self::Erase,
    ];

    /// Saved in the settings, so it must never change.
    pub fn id(self) -> &'static str {
        match self {
            Self::Previous => "prev",
            Self::Next => "next",
            Self::Brighter => "brightUp",
            Self::Darker => "brightDown",
            Self::PreviousBox => "boxPrev",
            Self::NextBox => "boxNext",
            Self::Clear => "clear",
            Self::Erase => "erase",
        }
    }

    pub fn default_key(self) -> &'static str {
        match self {
            Self::Previous => "left",
            Self::Next => "right",
            Self::Brighter => "]",
            Self::Darker => "[",
            Self::PreviousBox => "up",
            Self::NextBox => "down",
            Self::Clear => "u",
            Self::Erase => "e",
        }
    }

    pub fn label(self) -> &'static str {
        texts::command(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys(BTreeMap<Command, String>);

impl Global for Keys {}

impl Default for Keys {
    fn default() -> Self {
        let keys = Command::ALL.map(|command| (command, command.default_key().to_string()));
        Self(keys.into())
    }
}

impl Keys {
    pub fn new(shortcuts: &BTreeMap<String, String>) -> Self {
        let mut keys = Self::default();
        for (command, key) in &mut keys.0 {
            if let Some(chosen) = shortcuts.get(command.id()) {
                *key = chosen.to_ascii_lowercase();
            }
        }
        if check(&keys.0).is_empty() {
            keys
        } else {
            Self::default()
        }
    }

    pub fn current(cx: &App) -> &Self {
        static DEFAULT: LazyLock<Keys> = LazyLock::new(Keys::default);
        cx.try_global().unwrap_or(&DEFAULT)
    }

    pub fn key(&self, command: Command) -> &str {
        &self.0[&command]
    }

    pub fn command(&self, key: &Keystroke) -> Option<Command> {
        if has_modifier(key) {
            return None;
        }
        self.user_of(&key.key.to_ascii_lowercase())
    }

    pub fn user_of(&self, key: &str) -> Option<Command> {
        let mut keys = self.0.iter();
        keys.find(|(_, own)| *own == key)
            .map(|(command, _)| *command)
    }
}

pub fn set_keys(keys: Keys, cx: &mut App) {
    cx.set_global(keys);
    cx.refresh_windows();
}

/// Windows reports AltGr as Ctrl and Alt, and some keyboards need it to type `[` or `]`.
pub fn without_alt_gr(key: &Keystroke) -> Keystroke {
    let modifiers = key.modifiers;
    let is_alt_gr = modifiers.control && modifiers.alt && !modifiers.platform;
    let mut typed = key.key_char.iter().flat_map(|text| text.chars());
    match (typed.next(), typed.next()) {
        (Some(typed), None) if is_alt_gr => Keystroke {
            key: if typed.is_whitespace() {
                "space".to_string()
            } else {
                typed.to_lowercase().collect()
            },
            ..Default::default()
        },
        _ => key.clone(),
    }
}

pub fn has_modifier(key: &Keystroke) -> bool {
    let modifiers = key.modifiers;
    modifiers.control || modifiers.alt || modifiers.platform
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyProblem {
    Fixed(&'static str),
    Used(Vec<Command>),
    NotSingle,
}

pub fn check(keys: &BTreeMap<Command, String>) -> Vec<(Command, KeyProblem)> {
    let problem = |command: Command, key: &str| {
        if !is_single(key) {
            return Some(KeyProblem::NotSingle);
        }
        if let Some(fixed) = fixed_key(key) {
            return Some(KeyProblem::Fixed(fixed));
        }
        let others: Vec<_> = keys
            .iter()
            .filter(|(other, own)| **other != command && *own == key)
            .map(|(other, _)| *other)
            .collect();
        (!others.is_empty()).then_some(KeyProblem::Used(others))
    };
    keys.iter()
        .filter_map(|(command, key)| Some((*command, problem(*command, key)?)))
        .collect()
}

fn is_single(key: &str) -> bool {
    let is_modifier = matches!(key, "shift" | "control" | "alt" | "platform" | "function");
    !key.is_empty() && !is_modifier && (key == "-" || !key.contains('-'))
}

pub const FIXED_KEYS: &[&str] = &[
    "home",
    "end",
    "delete",
    "backspace",
    "escape",
    "enter",
    "tab",
    "space",
    "g",
    "h",
    "i",
    "f",
    "ctrl-z",
    "ctrl-y",
    "ctrl-f",
    "ctrl-o",
    "ctrl-t",
];

pub fn fixed_key(key: &str) -> Option<&'static str> {
    FIXED_KEYS.iter().copied().find(|fixed| *fixed == key)
}

pub fn fixed_label(key: &str) -> Option<&'static str> {
    fixed_key(key).and_then(texts::fixed_key)
}

pub fn key_text(key: &str) -> String {
    if let Some((modifier, key)) = key.split_once('-').filter(|(first, _)| !first.is_empty()) {
        return format!("{}+{}", key_text(modifier), key_text(key));
    }
    let text = match key {
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "escape" => "Esc",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        _ => {
            let mut chars = key.chars();
            let first = chars.next().map(|first| first.to_ascii_uppercase());
            return first.into_iter().chain(chars).collect();
        }
    };
    text.to_string()
}
