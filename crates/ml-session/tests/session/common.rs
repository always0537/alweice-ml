use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    let prepared = session.prepare(root.to_path_buf(), images(root, count))();
    let mode = match prepared.next {
        Next::Empty => None,
        Next::Ready(mode) => Some(mode),
        Next::Ask { suggested, .. } => Some(suggested),
    };
    session.open(prepared, mode);
}
