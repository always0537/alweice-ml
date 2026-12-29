use super::*;

fn action_of(key: &'static str) -> Option<Action> {
    action(&Keystroke::parse(key).unwrap())
}

const SINGLE_KEYS: [(&str, Action); 9] = [
    ("escape", Action::Leave),
    ("g", Action::ToggleCrosshair),
    ("h", Action::NextVisibility),
    ("u", Action::Clear),
    ("delete", Action::Delete),
    ("backspace", Action::Delete),
    ("up", Action::SelectPrevious),
    ("down", Action::SelectNext),
    ("e", Action::ToggleErasing),
];

#[test]
fn single_keys_also_work_with_shift_but_not_with_others() {
    for (key, expected) in SINGLE_KEYS {
        let mut stroke = Keystroke::parse(key).unwrap();
        assert_eq!(action(&stroke), Some(expected), "{key}");
        stroke.modifiers.shift = true;
        assert_eq!(action(&stroke), Some(expected), "shift {key}");
        stroke.key = key.to_ascii_uppercase();
        assert_eq!(action(&stroke), Some(expected), "upper case {key}");
        for modifier in ["ctrl", "alt"] {
            let mut stroke = Keystroke::parse(key).unwrap();
            stroke.modifiers.control = modifier == "ctrl";
            stroke.modifiers.alt = modifier == "alt";
            assert_eq!(action(&stroke), None, "{modifier} {key}");
        }
    }
}

#[test]
fn undo_and_redo_need_ctrl() {
    assert_eq!(action_of("ctrl-z"), Some(Action::Undo));
    assert_eq!(action_of("ctrl-y"), Some(Action::Redo));
    for key in ["z", "y", "alt-z", "ctrl-alt-z", "ctrl-shift-z"] {
        assert_eq!(action_of(key), None, "{key}");
    }
}

#[test]
fn other_keys_are_for_the_main_window() {
    for key in [
        "i", "[", "]", "left", "right", "home", "ctrl-o", "ctrl-f", "1",
    ] {
        assert_eq!(action_of(key), None, "{key}");
    }
}
