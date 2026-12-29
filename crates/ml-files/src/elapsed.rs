use std::io;
use std::path::Path;

use serde_json::{Map, Value};

use crate::conf::{change_conf, read_conf};

const TOTAL_ELAPSED: &str = "totalElapsedMs";

/// The milliseconds spent on the folder so far, or 0 when there is no usable
/// number. A file that cannot be read is an error.
pub fn read_elapsed(root: &Path) -> io::Result<u64> {
    Ok(elapsed(&read_conf(root)?))
}

/// Adds to the time that is in the file now, because another tool may have
/// added its own since. Keeps the other settings in the file. A file that is
/// not a JSON object is replaced. A file that cannot be read is an error and
/// stays as it is.
pub fn add_elapsed(root: &Path, milliseconds: u64) -> io::Result<()> {
    change_conf(root, |settings| {
        let total = elapsed(settings).saturating_add(milliseconds);
        settings.insert(TOTAL_ELAPSED.to_string(), total.into());
    })
}

fn elapsed(settings: &Map<String, Value>) -> u64 {
    let Some(value) = settings.get(TOTAL_ELAPSED) else {
        return 0;
    };
    // `as_u64` gives nothing for `51.2` or `1e3`, which other labeling tools
    // that read the same folder may write. A cast turns negative numbers into 0.
    value
        .as_u64()
        .or_else(|| value.as_f64().map(|number| number.round() as u64))
        .unwrap_or(0)
}
