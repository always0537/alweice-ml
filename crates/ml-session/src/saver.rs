use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::{folder_key, read_text};

use crate::writer::{Shared, Write};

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
    /// that draws the screen.
    pub fn read(&self, file: &Path) -> io::Result<Option<String>> {
        let key = folder_key(file);
        // A statement of its own, so that the lock is gone before the file is
        // read. A slow disk would hold up everyone who saves.
        let unwritten = self.shared.lock().unwritten_text(&key).cloned();
        match unwritten {
            Some(text) => Ok(text),
            None => read_text(file),
        }
    }

    /// The files that could not be written, in the order they first failed. A
    /// file stays here until it is written. The position and the app state are
    /// never here.
    pub fn failures(&self) -> Vec<PathBuf> {
        self.shared.lock().failures()
    }
}
