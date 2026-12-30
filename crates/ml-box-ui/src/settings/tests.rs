use ml_label::REDACT;

use super::*;
use crate::keys::keystroke;

fn draft(disabled: &[&str], shortcuts: &[(u32, char)]) -> Draft {
    draft_with(Keys::default(), disabled, shortcuts)
}

fn draft_with(keys: Keys, disabled: &[&str], shortcuts: &[(u32, char)]) -> Draft {
    let names = names(&["car", "bus", "van"]);
    Draft::new(names, settings(disabled, shortcuts), keys)
}

fn keys(shortcuts: &[(&str, &str)]) -> Keys {
    let shortcuts = shortcuts
        .iter()
        .map(|(id, key)| (id.to_string(), key.to_string()))
        .collect();
    Keys::new(&shortcuts)
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn settings(disabled: &[&str], shortcuts: &[(u32, char)]) -> ClassSettings {
    ClassSettings {
        disabled: names(disabled),
        shortcuts: shortcuts.iter().copied().collect(),
    }
}

fn press(draft: &mut Draft, class: u32, key: &'static str) -> bool {
    draft.press(class, &Keystroke::parse(key).unwrap())
}

#[test]
fn letters_and_digits_become_shortcuts() {
    let mut draft = draft(&[], &[]);
    for (class, key) in [
        (0, "a"),
        (1, "shift-b"),
        (2, "7"),
        (REDACT, "ctrl-alt-4->r"),
    ] {
        assert!(press(&mut draft, class, key), "{key}");
    }
    for key in ["ctrl-c", "alt-c", "f1", "enter", "escape", "-", "tab"] {
        assert!(!press(&mut draft, 0, key), "{key}");
    }
    let expected = settings(&[], &[(0, 'a'), (1, 'b'), (2, '7'), (REDACT, 'r')]);
    assert_eq!(*draft.settings(), expected);

    for (class, key) in [(0, "backspace"), (1, "delete")] {
        assert!(press(&mut draft, class, key), "{key}");
        assert_eq!(draft.shortcut(class), None);
    }
}

#[test]
fn a_taken_key_is_refused() {
    let mut draft = draft(&[], &[(0, 'a')]);
    for (key, user) in [
        ("g", User::Fixed("g")),
        ("h", User::Fixed("h")),
        ("i", User::Fixed("i")),
        ("u", User::Command(Command::Clear)),
        ("shift-u", User::Command(Command::Clear)),
    ] {
        assert!(press(&mut draft, 0, key), "{key}");
        assert_eq!(draft.problem(0), Some(Problem::Refused(user)), "{key}");
        assert_eq!(draft.problem(1), None, "{key}");
        assert_eq!(draft.shortcut(0), Some('a'), "{key}");
        press(&mut draft, 0, "a");
        assert_eq!(draft.problem(0), None, "{key}");
    }
}

#[test]
fn the_chosen_keys_decide_what_is_taken() {
    let keys = keys(&[("next", "d"), ("clear", "x"), ("boxNext", "s")]);
    let mut draft = draft_with(keys, &[], &[]);
    for (key, command) in [
        ("d", Command::Next),
        ("x", Command::Clear),
        ("s", Command::NextBox),
    ] {
        press(&mut draft, 0, key);
        let refused = Problem::Refused(User::Command(command));
        assert_eq!(draft.problem(0), Some(refused), "{key}");
        assert_eq!(draft.shortcut(0), None, "{key}");
    }
    // `f` only does something in a mode without classes.
    for key in ['u', 'f'] {
        draft.press(0, &keystroke(key));
        assert_eq!(draft.shortcut(0), Some(key));
        assert_eq!(draft.problem(0), None, "{key}");
    }
}

#[test]
fn a_class_can_have_the_key_that_erases() {
    let erase = Some(Problem::Replaces(Command::Erase));
    for (keys, key) in [(keys(&[]), 'e'), (keys(&[("erase", "r")]), 'r')] {
        let mut pressed = draft_with(keys.clone(), &[], &[]);
        pressed.press(0, &keystroke(key));
        assert_eq!(pressed.shortcut(0), Some(key));
        assert_eq!(pressed.problem(0), erase);
        let from_file = draft_with(keys, &[], &[(0, key)]);
        assert_eq!(from_file.problem(0), erase);
    }
}

#[test]
fn a_taken_key_from_the_file_stays() {
    let shortcuts = [(0, 'd'), (1, 'g')];
    let mut draft = draft_with(keys(&[("next", "d")]), &[], &shortcuts);
    let check = |draft: &Draft| {
        for (class, user) in [(0, User::Command(Command::Next)), (1, User::Fixed("g"))] {
            assert_eq!(draft.problem(class), Some(Problem::NoEffect(user)));
        }
    };
    check(&draft);
    press(&mut draft, 2, "b");
    check(&draft);
    let expected = settings(&[], &[(0, 'd'), (1, 'g'), (2, 'b')]);
    assert_eq!(*draft.settings(), expected);
}

#[test]
fn another_class_loses_the_key() {
    let mut draft = draft(&[], &[(0, 'a'), (1, 'b'), (7, 'a')]);
    press(&mut draft, 2, "a");
    assert_eq!(*draft.settings(), settings(&[], &[(1, 'b'), (2, 'a')]));
}

#[test]
fn only_listed_classes_are_turned_on_and_off() {
    let mut draft = draft(&["gone", "bus"], &[(7, 'x')]);
    draft.set_enabled("car", false);
    assert_eq!(draft.settings().disabled, ["gone", "bus", "car"]);
    draft.set_all_enabled(true);
    assert_eq!(draft.settings().disabled, ["gone"]);
    draft.set_all_enabled(false);
    assert_eq!(draft.settings().disabled, ["gone", "car", "bus", "van"]);
    assert_eq!(draft.shortcut(7), Some('x'));
}

#[test]
fn a_disabled_class_does_not_stay_the_one_for_new_boxes() {
    let names = names(&["car", "bus", "van"]);
    for (class, disabled, expected) in [
        (0, &["car"][..], 1),
        (2, &["car", "van"], 1),
        (2, &["car", "bus", "van"], 0),
        (1, &["car"], 1),
        (REDACT, &["car"], REDACT),
        (5, &["car"], 5),
    ] {
        let settings = settings(disabled, &[]);
        let actual = drawing_class(class, &names, &settings);
        assert_eq!(actual, expected, "{class} without {disabled:?}");
    }
}
