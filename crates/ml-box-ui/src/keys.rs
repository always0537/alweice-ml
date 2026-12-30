#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;
use ml_files::ClassSettings;
use ml_ui::keys::{Command, Keys};

use crate::classes::{Classes, Reading};
use crate::gesture::{Action, CharacterKeys};

/// `None` leaves the key to the main window.
pub fn action(
    key: &Keystroke,
    classes: &Classes,
    characters: CharacterKeys,
    keys: &Keys,
) -> Option<Action> {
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
        "escape" => return Some(Action::Leave),
        "g" => return Some(Action::ToggleCrosshair),
        "h" => return Some(Action::NextVisibility),
        "delete" | "backspace" => return Some(Action::Delete),
        "i" => return None,
        _ => {}
    }
    let command = keys.command(key);
    match command {
        Some(Command::Clear) => return Some(Action::Clear),
        Some(Command::PreviousBox) => return Some(Action::SelectPrevious),
        Some(Command::NextBox) => return Some(Action::SelectNext),
        Some(Command::Previous | Command::Next | Command::Brighter | Command::Darker) => {
            return None;
        }
        Some(Command::Erase) | None => {}
    }
    // Before the erasing, so that a class can have its key.
    match shortcut_class(&name, &classes.settings) {
        Some(class) => Some(Action::SetClass(class)),
        None => (command == Some(Command::Erase)).then_some(Action::ToggleErasing),
    }
}

/// The key when it is pressed alone.
pub fn keystroke(key: impl ToString) -> Keystroke {
    Keystroke {
        key: key.to_string(),
        ..Default::default()
    }
}

/// Whether a class can have the key as its shortcut.
pub fn is_free(key: char, keys: &Keys) -> bool {
    let classes = Classes {
        settings: ClassSettings {
            shortcuts: [(0, key)].into(),
            ..Default::default()
        },
        ..Default::default()
    };
    action(&keystroke(key), &classes, CharacterKeys::None, keys) == Some(Action::SetClass(0))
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
    let key = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let mut shortcuts = classes.shortcuts.iter();
    shortcuts
        .find(|(_, set)| **set == key)
        .map(|(class, _)| *class)
}
