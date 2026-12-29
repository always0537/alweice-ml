use std::fs;
use std::path::{Path, PathBuf};

use ml_files::{add_elapsed, read_elapsed};
use serde_json::{Value, json};
use tempfile::tempdir;

fn conf(root: &Path) -> PathBuf {
    root.join(".labeler.conf")
}

fn read_json(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn elapsed_time_is_read() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    assert_eq!(read_elapsed(root).unwrap(), 0, "no file");

    for (text, expected) in [
        (r#"{"totalElapsedMs": 1000"#, 0),
        (r#"{"lastIndex": 7}"#, 0),
        (r#"{"totalElapsedMs": "1000"}"#, 0),
        (r#"{"totalElapsedMs": null}"#, 0),
        (r#"{"totalElapsedMs": -1000}"#, 0),
        (r#"{"totalElapsedMs": -1000.5}"#, 0),
        (r#"{"totalElapsedMs": 1000}"#, 1000),
        (r#"{"totalElapsedMs": 1e3}"#, 1000),
        (r#"{"totalElapsedMs": 51.248178375505404}"#, 51),
        (r#"{"totalElapsedMs": 51.5}"#, 52),
    ] {
        fs::write(conf(root), text).unwrap();
        assert_eq!(read_elapsed(root).unwrap(), expected, "{text}");
    }
}

#[test]
fn adding_time_keeps_the_other_fields() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let before = r#"{
        "lastIndex": 7,
        "totalElapsedMs": 51.248178375505404,
        "disabledClasses": ["bus"],
        "classShortcuts": {"3": "z"},
        "未知": {"b": [1.5, null, true], "a": {"deep": -0.1}}
    }"#;
    fs::write(conf(root), before).unwrap();

    add_elapsed(root, 1000).unwrap();
    add_elapsed(root, 200).unwrap();

    let mut expected: Value = serde_json::from_str(before).unwrap();
    expected["totalElapsedMs"] = json!(1251);
    // `==` ignores the order of the fields; the text does not.
    assert_eq!(read_json(&conf(root)).to_string(), expected.to_string());
    assert_eq!(read_elapsed(root).unwrap(), 1251);
}

#[test]
fn adding_time_creates_the_file() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add_elapsed(root, 1500).unwrap();
    assert_eq!(read_json(&conf(root)), json!({"totalElapsedMs": 1500}));
}

#[test]
fn adding_time_stops_at_the_largest_number() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add_elapsed(root, u64::MAX - 1).unwrap();
    add_elapsed(root, 5).unwrap();
    assert_eq!(read_elapsed(root).unwrap(), u64::MAX);
}

#[test]
fn time_is_not_added_to_an_unreadable_file() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let not_utf8 = b"{\"totalElapsedMs\": 1000, \"a\": \"\xa5\x64\"}";
    fs::write(conf(root), not_utf8).unwrap();
    assert!(read_elapsed(root).is_err());
    assert!(add_elapsed(root, 5).is_err());
    assert_eq!(fs::read(conf(root)).unwrap(), not_utf8);
}
