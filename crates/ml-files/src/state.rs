#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{self, Path, PathBuf};

use serde_json::{Map, Value};

use crate::json::{object_text, parse_object};
use crate::text::{read_text, write_atomic};

const LAST_FOLDER: &str = "lastFolder";
const MODES: &str = "modes";

/// What the app remembers between runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppState {
    pub last_folder: Option<PathBuf>,
    /// The id of the mode last used in each folder, by `folder_key`.
    pub modes: BTreeMap<String, String>,
}

/// Empty when the file is missing or is not a JSON object. A file that cannot
/// be read is an error: do not save then, or the modes of other folders are
/// lost.
pub fn load_state(file: &Path) -> io::Result<AppState> {
    let object = parse_object(&read_text(file)?.unwrap_or_default());
    let last_folder = object
        .get(LAST_FOLDER)
        .and_then(Value::as_str)
        .map(PathBuf::from);
    let modes = object
        .get(MODES)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(folder, mode)| Some((folder.clone(), mode.as_str()?.to_string())))
        .collect();
    Ok(AppState { last_folder, modes })
}

/// Replaces the whole file, and creates its folder if needed. Load the state
/// again before changing and saving it, because another running app may have
/// saved since.
pub fn save_state(file: &Path, state: &AppState) -> io::Result<()> {
    let mut object = Map::new();
    if let Some(folder) = &state.last_folder {
        object.insert(LAST_FOLDER.to_string(), folder.to_string_lossy().into());
    }
    let modes: Map<String, Value> = state
        .modes
        .iter()
        .map(|(folder, mode)| (folder.clone(), mode.as_str().into()))
        .collect();
    object.insert(MODES.to_string(), modes.into());

    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_atomic(file, &object_text(object))
}

/// The same text for every way to write the path of a folder: absolute, lower
/// case and without a separator at the end.
pub fn folder_key(root: &Path) -> String {
    // Not `canonicalize`: it needs the folder to exist and adds `\\?\`.
    let absolute = path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
    absolute
        .to_string_lossy()
        .trim_end_matches(path::is_separator)
        .to_lowercase()
}
