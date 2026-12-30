use super::*;

fn draft() -> Draft {
    Draft::new(&Keys::default())
}

fn press(draft: &mut Draft, command: Command, key: &'static str) -> Pressed {
    draft.press(command, &Keystroke::parse(key).unwrap())
}

#[test]
fn a_modifier_alone_is_not_the_key_yet() {
    let mut draft = draft();
    for key in ["shift", "control", "alt", "platform", "function"] {
        let key = Keystroke {
            key: key.to_string(),
            ..Default::default()
        };
        assert_eq!(
            draft.press(Command::Next, &key),
            Pressed::Nothing,
            "{key:?}"
        );
    }
    assert_eq!(draft.shortcuts(), BTreeMap::new());
}

#[test]
fn only_a_single_free_key_is_chosen() {
    let mut draft = draft();
    for (key, problem) in [
        ("ctrl-k", KeyProblem::NotSingle),
        ("alt-d", KeyProblem::NotSingle),
        ("win-d", KeyProblem::NotSingle),
        ("ctrl-z", KeyProblem::NotSingle),
        ("ctrl-alt-left", KeyProblem::NotSingle),
        ("ctrl-alt-9", KeyProblem::NotSingle),
        ("escape", KeyProblem::Fixed("escape")),
        ("shift-g", KeyProblem::Fixed("g")),
    ] {
        let pressed = press(&mut draft, Command::Next, key);
        assert_eq!(pressed, Pressed::Refused(problem), "{key}");
        assert_eq!(draft.key(Command::Next), "right", "{key}");
    }
    for (key, name) in [
        ("shift-d", "d"),
        ("ctrl-alt-9->]", "]"),
        ("!", "!"),
        ("f5", "f5"),
    ] {
        assert_eq!(press(&mut draft, Command::Next, key), Pressed::Chosen);
        assert_eq!(draft.key(Command::Next), name);
    }
}

#[test]
fn only_changes_without_problems_can_be_saved() {
    let now = Keys::default();
    let mut draft = draft();
    assert!(!draft.can_save(&now));
    press(&mut draft, Command::Next, "d");
    assert!(draft.can_save(&now));
    let expected = [("next".to_string(), "d".to_string())];
    assert_eq!(draft.shortcuts(), expected.into());

    press(&mut draft, Command::Clear, "d");
    assert!(!draft.can_save(&now));
    let conflicts: Vec<_> = draft.problems().into_keys().collect();
    assert_eq!(conflicts, [Command::Next, Command::Clear]);
}

#[test]
fn keys_go_back_to_the_defaults() {
    let mut draft = draft();
    press(&mut draft, Command::Next, "d");
    press(&mut draft, Command::Clear, "right");
    assert!(!draft.is_default(Command::Next));

    draft.reset(Command::Next);
    assert!(draft.is_default(Command::Next));
    // The other command has that key now.
    let used = KeyProblem::Used(vec![Command::Clear]);
    assert_eq!(draft.problems().get(&Command::Next), Some(&used));

    draft.reset_all();
    assert!(
        Command::ALL
            .iter()
            .all(|command| draft.is_default(*command))
    );
    assert_eq!(draft.shortcuts(), BTreeMap::new());
}
