use std::io;
use std::path::Path;

use serde_json::Value;

use crate::conf::{change_conf, read_conf};

const LAST_INDEX: &str = "lastIndex";

pub fn read_last_index(root: &Path) -> usize {
    read_conf(root)
        .unwrap_or_default()
        .get(LAST_INDEX)
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .unwrap_or(0)
}

pub fn write_last_index(root: &Path, index: usize) -> io::Result<()> {
    change_conf(root, |settings| {
        settings.insert(LAST_INDEX.to_string(), index.into());
    })
}
