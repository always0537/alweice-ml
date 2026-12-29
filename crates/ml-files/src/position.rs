use std::io;
use std::path::Path;

use serde_json::Value;

use crate::conf::{change_conf, read_conf};

const LAST_INDEX: &str = "lastIndex";

/// The position saved in the folder, or 0 when there is none to be read. The
/// folder may have fewer images by now.
pub fn read_last_index(root: &Path) -> usize {
    read_conf(root)
        .unwrap_or_default()
        .get(LAST_INDEX)
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .unwrap_or(0)
}

/// Keeps the other settings in the file. A file that is not a JSON object is
/// replaced. A file that cannot be read is an error and stays as it is.
pub fn write_last_index(root: &Path, index: usize) -> io::Result<()> {
    change_conf(root, |settings| {
        settings.insert(LAST_INDEX.to_string(), index.into());
    })
}
