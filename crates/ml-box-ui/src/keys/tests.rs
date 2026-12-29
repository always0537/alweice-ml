use super::*;

fn action_of(key: &'static str) -> Option<Action> {
    action_with(&[], key)
}

fn action_with(shortcuts: &[(u32, char)], key: &'static str) -> Option<Action> {
    let classes = ClassSettings {
        disabled: vec!["car".to_string()],
        shortcuts: shortcuts.iter().copied().collect(),
    };
    action(&Keystroke::parse(key).unwrap(), &classes)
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
        assert_eq!(
            action(&stroke, &ClassSettings::default()),
            Some(expected),
            "{key}"
        );
        stroke.modifiers.shift = true;
        assert_eq!(
            action(&stroke, &ClassSettings::default()),
            Some(expected),
            "shift {key}"
        );
        stroke.key = key.to_ascii_uppercase();
        assert_eq!(
            action(&stroke, &ClassSettings::default()),
            Some(expected),
            "upper case {key}"
        );
        for modifier in ["ctrl", "alt"] {
            let mut stroke = Keystroke::parse(key).unwrap();
            stroke.modifiers.control = modifier == "ctrl";
            stroke.modifiers.alt = modifier == "alt";
            assert_eq!(
                action(&stroke, &ClassSettings::default()),
                None,
                "{modifier} {key}"
            );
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

#[test]
fn the_shortcuts_of_the_classes_work_with_shift_but_not_with_others() {
    let shortcuts = [(0, 'a'), (3, '7'), (9999, 'r')];
    for (key, class) in [("a", 0), ("shift-a", 0), ("7", 3), ("r", 9999)] {
        let action = action_with(&shortcuts, key);
        assert_eq!(action, Some(Action::SetClass(class)), "{key}");
    }
    for key in ["ctrl-a", "alt-a", "b", "1"] {
        assert_eq!(action_with(&shortcuts, key), None, "{key}");
    }
}

#[test]
fn a_shortcut_goes_before_erasing_but_not_before_the_taken_keys() {
    let erase = action_with(&[(2, 'e')], "e");
    assert_eq!(erase, Some(Action::SetClass(2)));
    let taken = [(0, 'g'), (1, 'h'), (2, 'i'), (3, 'u')];
    for (key, expected) in [
        ("g", Some(Action::ToggleCrosshair)),
        ("h", Some(Action::NextVisibility)),
        ("i", None),
        ("u", Some(Action::Clear)),
    ] {
        assert_eq!(action_with(&taken, key), expected, "{key}");
    }
}

#[test]
fn the_lowest_class_gets_a_shared_shortcut() {
    let shortcuts = [(9999, 'a'), (5, 'a'), (3, 'a')];
    assert_eq!(action_with(&shortcuts, "a"), Some(Action::SetClass(3)));
}
