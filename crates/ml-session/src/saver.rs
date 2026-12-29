use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::{ClassSettings, folder_key, read_class_settings, read_elapsed, read_text};

use crate::writer::{Shared, Write, check_folder};

/// Saves files in the background, on the writing thread of the session it comes
/// from, and keeps what could not be written. Every way to write the path of a
/// file means the same file. What is saved after the session was dropped may
/// never be written.
#[derive(Clone)]
pub struct Saver {
    shared: Arc<Shared>,
}

impl Saver {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }

    /// `None` deletes the file; it is fine when there is none. Replaces what
    /// still waits for the same file.
    pub fn save(&self, file: &Path, text: Option<String>) {
        self.shared.push(Write::Text {
            key: folder_key(file),
            file: file.to_path_buf(),
            text,
        });
    }

    /// What was saved last, even when it is not on the disk yet or could not be
    /// written. Otherwise it reads the file, so do not call it on the thread
    /// that draws the screen. `Ok(None)` means that the folder is there but the
    /// file is not.
    pub fn read(&self, file: &Path) -> io::Result<Option<String>> {
        let key = folder_key(file);
        // A statement of its own, so that the lock is gone before the file is
        // read. A slow disk would hold up everyone who saves.
        let unwritten = self.shared.lock().unwritten_text(&key).cloned();
        match unwritten {
            Some(text) => Ok(text),
            None => match read_text(file)? {
                None => check_folder(file).map(|()| None),
                text => Ok(text),
            },
        }
    }

    /// Changes only the class settings in the file. Replaces what still waits for
    /// the same folder.
    pub fn save_class_settings(&self, root: &Path, settings: ClassSettings) {
        self.shared.push(Write::ClassSettings {
            key: folder_key(root),
            root: root.to_path_buf(),
            settings,
        });
    }

    /// Like `read`.
    pub fn read_class_settings(&self, root: &Path) -> io::Result<ClassSettings> {
        let key = folder_key(root);
        let unwritten = self.shared.lock().unwritten_class_settings(&key).cloned();
        match unwritten {
            Some(settings) => Ok(settings),
            None => {
                let settings = read_class_settings(root)?;
                // A missing file gives empty settings, and so does a missing
                // folder. See `check_folder`.
                if settings == ClassSettings::default() {
                    fs::metadata(root)?;
                }
                Ok(settings)
            }
        }
    }

    /// Adds to the time spent on a folder. What cannot be written is added the
    /// next time, and lost when there is none before the session is dropped. It is
    /// never in `failures`.
    pub fn add_elapsed(&self, root: &Path, milliseconds: u64) {
        if milliseconds == 0 {
            return;
        }
        self.shared.push(Write::Elapsed {
            key: folder_key(root),
            root: root.to_path_buf(),
            milliseconds,
        });
    }

    /// The milliseconds spent on a folder, with those that are not on the disk yet
    /// or could not be written. Do not call it on the thread that draws the
    /// screen.
    pub fn read_elapsed(&self, root: &Path) -> io::Result<u64> {
        self.shared.read_elapsed(&folder_key(root), || {
            let milliseconds = read_elapsed(root)?;
            // A missing file gives 0, and so does a missing folder. See
            // `check_folder`.
            if milliseconds == 0 {
                fs::metadata(root)?;
            }
            Ok(milliseconds)
        })
    }

    /// The files that could not be written, in the order they first failed. A
    /// file stays here until it is written. The position, the time spent and the
    /// app state are never here.
    pub fn failures(&self) -> Vec<PathBuf> {
        self.shared.lock().failures()
    }

    /// Tries to write all failed files again, with what was saved last.
    pub fn retry(&self) {
        self.shared.retry();
    }

    /// Waits until this text file does not wait to be written any more, and tries
    /// it once more first when it failed before. Returns whether the disk has what
    /// was saved last, which is also so when nothing was saved. Do not call it on
    /// the thread that draws the screen. Returns at once when the session was
    /// dropped.
    pub fn settle(&self, file: &Path) -> bool {
        self.shared.settle_text(&folder_key(file))
    }

    /// Like `settle`, for everything that is saved. What fails again is in
    /// `failures` then.
    pub fn settle_all(&self) {
        self.shared.settle_all();
    }

    /// Calls `changed` when a file is added to or removed from the failures. It
    /// runs on the writing thread and holds up all writes, so it should only send
    /// a signal. It must not call `on_change`.
    pub fn on_change(&self, changed: impl Fn() + Send + 'static) {
        self.shared.listen(Box::new(changed));
    }
}
