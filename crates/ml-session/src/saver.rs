use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::{ClassSettings, folder_key, read_class_settings, read_elapsed, read_text};

use crate::writer::{Shared, Write, check_folder};

#[derive(Clone)]
pub struct Saver {
    shared: Arc<Shared>,
}

impl Saver {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }

    pub fn save(&self, file: &Path, text: Option<String>) {
        self.shared.push(Write::Text {
            key: folder_key(file),
            file: file.to_path_buf(),
            text,
        });
    }

    pub fn read(&self, file: &Path) -> io::Result<Option<String>> {
        let key = folder_key(file);
        let unwritten = self.shared.lock().unwritten_text(&key).cloned();
        match unwritten {
            Some(text) => Ok(text),
            None => match read_text(file)? {
                None => check_folder(file).map(|()| None),
                text => Ok(text),
            },
        }
    }

    pub fn save_class_settings(&self, root: &Path, settings: ClassSettings) {
        self.shared.push(Write::ClassSettings {
            key: folder_key(root),
            root: root.to_path_buf(),
            settings,
        });
    }

    pub fn read_class_settings(&self, root: &Path) -> io::Result<ClassSettings> {
        let key = folder_key(root);
        let unwritten = self.shared.lock().unwritten_class_settings(&key).cloned();
        match unwritten {
            Some(settings) => Ok(settings),
            None => {
                let settings = read_class_settings(root)?;
                if settings == ClassSettings::default() {
                    fs::metadata(root)?;
                }
                Ok(settings)
            }
        }
    }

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

    pub fn read_elapsed(&self, root: &Path) -> io::Result<u64> {
        self.shared.read_elapsed(&folder_key(root), || {
            let milliseconds = read_elapsed(root)?;
            if milliseconds == 0 {
                fs::metadata(root)?;
            }
            Ok(milliseconds)
        })
    }

    pub fn failures(&self) -> Vec<PathBuf> {
        self.shared.lock().failures()
    }

    pub fn retry(&self) {
        self.shared.retry();
    }

    pub fn settle(&self, file: &Path) -> bool {
        self.shared.settle_text(&folder_key(file))
    }

    pub fn settle_all(&self) {
        self.shared.settle_all();
    }

    pub fn on_change(&self, changed: impl Fn() + Send + 'static) {
        self.shared.listen(Box::new(changed));
    }
}
