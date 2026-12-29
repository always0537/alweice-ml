use std::io;
use std::path::Path;

use serde_json::{Map, Value};

use crate::json::{object_text, parse_object};
use crate::text::{read_text, write_atomic};

/// Other labeling tools that read the same folder keep their settings in this
/// file too.
pub const FILE_NAME: &str = ".labeler.conf";

/// Empty when the file is missing or is not a JSON object.
pub fn read_conf(root: &Path) -> io::Result<Map<String, Value>> {
    let text = read_text(&root.join(FILE_NAME))?;
    Ok(parse_object(&text.unwrap_or_default()))
}

/// Reads the file again and changes only what `change` does, because another
/// tool may have saved its settings since. A file that is not a JSON object is
/// replaced. A file that cannot be read is an error and stays as it is.
pub fn change_conf(root: &Path, change: impl FnOnce(&mut Map<String, Value>)) -> io::Result<()> {
    let mut settings = read_conf(root)?;
    change(&mut settings);
    write_atomic(&root.join(FILE_NAME), &object_text(settings))
}
