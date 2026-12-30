#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;
use ml_ui::keys::{Command, Keys};

use crate::board::Action;

/// `None` leaves the key to the main window.
pub fn action(key: &Keystroke, keys: &Keys) -> Option<Action> {
    let modifiers = key.modifiers;
    if modifiers.alt || modifiers.platform {
        return None;
    }
    if !modifiers.control {
        return (keys.command(key) == Some(Command::Clear)).then_some(Action::Clear);
    }
    match key.key.to_ascii_lowercase().as_str() {
        "z" if !modifiers.shift => Some(Action::Undo),
        "y" if !modifiers.shift => Some(Action::Redo),
        _ => None,
    }
}
