#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

/// `Ok(None)` means the file does not exist. Any other failure, including text
/// that is not UTF-8, is an error, so that callers do not take an unreadable
/// file for an empty one and overwrite it.
pub fn read_text(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn label_path(image: &Path) -> PathBuf {
    image.with_extension("txt")
}

/// Replaces the whole file or leaves it as it was, never half written. A crash
/// can leave a temporary file behind. The folder must exist.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let temporary = temporary_path(path);
    let result = write_to_disk(&temporary, text).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        // The first error is the one that explains what went wrong.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// In the same folder, because a rename cannot replace a file on another drive.
/// The process id keeps two running apps apart, the counter two threads.
fn temporary_path(path: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".ml-files-{}-{count}.tmp", process::id()))
}

fn write_to_disk(path: &Path, text: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text.as_bytes())?;
    // Without this, a power cut after the rename could leave an empty file.
    file.sync_all()
}
