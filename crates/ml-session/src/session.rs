use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::{ImageFile, read_last_index, read_text};

use crate::mode::{Fit, Mode, ModeId};

/// Slow work that reads files. It carries all it needs, so it can run on any
/// thread while the session goes on.
pub type Job<T> = Box<dyn FnOnce() -> T + Send>;

/// What was found out about a folder before opening it. Dropping it leaves the
/// session as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub root: PathBuf,
    pub images: Vec<ImageFile>,
    /// Always within `images`, or 0 when there are none.
    pub last_index: usize,
    pub next: Next,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// There are no images: open the folder without a mode.
    Empty,
    /// The mode used last time still fits.
    Ready(ModeId),
    /// The user has to choose a mode.
    Ask {
        choices: Vec<Choice>,
        suggested: ModeId,
        /// Why the mode used last time cannot be used any more.
        lost: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: ModeId,
    pub name: String,
    pub description: String,
    pub fit: Fit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub root: PathBuf,
    pub images: Arc<[ImageFile]>,
    /// `None` when there are no images.
    pub mode: Option<ModeId>,
    /// Always within `images`; `None` when there are no images.
    pub index: Option<usize>,
    /// 1 for the first folder the session opened, and 1 more each time. Tells
    /// results that belong to an earlier folder apart.
    pub opened: u64,
}

/// Apart from `new`, it never touches files itself, so it can be used on the
/// thread that draws the screen. Files are read in the jobs it returns.
pub struct Session {
    modes: Arc<[Arc<dyn Mode>]>,
    folder: Option<Folder>,
}

impl Session {
    /// The first of `modes` that fits a folder is the one suggested for it. One
    /// of them has to fit every folder.
    pub fn new(modes: Vec<Arc<dyn Mode>>, _state_file: PathBuf) -> Self {
        Self {
            modes: modes.into(),
            folder: None,
        }
    }

    /// Finds out how to open a folder with these images. Nothing changes until
    /// the result is given to `open`.
    pub fn prepare(&self, root: PathBuf, images: Vec<ImageFile>) -> Job<Prepared> {
        let modes = self.modes.clone();
        Box::new(move || {
            let last_index = clamp_index(read_last_index(&root), images.len()).unwrap_or(0);
            let next = if images.is_empty() {
                Next::Empty
            } else {
                ask(&modes, &root)
            };
            Prepared {
                root,
                images,
                last_index,
                next,
            }
        })
    }

    /// `mode` is `None` only when there are no images.
    pub fn open(&mut self, prepared: Prepared, mode: Option<ModeId>) {
        let opened = self.folder.as_ref().map_or(0, |folder| folder.opened) + 1;
        self.folder = Some(Folder {
            index: clamp_index(prepared.last_index, prepared.images.len()),
            root: prepared.root,
            images: prepared.images.into(),
            mode,
            opened,
        });
    }

    pub fn folder(&self) -> Option<&Folder> {
        self.folder.as_ref()
    }

    /// All modes for the open folder, in the order they were registered. Looks
    /// at the files again each time, because the user may have added one.
    pub fn mode_choices(&self) -> Job<Vec<Choice>> {
        let modes = self.modes.clone();
        let root = self.folder.as_ref().map(|folder| folder.root.clone());
        Box::new(move || root.map_or_else(Vec::new, |root| choices(&modes, &root)))
    }

    /// Like the other functions that move, returns whether the current image is
    /// now another one.
    pub fn go_to(&mut self, index: usize) -> bool {
        let Some(folder) = &mut self.folder else {
            return false;
        };
        if index >= folder.images.len() || folder.index == Some(index) {
            return false;
        }
        folder.index = Some(index);
        true
    }

    pub fn first(&mut self) -> bool {
        self.go_to(0)
    }

    pub fn previous(&mut self) -> bool {
        self.index()
            .and_then(|index| index.checked_sub(1))
            .is_some_and(|index| self.go_to(index))
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        self.index().is_some_and(|index| self.go_to(index + 1))
    }

    pub fn last(&mut self) -> bool {
        self.folder
            .as_ref()
            .and_then(|folder| folder.images.len().checked_sub(1))
            .is_some_and(|index| self.go_to(index))
    }

    fn index(&self) -> Option<usize> {
        self.folder.as_ref()?.index
    }
}

fn clamp_index(index: usize, count: usize) -> Option<usize> {
    count.checked_sub(1).map(|last| index.min(last))
}

fn ask(modes: &[Arc<dyn Mode>], root: &Path) -> Next {
    let choices = choices(modes, root);
    let suggested = choices
        .iter()
        .find(|choice| matches!(choice.fit, Fit::Fits(_)))
        .expect("one mode fits every folder")
        .id;
    Next::Ask {
        choices,
        suggested,
        lost: None,
    }
}

fn choices(modes: &[Arc<dyn Mode>], root: &Path) -> Vec<Choice> {
    modes
        .iter()
        .map(|mode| Choice {
            id: mode.id(),
            name: mode.name().to_string(),
            description: mode.description().to_string(),
            fit: fit(mode.as_ref(), root),
        })
        .collect()
}

fn fit(mode: &dyn Mode, root: &Path) -> Fit {
    // A file that cannot be read counts as missing.
    mode.fit(&|name| read_text(&root.join(name)).ok().flatten())
}
