use ml_label::REDACT;

use super::*;

fn draft(disabled: &[&str], shortcuts: &[(u32, char)]) -> Draft {
    Draft::new(names(&["car", "bus", "van"]), settings(disabled, shortcuts))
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
    for (class, key) in [(0, "a"), (1, "shift-b"), (2, "7"), (REDACT, "r")] {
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
    for key in ["g", "h", "i", "u", "shift-u"] {
        assert!(press(&mut draft, 0, key), "{key}");
        assert!(draft.is_taken(0), "{key}");
        assert!(!draft.is_taken(1), "{key}");
        assert_eq!(draft.shortcut(0), Some('a'), "{key}");
        press(&mut draft, 0, "a");
        assert!(!draft.is_taken(0), "{key}");
    }
}

#[test]
fn a_taken_key_from_the_file_stays() {
    let mut draft = draft(&[], &[(0, 'u')]);
    assert!(draft.is_taken(0));
    press(&mut draft, 1, "b");
    assert!(draft.is_taken(0));
    assert_eq!(*draft.settings(), settings(&[], &[(0, 'u'), (1, 'b')]));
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
