use super::*;

/// The default keys with these changes.
fn keys(changes: &[(Command, &str)]) -> BTreeMap<Command, String> {
    let mut keys = Keys::default().0;
    for (command, key) in changes {
        keys.insert(*command, key.to_string());
    }
    keys
}

fn saved(shortcuts: &[(&str, &str)]) -> Keys {
    let shortcuts = shortcuts
        .iter()
        .map(|(id, key)| (id.to_string(), key.to_string()))
        .collect();
    Keys::new(&shortcuts)
}

#[test]
fn only_keys_that_work_have_no_problem() {
    use Command::{Brighter, Clear, Erase, Next, Previous};
    let used = |others: &[Command]| KeyProblem::Used(others.to_vec());
    for (changes, expected) in [
        (&[][..], vec![]),
        (&[(Next, "d"), (Previous, "-")], vec![]),
        // They can change places.
        (&[(Next, "left"), (Previous, "right")], vec![]),
        (
            &[(Next, "u")],
            vec![(Next, used(&[Clear])), (Clear, used(&[Next]))],
        ),
        (
            &[(Next, "e"), (Brighter, "e")],
            vec![
                (Next, used(&[Brighter, Erase])),
                (Brighter, used(&[Next, Erase])),
                (Erase, used(&[Next, Brighter])),
            ],
        ),
        (&[(Next, "g")], vec![(Next, KeyProblem::Fixed("g"))]),
        (
            &[(Next, "delete")],
            vec![(Next, KeyProblem::Fixed("delete"))],
        ),
        (&[(Next, "")], vec![(Next, KeyProblem::NotSingle)]),
        (&[(Next, "shift")], vec![(Next, KeyProblem::NotSingle)]),
        (&[(Next, "ctrl-d")], vec![(Next, KeyProblem::NotSingle)]),
    ] {
        assert_eq!(check(&keys(changes)), expected, "{changes:?}");
    }
}

#[test]
fn the_settings_change_the_default_keys() {
    assert_eq!(saved(&[]), Keys::default());
    let expected = Keys(keys(&[(Command::Next, "d")]));
    for shortcuts in [
        &[("next", "d")][..],
        &[("next", "D")],
        &[("next", "d"), ("fly", "g")],
    ] {
        assert_eq!(saved(shortcuts), expected, "{shortcuts:?}");
    }
}

#[test]
fn one_bad_key_in_the_settings_brings_all_defaults_back() {
    for bad in [
        ("next", "g"),
        ("next", "u"),
        ("next", "shift"),
        ("next", ""),
    ] {
        assert_eq!(saved(&[("prev", "a"), bad]), Keys::default(), "{bad:?}");
    }
}

#[test]
fn a_command_needs_its_key_alone_or_with_shift() {
    let keys = saved(&[("next", "d")]);
    for (key, expected) in [
        ("left", Some(Command::Previous)),
        ("shift-left", Some(Command::Previous)),
        ("ctrl-left", None),
        ("alt-left", None),
        ("win-left", None),
        ("d", Some(Command::Next)),
        ("right", None),
    ] {
        let key = Keystroke::parse(key).unwrap();
        assert_eq!(keys.command(&key), expected, "{key:?}");
    }
    let upper_case = Keystroke {
        key: "D".to_string(),
        ..Default::default()
    };
    assert_eq!(keys.command(&upper_case), Some(Command::Next));
}

#[test]
fn keys_have_the_names_that_users_know() {
    for (key, expected) in [
        ("left", "←"),
        ("d", "D"),
        ("]", "]"),
        ("-", "-"),
        ("pageup", "PageUp"),
        ("escape", "Esc"),
        ("f5", "F5"),
        ("ctrl-z", "Ctrl+Z"),
    ] {
        assert_eq!(key_text(key), expected);
    }
}

#[test]
fn every_fixed_key_tells_what_it_does() {
    for key in FIXED_KEYS {
        assert!(fixed_label(key).is_some(), "{key}");
    }
    assert_eq!(fixed_label("d"), None);
}

#[test]
fn alt_gr_only_counts_when_it_types_one_character() {
    for (key, expected) in [
        ("ctrl-alt-9->]", "]"),
        ("ctrl-alt-shift-q->Ą", "ą"),
        ("ctrl-alt-space-> ", "space"),
    ] {
        let expected = Keystroke {
            key: expected.to_string(),
            ..Default::default()
        };
        let key = Keystroke::parse(key).unwrap();
        assert_eq!(without_alt_gr(&key), expected, "{key:?}");
    }
    for key in [
        "ctrl-alt-left",
        "ctrl-alt-9",
        "ctrl-alt-9->ab",
        "win-ctrl-alt-9->]",
        "alt-9->]",
        "ctrl-9->]",
        "shift-d->D",
    ] {
        let key = Keystroke::parse(key).unwrap();
        assert_eq!(without_alt_gr(&key), key);
    }
}
