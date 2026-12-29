use std::fs;
use std::path::{Path, PathBuf};

use ml_files::{
    ClassSettings, read_class_settings, read_last_index, write_class_settings, write_last_index,
};
use serde_json::{Value, json};
use tempfile::tempdir;

fn conf(root: &Path) -> PathBuf {
    root.join(".labeler.conf")
}

fn read_json(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

fn settings(disabled: &[&str], shortcuts: &[(u32, char)]) -> ClassSettings {
    ClassSettings {
        disabled: disabled.iter().map(|name| name.to_string()).collect(),
        shortcuts: shortcuts.iter().copied().collect(),
    }
}

#[test]
fn class_settings_are_read() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let text = r#"{"disabledClasses": ["car"], "lastIndex": 7, "classShortcuts": {"0": "a", "9999": "r"}}"#;
    for text in [text.to_string(), format!("\u{feff}{text}")] {
        fs::write(conf(root), &text).unwrap();
        assert_eq!(
            read_class_settings(root).unwrap(),
            settings(&["car"], &[(0, 'a'), (9999, 'r')]),
            "{text}"
        );
    }
}

#[test]
fn missing_or_broken_settings_are_empty() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let empty = ClassSettings::default();
    assert_eq!(read_class_settings(root).unwrap(), empty, "no file");

    let car = settings(&["car"], &[]);
    let key = settings(&[], &[(0, 'a')]);
    for (text, expected) in [
        ("", &empty),
        (r#"{"disabledClasses": ["car"]"#, &empty),
        (r#"["car"]"#, &empty),
        (r#"{"lastIndex": 7}"#, &empty),
        (
            r#"{"disabledClasses": "car", "classShortcuts": ["a"]}"#,
            &empty,
        ),
        (r#"{"disabledClasses": ["car"]}"#, &car),
        (
            r#"{"disabledClasses": ["car"], "classShortcuts": null}"#,
            &car,
        ),
        (r#"{"classShortcuts": {"0": "a"}}"#, &key),
        (
            r#"{"disabledClasses": 1, "classShortcuts": {"0": "a"}}"#,
            &key,
        ),
    ] {
        fs::write(conf(root), text).unwrap();
        assert_eq!(&read_class_settings(root).unwrap(), expected, "{text}");
    }
}

#[test]
fn unusable_entries_are_skipped() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let text = r#"{
        "disabledClasses": ["truck", 3, null, "car"],
        "classShortcuts": {
            "0": "ab", "1": "", "2": "-", "3": "車", "4": 5, "x": "b", "-1": "c",
            "4294967296": "d", "5": "A", "6": "7", "7": "a"
        }
    }"#;
    fs::write(conf(root), text).unwrap();
    assert_eq!(
        read_class_settings(root).unwrap(),
        settings(&["truck", "car"], &[(5, 'a'), (6, '7'), (7, 'a')])
    );
}

#[test]
fn writing_keeps_the_other_fields() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let before = r#"{
        "totalElapsedMs": 51.248178375505404,
        "disabledClasses": ["bus"],
        "lastIndex": 7,
        "classShortcuts": {"3": "z"},
        "未知": {"b": [1.5, null, true], "a": {"deep": -0.1}}
    }"#;
    fs::write(conf(root), before).unwrap();

    let new = settings(&["卡車", "car"], &[(0, 'a'), (12, '0')]);
    write_class_settings(root, &new).unwrap();

    let mut expected: Value = serde_json::from_str(before).unwrap();
    expected["disabledClasses"] = json!(["卡車", "car"]);
    expected["classShortcuts"] = json!({"0": "a", "12": "0"});
    // `==` ignores the order of the fields; the text does not.
    let after = read_json(&conf(root));
    assert_eq!(after.to_string(), expected.to_string());
    assert_eq!(after["totalElapsedMs"].to_string(), "51.248178375505404");
    assert_eq!(read_class_settings(root).unwrap(), new);
}

#[test]
fn empty_settings_are_written_too() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    write_class_settings(root, &ClassSettings::default()).unwrap();
    assert_eq!(
        read_json(&conf(root)),
        json!({"disabledClasses": [], "classShortcuts": {}})
    );
}

#[test]
fn an_unreadable_file_is_left_alone() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let not_utf8 = b"{\"disabledClasses\": [\"\xa5\x64\"]}";
    fs::write(conf(root), not_utf8).unwrap();
    assert!(read_class_settings(root).is_err());
    assert!(write_class_settings(root, &settings(&["car"], &[])).is_err());
    assert_eq!(fs::read(conf(root)).unwrap(), not_utf8);
}

#[test]
fn position_and_class_settings_share_the_file() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let first = settings(&["car"], &[(0, 'a')]);
    write_class_settings(root, &first).unwrap();
    write_last_index(root, 5).unwrap();
    assert_eq!(read_class_settings(root).unwrap(), first);
    assert_eq!(read_last_index(root), 5);

    let second = settings(&["bus"], &[(1, 'b')]);
    write_class_settings(root, &second).unwrap();
    assert_eq!(read_class_settings(root).unwrap(), second);
    assert_eq!(read_last_index(root), 5);
}
