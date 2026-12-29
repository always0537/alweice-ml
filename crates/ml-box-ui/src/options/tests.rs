use ml_files::ClassSettings;

use super::*;

/// `car`, `Big Car`, `bus` and `van`, which is turned off.
fn classes() -> Classes {
    Classes {
        names: ["car", "Big Car", "bus", "van"].map(String::from).to_vec(),
        names_read: Reading::Done,
        settings: ClassSettings {
            disabled: vec!["van".to_string()],
            ..Default::default()
        },
        settings_read: Reading::Done,
    }
}

fn class(class: u32, name: &str) -> Line {
    Line::Class {
        class,
        name: name.to_string(),
    }
}

fn message(text: &str) -> Line {
    Line::Message(text.to_string())
}

fn add(name: &str) -> Line {
    Line::Add(name.to_string())
}

#[test]
fn the_search_narrows_the_list_down() {
    let all = vec![
        class(0, "car"),
        class(1, "Big Car"),
        class(2, "bus"),
        Line::Redact,
    ];
    for (search, expected) in [
        ("", all.clone()),
        ("  ", all),
        // Without upper and lower case, and the same name is not added again.
        (
            " CAR ",
            vec![class(0, "car"), class(1, "Big Car"), Line::Redact],
        ),
        (
            "Ca",
            vec![
                class(0, "car"),
                class(1, "Big Car"),
                add("Ca"),
                Line::Redact,
            ],
        ),
        (" Truck ", vec![add("Truck"), Line::Redact]),
        ("VAN", vec![message("這個類別已停用"), Line::Redact]),
    ] {
        assert_eq!(lines(&classes(), search), expected, "{search:?}");
    }
}

#[test]
fn a_disabled_class_is_mentioned_next_to_others() {
    let mut classes = classes();
    classes.names.push("vantage".to_string());
    assert_eq!(
        lines(&classes, "van"),
        [class(4, "vantage"), message("這個類別已停用"), Line::Redact]
    );
}

#[test]
fn without_classes_there_is_only_something_to_add() {
    let mut classes = Classes {
        names_read: Reading::Done,
        ..Default::default()
    };
    let nothing = message("沒有符合的類別");
    assert_eq!(lines(&classes, ""), [nothing.clone(), Line::Redact]);
    assert_eq!(lines(&classes, "car"), [add("car"), Line::Redact]);

    classes.names_read = Reading::Waiting;
    assert_eq!(lines(&classes, "car"), [nothing, Line::Redact]);
}

#[test]
fn nothing_can_be_added_to_an_unreadable_file() {
    let classes = Classes {
        names_read: Reading::Failed,
        ..Default::default()
    };
    let expected = [
        message("沒有符合的類別\n無法讀取 class.name，不能新增類別"),
        Line::Redact,
    ];
    for search in ["", "car"] {
        assert_eq!(lines(&classes, search), expected, "{search:?}");
    }
}

#[test]
fn enter_chooses_a_class_or_a_new_one_but_no_redaction() {
    for (search, expected) in [
        ("", Some(Choice::Class(0))),
        ("bus", Some(Choice::Class(2))),
        ("truck", Some(Choice::Add)),
        ("van", None),
    ] {
        let lines = lines(&classes(), search);
        assert_eq!(first_choice(&lines, search), expected, "{search}");
    }
}

#[test]
fn the_name_of_the_redaction_is_not_a_new_class() {
    for search in ["redact", " REDACT "] {
        let lines = lines(&classes(), search);
        assert_eq!(lines, [message("沒有符合的類別"), Line::Redact], "{search}");
        assert_eq!(first_choice(&lines, search), None, "{search}");
        let next = next_choice(&lines, None, true);
        assert_eq!(next, Some(Choice::Class(REDACT)), "{search}");
    }
    // It is no longer the whole name.
    assert!(lines(&classes(), "redacted").contains(&add("redacted")));
}

#[test]
fn enter_prefers_the_class_with_exactly_this_name() {
    let mut classes = classes();
    classes.names = ["car wheel", "van door", "Car", "van"]
        .map(String::from)
        .to_vec();
    for (search, expected) in [
        (" cAR ", Choice::Class(2)),
        ("ca", Choice::Class(0)),
        // The one with exactly this name is turned off.
        ("van", Choice::Class(1)),
    ] {
        let lines = lines(&classes, search);
        assert_eq!(first_choice(&lines, search), Some(expected), "{search}");
        // The order stays.
        assert_eq!(lines[0].choice(), first_choice(&lines, ""), "{search}");
    }
}

#[test]
fn the_arrow_keys_go_around_all_choices() {
    let found = lines(&classes(), "ca");
    let around = [
        Choice::Class(0),
        Choice::Class(1),
        Choice::Add,
        Choice::Class(REDACT),
    ];
    for (index, from) in around.into_iter().enumerate() {
        let to = around[(index + 1) % around.len()];
        assert_eq!(next_choice(&found, Some(from), true), Some(to));
        assert_eq!(next_choice(&found, Some(to), false), Some(from));
    }
    assert_eq!(next_choice(&found, None, true), Some(around[0]));
    assert_eq!(next_choice(&found, None, false), Some(around[3]));
}
