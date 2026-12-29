#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};

use walkdir::os::windows::FileTypeExt;
use walkdir::{DirEntry, WalkDir};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::conf;

const COMPRESSED_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];

const BUFFER_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackEnd {
    /// With the number of files in the zip.
    Done(usize),
    Cancelled,
    Failed {
        /// The file or folder that cannot be read, or the zip when it cannot be
        /// written.
        file: PathBuf,
        /// In the language of the system.
        reason: String,
    },
}

/// Packs all files in `root` and its subfolders into the zip `to`, and calls
/// `progress` with the files done and the files in total: once before the first
/// file and once after each. Leaves out `to` itself, the settings of the folder
/// and temporary files of this app. Links to folders are not followed. Unless
/// it ends with `Done`, `to` stays as it was. Slow on large folders.
pub fn pack(
    root: &Path,
    to: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> PackEnd {
    match replace_zip(root, to, cancel, progress) {
        Ok(count) => PackEnd::Done(count),
        Err(end) => end,
    }
}

fn replace_zip(
    root: &Path,
    to: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> Result<usize, PackEnd> {
    let files = list_files(root, to, cancel)?;
    progress(0, files.len());

    // In the same folder, because a rename cannot replace a file on another
    // drive.
    let temporary = to.with_file_name(format!(".alweice-ml-{}.zip.tmp", process::id()));
    let result = write_zip(root, &files, &temporary, to, cancel, progress).and_then(|count| {
        stop_if_cancelled(cancel)?;
        fs::rename(&temporary, to).map_err(|error| failed(to, &error))?;
        Ok(count)
    });
    if result.is_err() {
        // A `ZipWriter` that is dropped completes the zip, so what is left
        // would look like a good one.
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn list_files(root: &Path, to: &Path, cancel: &AtomicBool) -> Result<Vec<PathBuf>, PackEnd> {
    // WalkDir accepts a file as its root and lists just that file.
    fs::read_dir(root).map_err(|error| failed(root, &error))?;
    let real_root = fs::canonicalize(root).map_err(|error| failed(root, &error))?;
    let real_to = match fs::canonicalize(to) {
        Ok(path) => Some(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        // Going on could pack the old zip into the new one.
        Err(error) => return Err(failed(to, &error)),
    };

    let mut files = Vec::new();
    for entry in WalkDir::new(root) {
        stop_if_cancelled(cancel)?;
        let entry = entry.map_err(|error| {
            let path = error.path().unwrap_or(root).to_path_buf();
            // The text of the error itself repeats the path.
            let error = error.into_io_error().unwrap_or(io::ErrorKind::Other.into());
            failed(&path, &error)
        })?;
        let file_type = entry.file_type();
        if file_type.is_dir() || file_type.is_symlink_dir() || is_own_file(&entry) {
            continue;
        }
        if real_to.is_some() && real_path(&entry, root, &real_root) == real_to {
            continue;
        }
        files.push(entry.into_path());
    }
    Ok(files)
}

/// The settings are about the work on this folder, not about its images.
fn is_own_file(entry: &DirEntry) -> bool {
    let name = entry.file_name();
    if entry.depth() == 1 && name.eq_ignore_ascii_case(conf::FILE_NAME) {
        return true;
    }
    let name = name.to_string_lossy();
    (name.starts_with(".alweice-ml-") && name.ends_with(".zip.tmp"))
        || (name.starts_with(".ml-files-") && name.ends_with(".tmp"))
}

/// `None` for a broken link.
fn real_path(entry: &DirEntry, root: &Path, real_root: &Path) -> Option<PathBuf> {
    if entry.file_type().is_symlink() {
        return fs::canonicalize(entry.path()).ok();
    }
    // The walk follows no links, so only the root can differ. Asking the system
    // about every file would be slow.
    let relative = entry.path().strip_prefix(root).ok()?;
    Some(real_root.join(relative))
}

fn write_zip(
    root: &Path,
    files: &[PathBuf],
    temporary: &Path,
    to: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> Result<usize, PackEnd> {
    let write_failed = |error: io::Error| failed(to, &error);
    let zip_failed = |error: ZipError| match error {
        // The text of the zip error puts more in front of it.
        ZipError::Io(error) => failed(to, &error),
        error => failed(to, &error),
    };

    let temporary = File::create(temporary).map_err(write_failed)?;
    let mut zip = ZipWriter::new(BufWriter::new(temporary));
    let mut buffer = vec![0; BUFFER_BYTES];
    let mut done = 0;
    let mut total = files.len();
    for path in files {
        stop_if_cancelled(cancel)?;
        // Before `start_file`, or a label that is gone would leave an empty
        // file in the zip.
        match File::open(path) {
            Ok(mut file) => {
                zip.start_file(name_in_zip(root, path), options(path))
                    .map_err(zip_failed)?;
                copy(&mut file, &mut zip, &mut buffer, cancel).map_err(|stop| match stop {
                    CopyStop::Cancelled => PackEnd::Cancelled,
                    CopyStop::Read(error) => failed(path, &error),
                    CopyStop::Write(error) => failed(to, &error),
                })?;
                done += 1;
            }
            Err(_) if is_removed_label(path) => total -= 1,
            Err(error) => return Err(failed(path, &error)),
        }
        progress(done, total);
    }

    let writer = zip.finish().map_err(zip_failed)?;
    let file = writer
        .into_inner()
        .map_err(|error| write_failed(error.into_error()))?;
    // Without this, a power cut after the rename could leave a broken zip.
    file.sync_all().map_err(write_failed)?;
    Ok(done)
}

/// A label goes away when the user removes its last box, which may happen while
/// the folder is packed. When its folder is gone too, it was something else.
fn is_removed_label(path: &Path) -> bool {
    let is_label = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"));
    // Not `File::open`'s error: a broken link is still there.
    let is_gone =
        fs::symlink_metadata(path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
    is_label && is_gone && path.parent().is_some_and(Path::is_dir)
}

fn name_in_zip(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<_> = relative.iter().map(OsStr::to_string_lossy).collect();
    parts.join("/")
}

/// Sets no time, so every file is from 1980-01-01, as in the zips of other
/// labeling tools that read the same folder.
fn options(path: &Path) -> SimpleFileOptions {
    let is_compressed = path.extension().is_some_and(|extension| {
        COMPRESSED_EXTENSIONS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    });
    let method = if is_compressed {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    SimpleFileOptions::default()
        .compression_method(method)
        // Files over 4 GB fail without it. It costs 20 bytes per file.
        .large_file(true)
}

#[derive(Debug)]
enum CopyStop {
    Cancelled,
    Read(io::Error),
    Write(io::Error),
}

/// Unlike `io::copy`, tells reading from writing errors and can be cancelled.
fn copy(
    from: &mut impl Read,
    to: &mut impl Write,
    buffer: &mut [u8],
    cancel: &AtomicBool,
) -> Result<(), CopyStop> {
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CopyStop::Cancelled);
        }
        let count = match from.read(buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(CopyStop::Read(error)),
        };
        to.write_all(&buffer[..count]).map_err(CopyStop::Write)?;
    }
}

fn stop_if_cancelled(cancel: &AtomicBool) -> Result<(), PackEnd> {
    if cancel.load(Ordering::Relaxed) {
        Err(PackEnd::Cancelled)
    } else {
        Ok(())
    }
}

fn failed(file: &Path, error: &dyn std::error::Error) -> PackEnd {
    PackEnd::Failed {
        file: file.to_path_buf(),
        reason: error.to_string(),
    }
}
