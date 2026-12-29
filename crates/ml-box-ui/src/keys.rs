#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;
use ml_files::ClassSettings;

use crate::classes::{Classes, Reading};
use crate::gesture::{Action, CharacterKeys};

/// The keys that do something else here or in the main window, so they cannot be
/// shortcuts. A class with one of them as its name can still be typed.
pub const TAKEN_KEYS: [char; 4] = ['g', 'h', 'i', 'u'];

/// `None` leaves the key to the main window.
pub fn action(key: &Keystroke, classes: &Classes, characters: CharacterKeys) -> Option<Action> {
    let modifiers = key.modifiers;
    if modifiers.alt || modifiers.platform {
        return None;
    }
    let name = key.key.to_ascii_lowercase();
    if modifiers.control {
        return match name.as_str() {
            "z" if !modifiers.shift => Some(Action::Undo),
            "y" if !modifiers.shift => Some(Action::Redo),
            "t" if !modifiers.shift && characters != CharacterKeys::None => {
                Some(Action::ToggleCharacters)
            }
            _ => None,
        };
    }
    if characters == CharacterKeys::On
        && let Some(action) = character(&name, classes)
    {
        return Some(action);
    }
    match name.as_str() {
        "escape" => Some(Action::Leave),
        "g" => Some(Action::ToggleCrosshair),
        "h" => Some(Action::NextVisibility),
        "u" => Some(Action::Clear),
        "delete" | "backspace" => Some(Action::Delete),
        "up" => Some(Action::SelectPrevious),
        "down" => Some(Action::SelectNext),
        // Before the other letters, because the user chose these keys.
        name => match shortcut_class(name, &classes.settings) {
            Some(class) => Some(Action::SetClass(class)),
            None => (name == "e").then_some(Action::ToggleErasing),
        },
    }
}

/// `None` when the key has no character, or no class has it as its name.
fn character(name: &str, classes: &Classes) -> Option<Action> {
    let is_character = matches!(name.as_bytes(), [b'a'..=b'z' | b'0'..=b'9']);
    if !is_character {
        return None;
    }
    if classes.names_read != Reading::Done {
        // Otherwise the user could mean the class `u` and clear the image.
        return Some(Action::Nothing);
    }
    let mut names = classes.names.iter();
    let class = names.position(|other| other.eq_ignore_ascii_case(name))?;
    Some(Action::SetClass(u32::try_from(class).ok()?))
}

/// The lowest class when several have the key.
fn shortcut_class(name: &str, classes: &ClassSettings) -> Option<u32> {
    let mut chars = name.chars();
    let key = chars.next().filter(|key| !TAKEN_KEYS.contains(key))?;
    if chars.next().is_some() {
        return None;
    }
    let mut shortcuts = classes.shortcuts.iter();
    shortcuts
        .find(|(_, set)| **set == key)
        .map(|(class, _)| *class)
}
