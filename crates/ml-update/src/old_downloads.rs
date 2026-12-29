#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::Path;

/// Removes what earlier downloads left in `folder`. What cannot be removed
/// stays for the next time.
pub fn remove_old_downloads(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        // The type of the entry itself: a link to a folder is not a folder
        // here, while `Path::is_dir` would follow it.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder && entry.file_name().to_str().is_some_and(is_download_name) {
            let _ = remove_unused(&entry.path());
        }
    }
}

/// Whether `name` is `download-<number>-<number>`. Anything else belongs to
/// somebody else, for example when the caller gives the wrong folder.
fn is_download_name(name: &str) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    name.strip_prefix("download-")
        .and_then(|numbers| numbers.split_once('-'))
        .is_some_and(|(process, count)| is_number(process) && is_number(count))
}

fn remove_unused(download: &Path) -> io::Result<()> {
    // The installer goes first. When it cannot be deleted, it is being
    // downloaded or running, and the whole folder has to stay.
    for entry in fs::read_dir(download)? {
        let path = entry?.path();
        let is_installer = path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("exe") || extension.eq_ignore_ascii_case("part")
        });
        if is_installer {
            fs::remove_file(path)?;
        }
    }
    fs::remove_dir_all(download)
}
