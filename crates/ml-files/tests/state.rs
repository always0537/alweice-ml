use std::fs;
use std::path::{Path, PathBuf};

use ml_files::{AppState, load_state, save_state};
use serde_json::{Value, json};
use tempfile::tempdir;

fn state() -> AppState {
    AppState {
        last_folder: Some(PathBuf::from(r"F:\a")),
        modes: [(r"f:\a".to_string(), "box".to_string())].into(),
    }
}

fn read_json(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn state_round_trips() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("state.json");

    save_state(&file, &state()).unwrap();
    assert_eq!(load_state(&file).unwrap(), state());
    assert_eq!(
        read_json(&file),
        json!({"lastFolder": r"F:\a", "modes": {r"f:\a": "box"}})
    );

    save_state(&file, &AppState::default()).unwrap();
    assert_eq!(load_state(&file).unwrap(), AppState::default());
    assert_eq!(read_json(&file), json!({"modes": {}}));
}

#[test]
fn load_state_tells_broken_from_unreadable() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("state.json");
    assert_eq!(load_state(&file).unwrap(), AppState::default(), "no file");

    for broken in [
        "",
        r#"{"lastFolder": "#,
        "[]",
        r#"{"lastFolder": 1, "modes": []}"#,
        r#"{"modes": {"a": 1}}"#,
    ] {
        fs::write(&file, broken).unwrap();
        assert_eq!(load_state(&file).unwrap(), AppState::default(), "{broken}");
    }

    assert!(load_state(folder.path()).is_err());
}

#[test]
fn save_state_creates_its_folder() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("new").join("deep").join("state.json");
    save_state(&file, &state()).unwrap();
    assert_eq!(load_state(&file).unwrap(), state());
}
