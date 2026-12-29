#[cfg(test)]
mod tests;

use gpui_kit::Keystroke;

use crate::gesture::Action;

/// `None` leaves the key to the main window.
pub fn action(key: &Keystroke) -> Option<Action> {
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
        "e" => Some(Action::ToggleErasing),
        _ => None,
    }
}
