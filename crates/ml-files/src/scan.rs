use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use walkdir::{DirEntry, WalkDir};

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "tiff", "tif"];

const IGNORED_FOLDERS: &[&str] = &[
    ".deleted",
    ".delete",
    "__MACOSX",
    ".git",
    ".ipynb_checkpoints",
    "$RECYCLE.BIN",
    "System Volume Information",
];

const REPORT_EVERY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageFile {
    pub path: PathBuf,
    /// With the extension.
    pub name: String,
    /// 0 when the size cannot be read.
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanEnd {
    Done(Vec<ImageFile>),
    Cancelled,
    NotFound,
    /// The root exists but cannot be read. The message is in the language of
    /// the system.
    Failed(String),
}

/// Lists the images in `root` and all its subfolders, and calls `found` with
/// the count so far at every 256 images. Subfolders that cannot be read are
/// left out without an error. Slow on large folders.
pub fn scan(root: &Path, cancel: &AtomicBool, found: &dyn Fn(usize)) -> ScanEnd {
    // WalkDir accepts a file as its root and lists just that file.
    if let Err(error) = fs::read_dir(root) {
        return match error.kind() {
            io::ErrorKind::NotFound => ScanEnd::NotFound,
            _ => ScanEnd::Failed(error.to_string()),
        };
    }

    let mut images = Vec::new();
    let mut walk = WalkDir::new(root).into_iter();
    // Not `filter_entry`: it passes over ignored folders without a chance to
    // look at `cancel`.
    while let Some(entry) = walk.next() {
        if cancel.load(Ordering::Relaxed) {
            return ScanEnd::Cancelled;
        }
        let Ok(entry) = entry else { continue };
        if is_ignored_folder(&entry) {
            walk.skip_current_dir();
            continue;
        }
        if let Some(image) = image_file(entry) {
            images.push(image);
            if images.len().is_multiple_of(REPORT_EVERY) {
                found(images.len());
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return ScanEnd::Cancelled;
    }

    // Other labeling tools that read the same folder sort the paths as text,
    // and the saved position is an index into that order. `PathBuf` compares
    // part by part, which puts `a\1.jpg` before `a-b\1.jpg`.
    images.sort_by_cached_key(|image| image.path.to_string_lossy().into_owned());
    ScanEnd::Done(images)
}

/// The root itself is never ignored, so a `.deleted` folder can be opened.
fn is_ignored_folder(entry: &DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_dir()
        && IGNORED_FOLDERS
            .iter()
            .any(|ignored| entry.file_name() == *ignored)
}

fn image_file(entry: DirEntry) -> Option<ImageFile> {
    if !has_image_extension(entry.path()) {
        return None;
    }
    let bytes = if entry.file_type().is_symlink() {
        // The entry describes the link; the target tells whether it is a file.
        let target = fs::metadata(entry.path()).ok()?;
        target.is_file().then_some(target.len())?
    } else if entry.file_type().is_file() {
        entry.metadata().map_or(0, |metadata| metadata.len())
    } else {
        return None;
    };
    Some(ImageFile {
        name: entry.file_name().to_string_lossy().into_owned(),
        path: entry.into_path(),
        bytes,
    })
}

pub fn has_image_extension(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        IMAGE_EXTENSIONS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}
