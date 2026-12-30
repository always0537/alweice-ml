use super::*;

#[track_caller]
fn assert_action(key: &'static str, expected: Option<Action>) {
    let action = action(&Keystroke::parse(key).unwrap(), &Keys::default());
    assert_eq!(action, expected, "{key}");
}

#[test]
fn keys_of_the_mode() {
    for (key, expected) in [
        ("ctrl-z", Action::Undo),
        ("ctrl-y", Action::Redo),
        ("u", Action::Clear),
        ("shift-u", Action::Clear),
    ] {
        assert_action(key, Some(expected));
    }
}

#[test]
fn other_keys_are_for_the_main_window() {
    for key in [
        "delete",
        "f",
        "g",
        "h",
        "i",
        "z",
        "y",
        "ctrl-u",
        "alt-u",
        "ctrl-shift-z",
        "ctrl-shift-y",
        "ctrl-alt-z",
        "left",
        "right",
    ] {
        assert_action(key, None);
    }
}

#[test]
fn another_key_can_clear() {
    let keys = Keys::new(&[("clear".to_string(), "d".to_string())].into());
    for (key, expected) in [("d", Some(Action::Clear)), ("u", None)] {
        let action = action(&Keystroke::parse(key).unwrap(), &keys);
        assert_eq!(action, expected, "{key}");
    }
}
