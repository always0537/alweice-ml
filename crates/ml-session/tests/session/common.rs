use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ml_files::ImageFile;
use ml_session::{Fit, Mode, ModeId, Next, Session};
use tempfile::{TempDir, tempdir};

pub const FIRST: ModeId = "first";
pub const SECOND: ModeId = "second";
/// The file a folder needs for the first mode.
pub const FIRST_FILE: &str = "first.names";

struct FakeMode {
    id: ModeId,
    needs: Option<&'static str>,
}

impl Mode for FakeMode {
    fn id(&self) -> ModeId {
        self.id
    }

    fn name(&self) -> &str {
        self.id
    }

    fn description(&self) -> &str {
        "a mode for tests"
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        match self.needs {
            None => Fit::Fits("always".to_string()),
            Some(file) => match root_file(file) {
                Some(text) => Fit::Fits(format!("{file}: {text}")),
                None => Fit::Missing(format!("no {file}")),
            },
        }
    }

    /// The labels of a fake mode start with its id.
    fn label_fits(&self, text: &str) -> bool {
        text.starts_with(self.id)
    }
}

/// The first mode needs `FIRST_FILE`; the second fits every folder.
pub fn modes() -> Vec<Arc<dyn Mode>> {
    vec![
        Arc::new(FakeMode {
            id: FIRST,
            needs: Some(FIRST_FILE),
        }),
        Arc::new(FakeMode {
            id: SECOND,
            needs: None,
        }),
    ]
}

/// A temporary folder with room for a state file and folders of images.
pub struct Place {
    folder: TempDir,
}

impl Place {
    pub fn new() -> Self {
        Self {
            folder: tempdir().unwrap(),
        }
    }

    pub fn state_file(&self) -> PathBuf {
        self.folder.path().join("state.json")
    }

    pub fn session(&self) -> Session {
        Session::new(modes(), self.state_file())
    }

    pub fn image_folder(&self, name: &str) -> PathBuf {
        let root = self.folder.path().join(name);
        fs::create_dir(&root).unwrap();
        root
    }
}

/// The session never opens the images, so the files need not exist.
pub fn images(root: &Path, count: usize) -> Vec<ImageFile> {
    (0..count)
        .map(|index| {
            let name = format!("{index}.jpg");
            ImageFile {
                path: root.join(&name),
                name,
                bytes: 0,
            }
        })
        .collect()
}

/// Opens the folder in the mode that `prepare` came up with.
pub fn open(session: &mut Session, root: &Path, count: usize) {
    open_images(session, root, images(root, count));
}

pub fn open_images(session: &mut Session, root: &Path, images: Vec<ImageFile>) {
    let prepared = session.prepare(root.to_path_buf(), images)();
    let mode = match prepared.next {
        Next::Empty => None,
        Next::Ready(mode) => Some(mode),
        Next::Ask { suggested, .. } => Some(suggested),
    };
    session.open(prepared, mode);
}

pub fn text(text: &str) -> Option<String> {
    Some(text.to_string())
}

// The other systems this lint is about are not supported.
#[allow(clippy::permissions_set_readonly_false)]
pub fn set_read_only(file: &Path, read_only: bool) {
    let mut permissions = fs::metadata(file).unwrap().permissions();
    permissions.set_readonly(read_only);
    fs::set_permissions(file, permissions).unwrap();
}

/// Until the result is dropped, the file can be read but not replaced or
/// deleted.
pub fn keep_others_from_writing(file: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    open_shared(file, FILE_SHARE_READ)
}

/// Until the result is dropped, the file cannot be opened at all.
pub fn keep_others_from_reading(file: &Path) -> File {
    open_shared(file, 0)
}

fn open_shared(file: &Path, share_mode: u32) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(share_mode)
        .open(file)
        .unwrap()
}

/// The name, content and time of change of each file directly in the folder.
pub fn files(root: &Path) -> Vec<(String, Vec<u8>, SystemTime)> {
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().into_string().unwrap(),
                fs::read(entry.path()).unwrap(),
                entry.metadata().unwrap().modified().unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}
