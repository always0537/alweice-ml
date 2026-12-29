use std::io;
use std::path::Path;

use serde_json::Value;

use crate::json::{object_text, parse_object};
use crate::text::{read_text, write_atomic};

/// Other labeling tools that read the same folder keep their settings in this
/// file too.
const FILE_NAME: &str = ".labeler.conf";
const LAST_INDEX: &str = "lastIndex";

/// The position saved in the folder, or 0 when there is none to be read. The
/// folder may have fewer images by now.
pub fn read_last_index(root: &Path) -> usize {
    let Ok(Some(text)) = read_text(&root.join(FILE_NAME)) else {
        return 0;
    };
    parse_object(&text)
        .get(LAST_INDEX)
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .unwrap_or(0)
}

/// Reads the file again and changes only the position, because another tool may
/// have saved its settings since. A file that is not a JSON object is replaced.
/// A file that cannot be read is an error and stays as it is.
pub fn write_last_index(root: &Path, index: usize) -> io::Result<()> {
    let file = root.join(FILE_NAME);
    let mut settings = parse_object(&read_text(&file)?.unwrap_or_default());
    settings.insert(LAST_INDEX.to_string(), index.into());
    write_atomic(&file, &object_text(settings))
}
