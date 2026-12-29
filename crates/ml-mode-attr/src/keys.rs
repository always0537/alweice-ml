#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;

use crate::board::Action;

/// `None` leaves the key to the main window.
pub fn action(key: &Keystroke) -> Option<Action> {
    let modifiers = key.modifiers;
    if modifiers.alt || modifiers.platform {
        return None;
    }
    let name = key.key.to_ascii_lowercase();
    match (name.as_str(), modifiers.control, modifiers.shift) {
        ("z", true, false) => Some(Action::Undo),
        ("y", true, false) => Some(Action::Redo),
        ("u", false, _) => Some(Action::Clear),
        _ => None,
    }
}
