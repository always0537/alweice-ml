use super::*;

fn action_of(key: &'static str) -> Option<Action> {
    action_with(&[], key)
}

fn action_with(shortcuts: &[(u32, char)], key: &'static str) -> Option<Action> {
    let classes = classes(&[], shortcuts);
    pressed(key, &classes, CharacterKeys::None)
}

fn classes(names: &[&str], shortcuts: &[(u32, char)]) -> Classes {
    Classes {
        names: names.iter().map(|name| name.to_string()).collect(),
        names_read: Reading::Done,
        settings: ClassSettings {
            disabled: vec!["car".to_string()],
            shortcuts: shortcuts.iter().copied().collect(),
        },
        settings_read: Reading::Done,
    }
}

fn pressed(key: &'static str, classes: &Classes, characters: CharacterKeys) -> Option<Action> {
    action(
        &Keystroke::parse(key).unwrap(),
        classes,
        characters,
        &Keys::default(),
    )
}

fn stroke(key: impl ToString) -> Keystroke {
    Keystroke {
        key: key.to_string(),
        ..Default::default()
    }
}

fn typed(key: &'static str, classes: &Classes) -> Option<Action> {
    pressed(key, classes, CharacterKeys::On)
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
            action(
                &stroke,
                &Classes::default(),
                CharacterKeys::None,
                &Keys::default()
            ),
            Some(expected),
            "{key}"
        );
        stroke.modifiers.shift = true;
        assert_eq!(
            action(
                &stroke,
                &Classes::default(),
                CharacterKeys::None,
                &Keys::default()
            ),
            Some(expected),
            "shift {key}"
        );
        stroke.key = key.to_ascii_uppercase();
        assert_eq!(
            action(
                &stroke,
                &Classes::default(),
                CharacterKeys::None,
                &Keys::default()
            ),
            Some(expected),
            "upper case {key}"
        );
        for modifier in ["ctrl", "alt"] {
            let mut stroke = Keystroke::parse(key).unwrap();
            stroke.modifiers.control = modifier == "ctrl";
            stroke.modifiers.alt = modifier == "alt";
            assert_eq!(
                action(
                    &stroke,
                    &Classes::default(),
                    CharacterKeys::None,
                    &Keys::default()
                ),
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

#[test]
fn a_character_chooses_the_first_class_with_its_name() {
    let classes = classes(&["car", "A", "7", "a"], &[]);
    for (key, class) in [("a", 1), ("shift-a", 1), ("7", 2)] {
        let expected = Some(Action::SetClass(class));
        assert_eq!(typed(key, &classes), expected, "{key}");
    }
    for key in ["c", "ctrl-a", "alt-a", "win-a"] {
        assert_eq!(typed(key, &classes), None, "{key}");
    }
}

#[test]
fn characters_go_before_the_other_single_keys() {
    let names = ["g", "h", "i", "u", "e", "z", "t"];
    let classes = classes(&names, &[]);
    for (class, key) in (0..).zip(names) {
        let expected = Some(Action::SetClass(class));
        assert_eq!(typed(key, &classes), expected, "{key}");
    }
    assert_eq!(typed("ctrl-z", &classes), Some(Action::Undo));
    assert_eq!(typed("ctrl-t", &classes), Some(Action::ToggleCharacters));
    for key in ["alt-u", "ctrl-shift-t", "ctrl-alt-t"] {
        assert_eq!(typed(key, &classes), None, "{key}");
    }
}

const TAKEN_AS_SHORTCUTS: [(u32, char); 4] = [(0, 'g'), (1, 'h'), (2, 'i'), (3, 'u')];

/// The keys as they are when no class has their character.
#[track_caller]
fn assert_no_class_is_typed(names: &[&str]) {
    let own = [
        ("g", Action::ToggleCrosshair),
        ("h", Action::NextVisibility),
    ];
    for shortcuts in [&[][..], &TAKEN_AS_SHORTCUTS] {
        let classes = classes(names, shortcuts);
        for (key, expected) in own {
            assert_eq!(typed(key, &classes), Some(expected), "{key}");
        }
        assert_eq!(typed("u", &classes), Some(Action::Clear));
        assert_eq!(typed("e", &classes), Some(Action::ToggleErasing));
        for key in ["i", "q", "7"] {
            assert_eq!(typed(key, &classes), None, "{key}");
        }
    }
    let classes = classes(names, &[(5, 'e'), (6, 'q')]);
    assert_eq!(typed("e", &classes), Some(Action::SetClass(5)));
    assert_eq!(typed("q", &classes), Some(Action::SetClass(6)));
}

#[test]
fn a_character_without_a_class_is_another_key() {
    assert_no_class_is_typed(&["car", "A"]);
}

#[test]
fn a_folder_without_classes_has_no_characters() {
    assert_no_class_is_typed(&[]);
}

#[test]
fn a_character_goes_before_a_shortcut() {
    let classes = classes(&["car", "a"], &[(0, 'a')]);
    assert_eq!(typed("a", &classes), Some(Action::SetClass(1)));
}

#[test]
fn characters_do_nothing_until_the_classes_are_read() {
    for names_read in [Reading::Waiting, Reading::Failed] {
        let classes = Classes {
            names_read,
            ..classes(&[], &[(0, 'a'), (1, 'e'), (2, '7')])
        };
        for key in ('a'..='z').chain('0'..='9') {
            let action = action(&stroke(key), &classes, CharacterKeys::On, &Keys::default());
            assert_eq!(action, Some(Action::Nothing), "{names_read:?} {key}");
        }
        for (key, expected) in [
            ("escape", Action::Leave),
            ("ctrl-z", Action::Undo),
            ("ctrl-t", Action::ToggleCharacters),
            ("delete", Action::Delete),
            ("up", Action::SelectPrevious),
            ("down", Action::SelectNext),
        ] {
            assert_eq!(typed(key, &classes), Some(expected), "{names_read:?} {key}");
        }
        for key in ["[", "]"] {
            assert_eq!(typed(key, &classes), None, "{names_read:?} {key}");
        }
    }
}

#[test]
fn a_pause_makes_every_key_what_it_is_without_characters() {
    let others = [
        "escape",
        "delete",
        "backspace",
        "up",
        "down",
        "left",
        "right",
        "[",
        "]",
        "!",
        "enter",
    ];
    let letters_and_digits = ('a'..='z').chain('0'..='9').map(stroke);
    let mut keys = Vec::new();
    for key in letters_and_digits.chain(others.map(stroke)) {
        for modifier in ["", "shift", "ctrl", "alt"] {
            let mut key = key.clone();
            key.modifiers.shift = modifier == "shift";
            key.modifiers.control = modifier == "ctrl";
            key.modifiers.alt = modifier == "alt";
            keys.push(key);
        }
    }
    keys.retain(|key| !(key.key == "t" && key.modifiers.control));
    let names = ["car", "A", "7", "u", "e"];
    for names_read in [Reading::Waiting, Reading::Failed, Reading::Done] {
        let classes = Classes {
            names_read,
            ..classes(&names, &[(0, 'b'), (1, '7'), (2, 'e'), (3, 'u')])
        };
        for key in &keys {
            assert_eq!(
                action(key, &classes, CharacterKeys::Paused, &Keys::default()),
                action(key, &classes, CharacterKeys::None, &Keys::default()),
                "{names_read:?} {key:?}"
            );
        }
        assert_eq!(
            pressed("ctrl-t", &classes, CharacterKeys::Paused),
            Some(Action::ToggleCharacters)
        );
    }
}

#[test]
fn without_characters_there_is_nothing_to_type_or_pause() {
    let classes = classes(&["car", "A"], &[]);
    for key in ["ctrl-t", "a"] {
        assert_eq!(pressed(key, &classes, CharacterKeys::None), None, "{key}");
    }
}

#[test]
fn other_keys_are_no_characters() {
    let names = ["!", "enter", "f1", "車"];
    let done = classes(&names, &[]);
    for key in names {
        for classes in [&done, &Classes::default()] {
            let action = action(&stroke(key), classes, CharacterKeys::On, &Keys::default());
            assert_eq!(action, None, "{key}");
        }
    }
}

/// Every command that the modes with boxes know has another key.
fn chosen_keys() -> Keys {
    let shortcuts = [
        ("next", "d"),
        ("prev", "a"),
        ("brightUp", "p"),
        ("brightDown", "o"),
        ("boxPrev", "w"),
        ("boxNext", "s"),
        ("clear", "x"),
        ("erase", "r"),
    ];
    let shortcuts = shortcuts.map(|(id, key)| (id.to_string(), key.to_string()));
    Keys::new(&shortcuts.into())
}

#[test]
fn chosen_keys_replace_the_defaults() {
    let keys = chosen_keys();
    let classes = classes(&["car"], &[(4, 'u'), (5, 'd'), (6, 'x'), (7, 'g')]);
    for characters in [
        CharacterKeys::None,
        CharacterKeys::On,
        CharacterKeys::Paused,
    ] {
        for (key, expected) in [
            ("ctrl-z", Some(Action::Undo)),
            ("ctrl-y", Some(Action::Redo)),
            ("ctrl-x", None),
            ("escape", Some(Action::Leave)),
            ("g", Some(Action::ToggleCrosshair)),
            ("h", Some(Action::NextVisibility)),
            ("delete", Some(Action::Delete)),
            ("backspace", Some(Action::Delete)),
            ("i", None),
            ("x", Some(Action::Clear)),
            ("shift-x", Some(Action::Clear)),
            ("w", Some(Action::SelectPrevious)),
            ("s", Some(Action::SelectNext)),
            // For the main window, also with a class that wants one of them.
            ("d", None),
            ("a", None),
            ("p", None),
            ("o", None),
            ("u", Some(Action::SetClass(4))),
            ("r", Some(Action::ToggleErasing)),
            ("e", None),
            ("up", None),
            ("down", None),
        ] {
            let action = action(&Keystroke::parse(key).unwrap(), &classes, characters, &keys);
            assert_eq!(action, expected, "{characters:?} {key}");
        }
    }
}

#[test]
fn a_shortcut_goes_before_erasing_with_another_key() {
    let classes = classes(&[], &[(2, 'r')]);
    let action = action(&stroke("r"), &classes, CharacterKeys::None, &chosen_keys());
    assert_eq!(action, Some(Action::SetClass(2)));
}

#[test]
fn characters_go_before_all_chosen_keys() {
    let keys = chosen_keys();
    let names = ["d", "x", "w", "r", "7"];
    let done = classes(&names, &[]);
    let unread = Classes::default();
    let on = |key: &str, classes| action(&stroke(key), classes, CharacterKeys::On, &keys);
    for (class, key) in (0..).zip(names) {
        assert_eq!(on(key, &done), Some(Action::SetClass(class)), "{key}");
        assert_eq!(on(key, &unread), Some(Action::Nothing), "{key}");
        let paused = action(&stroke(key), &done, CharacterKeys::Paused, &keys);
        let without = action(&stroke(key), &done, CharacterKeys::None, &keys);
        assert_eq!(paused, without, "{key}");
    }
}
