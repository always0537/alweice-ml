use super::*;

#[track_caller]
fn assert_action(key: &'static str, expected: Option<Action>) {
    assert_eq!(action(&Keystroke::parse(key).unwrap()), expected, "{key}");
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
