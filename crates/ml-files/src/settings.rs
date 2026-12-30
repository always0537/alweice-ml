use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Map, Value};

use crate::json::{object_text, parse_object};
use crate::text::{read_text, write_atomic};

const LANGUAGE: &str = "language";
const SHORTCUTS: &str = "shortcuts";

/// What the user set for the whole app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The code of the language, whether the app knows it or not.
    pub language: Option<String>,
    /// The key of each action, by the id of the action.
    pub shortcuts: BTreeMap<String, String>,
}

/// Leaves out what is missing or has the wrong type. A file that cannot be read is
/// an error.
pub fn load_settings(file: &Path) -> io::Result<Settings> {
    let object = read(file)?;
    let language = object
        .get(LANGUAGE)
        .and_then(Value::as_str)
        .map(str::to_string);
    let shortcuts = object
        .get(SHORTCUTS)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(action, key)| Some((action.clone(), key.as_str()?.to_string())))
        .collect();
    Ok(Settings {
        language,
        shortcuts,
    })
}

/// Keeps the other settings in the file, and creates its folder if needed.
pub fn save_language(file: &Path, language: &str) -> io::Result<()> {
    change(file, LANGUAGE, language.into())
}

/// Replaces all shortcuts. Keeps the other settings in the file, and creates its
/// folder if needed.
pub fn save_shortcuts(file: &Path, shortcuts: &BTreeMap<String, String>) -> io::Result<()> {
    let shortcuts: Map<String, Value> = shortcuts
        .iter()
        .map(|(action, key)| (action.clone(), key.as_str().into()))
        .collect();
    change(file, SHORTCUTS, shortcuts.into())
}

/// Reads the file again, because another running app may have saved another setting
/// since. A file that cannot be read stays as it is.
fn change(file: &Path, name: &str, value: Value) -> io::Result<()> {
    let mut object = read(file)?;
    object.insert(name.to_string(), value);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_atomic(file, &object_text(object))
}

fn read(file: &Path) -> io::Result<Map<String, Value>> {
    Ok(parse_object(&read_text(file)?.unwrap_or_default()))
}
