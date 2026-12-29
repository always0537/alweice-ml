#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;
use ml_files::ClassSettings;

use crate::gesture::Action;

/// The keys that always do something else, here or in the main window.
pub const TAKEN_KEYS: [char; 4] = ['g', 'h', 'i', 'u'];

/// `None` leaves the key to the main window.
pub fn action(key: &Keystroke, classes: &ClassSettings) -> Option<Action> {
    let modifiers = key.modifiers;
    if modifiers.alt || modifiers.platform {
        return None;
    }
    let name = key.key.to_ascii_lowercase();
    if modifiers.control {
        return match name.as_str() {
            "z" if !modifiers.shift => Some(Action::Undo),
            "y" if !modifiers.shift => Some(Action::Redo),
            _ => None,
        };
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
        name => match shortcut_class(name, classes) {
            Some(class) => Some(Action::SetClass(class)),
            None => (name == "e").then_some(Action::ToggleErasing),
        },
    }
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
