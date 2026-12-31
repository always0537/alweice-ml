use std::fs;
use std::path::{Path, PathBuf};

use ml_files::{
    ClassSettings, add_elapsed, read_class_settings, read_elapsed, read_last_index,
    write_class_settings, write_last_index,
};
use serde_json::{Value, json};
use tempfile::tempdir;

fn conf(root: &Path) -> PathBuf {
    root.join(".labeler.conf")
}

fn read_json(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn read_last_index_falls_back_to_the_first_image() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    assert_eq!(read_last_index(root), 0, "no file");

    for (text, expected) in [
        (r#"{"lastIndex": 42, "totalElapsedMs": 5}"#, 42),
        ("", 0),
        (r#"{"lastIndex": 42"#, 0),
        ("[42]", 0),
        ("42", 0),
        (r#"{"totalElapsedMs": 5}"#, 0),
        (r#"{"lastIndex": -1}"#, 0),
        (r#"{"lastIndex": 1.5}"#, 0),
        (r#"{"lastIndex": "42"}"#, 0),
        (r#"{"lastIndex": null}"#, 0),
    ] {
        fs::write(conf(root), text).unwrap();
        assert_eq!(read_last_index(root), expected, "{text}");
    }
}

#[test]
fn write_last_index_keeps_the_other_fields() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let before = r#"{
        "totalElapsedMs": 51.248178375505404,
        "disabledClasses": [3, 1],
        "lastIndex": 7,
        "classShortcuts": {"z": "卡車", "a": "car"},
        "未知": {"b": [1.5, null, true], "a": {"deep": -0.1}}
    }"#;
    fs::write(conf(root), before).unwrap();

    write_last_index(root, 12).unwrap();

    let mut expected: Value = serde_json::from_str(before).unwrap();
    expected["lastIndex"] = json!(12);
    let after = read_json(&conf(root));
    assert_eq!(after, expected);
    // `==` ignores the order of the fields; the text does not.
    assert_eq!(after.to_string(), expected.to_string());
    assert_eq!(after["totalElapsedMs"].to_string(), "51.248178375505404");
    assert_eq!(read_last_index(root), 12);
}

#[test]
fn write_last_index_replaces_a_broken_file() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    write_last_index(root, 3).unwrap();
    assert_eq!(read_json(&conf(root)), json!({"lastIndex": 3}));

    for broken in [r#"{"lastIndex": 7, "#, "", "[1, 2]"] {
        fs::write(conf(root), broken).unwrap();
        write_last_index(root, 4).unwrap();
        assert_eq!(read_json(&conf(root)), json!({"lastIndex": 4}), "{broken}");
    }
}

#[test]
fn an_unreadable_file_is_left_alone() {
    fn try_everything(root: &Path) {
        assert!(read_class_settings(root).is_err());
        assert!(read_elapsed(root).is_err());
        assert!(write_last_index(root, 5).is_err());
        assert!(write_class_settings(root, &ClassSettings::default()).is_err());
        assert!(add_elapsed(root, 5).is_err());
    }
    let folder = tempdir().unwrap();
    let root = folder.path();
    let not_utf8 = b"{\"classShortcuts\": {\"a\": \"\xa5\x64\"}}";
    fs::write(conf(root), not_utf8).unwrap();
    try_everything(root);
    assert_eq!(fs::read(conf(root)).unwrap(), not_utf8);

    fs::remove_file(conf(root)).unwrap();
    fs::create_dir(conf(root)).unwrap();
    fs::write(conf(root).join("inside.txt"), "keep").unwrap();
    try_everything(root);
    assert_eq!(
        fs::read_to_string(conf(root).join("inside.txt")).unwrap(),
        "keep"
    );
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}

#[test]
fn a_byte_order_mark_does_not_make_the_file_broken() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let text = "\u{feff}{\"lastIndex\": 7, \"classShortcuts\": {\"a\": \"car\"}}";
    fs::write(conf(root), text).unwrap();
    assert_eq!(read_last_index(root), 7);

    write_last_index(root, 12).unwrap();
    assert_eq!(
        read_json(&conf(root)),
        json!({"lastIndex": 12, "classShortcuts": {"a": "car"}})
    );
}
