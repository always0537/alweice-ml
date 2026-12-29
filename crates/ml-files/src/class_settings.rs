use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde_json::{Map, Value};

use crate::conf::{change_conf, read_conf};

const DISABLED: &str = "disabledClasses";
const SHORTCUTS: &str = "classShortcuts";

/// What the user set for the classes of a folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassSettings {
    /// The names of the classes that are turned off.
    pub disabled: Vec<String>,
    /// The key of a class, by its number: a–z in lower case or 0–9. Two classes
    /// can have the same key.
    pub shortcuts: BTreeMap<u32, char>,
}

/// Leaves out what is missing or cannot be used. A file that cannot be read is
/// an error.
pub fn read_class_settings(root: &Path) -> io::Result<ClassSettings> {
    let settings = read_conf(root)?;
    let disabled = settings
        .get(DISABLED)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|name| Some(name.as_str()?.to_string()))
        .collect();
    let shortcuts = settings
        .get(SHORTCUTS)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(class, key)| Some((class.parse().ok()?, shortcut(key.as_str()?)?)))
        .collect();
    Ok(ClassSettings {
        disabled,
        shortcuts,
    })
}

/// Keeps the other settings in the file. A file that is not a JSON object is
/// replaced. A file that cannot be read is an error and stays as it is.
pub fn write_class_settings(root: &Path, settings: &ClassSettings) -> io::Result<()> {
    let shortcuts: Map<String, Value> = settings
        .shortcuts
        .iter()
        .map(|(class, key)| (class.to_string(), key.to_string().into()))
        .collect();
    change_conf(root, |conf| {
        conf.insert(DISABLED.to_string(), settings.disabled.clone().into());
        conf.insert(SHORTCUTS.to_string(), shortcuts.into());
    })
}

fn shortcut(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let key = chars.next()?.to_ascii_lowercase();
    let usable = key.is_ascii_lowercase() || key.is_ascii_digit();
    (usable && chars.next().is_none()).then_some(key)
}
