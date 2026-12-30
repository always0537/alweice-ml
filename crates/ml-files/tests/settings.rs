use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use ml_files::{Settings, load_settings, save_language, save_shortcuts};
use serde_json::{Value, json};
use tempfile::tempdir;

type Save = fn(&Path) -> io::Result<()>;

/// Each way to save, the setting it changes and what it writes there.
fn saves() -> [(Save, &'static str, Value); 2] {
    [
        (|file| save_language(file, "en"), "language", json!("en")),
        (
            |file| save_shortcuts(file, &shortcuts(&[("previous", "a")])),
            "shortcuts",
            json!({"previous": "a"}),
        ),
    ]
}

fn shortcuts(keys: &[(&str, &str)]) -> BTreeMap<String, String> {
    keys.iter()
        .map(|(action, key)| (action.to_string(), key.to_string()))
        .collect()
}

fn read_json(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn load_settings_leaves_out_what_it_cannot_use() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("settings.json");
    assert_eq!(load_settings(&file).unwrap(), Settings::default());

    let next = || shortcuts(&[("next", "d")]);
    for (text, language, shortcuts) in [
        ("", None, BTreeMap::new()),
        (r#"{"language": "#, None, BTreeMap::new()),
        ("[]", None, BTreeMap::new()),
        (
            "\u{feff}{\"language\": \"en\", \"shortcuts\": {\"next\": \"d\"}}",
            Some("en"),
            next(),
        ),
        (
            r#"{"language": 1, "shortcuts": {"next": "d"}}"#,
            None,
            next(),
        ),
        (
            r#"{"language": "en", "shortcuts": {"next": "d", "last": 2}}"#,
            Some("en"),
            next(),
        ),
        (
            r#"{"language": "en", "shortcuts": "d"}"#,
            Some("en"),
            BTreeMap::new(),
        ),
    ] {
        fs::write(&file, text).unwrap();
        let expected = Settings {
            language: language.map(str::to_string),
            shortcuts,
        };
        assert_eq!(load_settings(&file).unwrap(), expected, "{text}");
    }

    assert!(load_settings(folder.path()).is_err());
}

#[test]
fn saving_keeps_the_rest_of_the_file() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("settings.json");
    let before = json!({
        "language": "zh-TW",
        "later": [1, 2.5],
        "shortcuts": {"next": "d", "last": "e"},
    });
    for (save, name, value) in saves() {
        fs::write(&file, before.to_string()).unwrap();
        save(&file).unwrap();
        let mut expected = before.clone();
        expected[name] = value;
        assert_eq!(read_json(&file), expected);
    }
}

#[test]
fn saving_creates_the_folder() {
    for (save, name, value) in saves() {
        let folder = tempdir().unwrap();
        let file = folder.path().join("new").join("settings.json");
        save(&file).unwrap();
        assert_eq!(read_json(&file), json!({ name: value }));
    }
}

#[test]
fn saving_leaves_an_unreadable_file_alone() {
    const NOT_UTF8: &[u8] = b"{\"language\": \"\xff\"}";
    let folder = tempdir().unwrap();
    let file = folder.path().join("settings.json");
    fs::write(&file, NOT_UTF8).unwrap();
    for (save, name, _) in saves() {
        assert!(save(&file).is_err(), "{name}");
        assert_eq!(fs::read(&file).unwrap(), NOT_UTF8, "{name}");
    }
}
