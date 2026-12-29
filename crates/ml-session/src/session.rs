use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::{
    AppState, ImageFile, folder_key, label_path, load_state, read_last_index, read_text,
};

use crate::mode::{Fit, Mode, ModeId};
use crate::saver::Saver;
use crate::writer::{Writer, apply};

/// Deleted images are moved to a folder with this name.
const DELETED_FOLDER: &str = ".deleted";

/// How many images to look at to notice labels of another format.
const LABELS_TO_CHECK: usize = 8;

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
/// thread that draws the screen. Files are read in the jobs it returns and
/// written on a thread of its own. Dropping it waits for that, like `finish`.
pub struct Session {
    modes: Arc<[Arc<dyn Mode>]>,
    folder: Option<Folder>,
    state: AppState,
    writer: Writer,
}

impl Session {
    /// The first of `modes` that fits a folder is the one suggested for it. One
    /// of them has to fit every folder. Reads the state file.
    pub fn new(modes: Vec<Arc<dyn Mode>>, state_file: PathBuf) -> Self {
        Self {
            modes: modes.into(),
            folder: None,
            state: load_state(&state_file).unwrap_or_default(),
            writer: Writer::new(state_file),
        }
    }

    /// The folder opened last, in this run or the one before. It may be gone by
    /// now.
    pub fn folder_to_reopen(&self) -> Option<PathBuf> {
        self.state.last_folder.clone()
    }

    /// Finds out how to open a folder with these images. Nothing changes until
    /// the result is given to `open`.
    pub fn prepare(&self, root: PathBuf, images: Vec<ImageFile>) -> Job<Prepared> {
        let modes = self.modes.clone();
        let last_mode = self.last_mode(&root);
        let wait_for_position = self.writer.position_barrier(&root);
        Box::new(move || {
            wait_for_position();
            let last_index = clamp_index(read_last_index(&root), images.len()).unwrap_or(0);
            let next = if images.is_empty() {
                Next::Empty
            } else {
                match last_mode.map(|mode| (mode.id(), fit(mode.as_ref(), &root))) {
                    Some((id, Fit::Fits(_))) => Next::Ready(id),
                    Some((_, Fit::Missing(reason))) => ask(&modes, &root, Some(reason)),
                    None => ask(&modes, &root, None),
                }
            };
            Prepared {
                root,
                images,
                last_index,
                next,
            }
        })
    }

    /// `mode` is `None` only when there are no images. Remembers the folder and
    /// its mode, but does not save the position until it changes.
    pub fn open(&mut self, prepared: Prepared, mode: Option<ModeId>) {
        self.remember(AppState {
            last_folder: Some(prepared.root.clone()),
            modes: mode
                .map(|mode| (folder_key(&prepared.root), mode.to_string()))
                .into_iter()
                .collect(),
        });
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

    /// Does nothing when no folder is open or it has no images.
    pub fn switch_mode(&mut self, mode: ModeId) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        if folder.mode.is_none() {
            return;
        }
        folder.mode = Some(mode);
        let key = folder_key(&folder.root);
        self.remember(AppState {
            last_folder: None,
            modes: [(key, mode.to_string())].into(),
        });
    }

    /// Whether a label file of the first few images is not in the format of the
    /// current mode.
    pub fn labels_look_wrong(&self) -> Job<bool> {
        let Some((folder, mode)) = self
            .folder
            .as_ref()
            .and_then(|folder| Some((folder, self.mode(folder.mode?)?)))
        else {
            return Box::new(|| false);
        };
        let images = folder.images.clone();
        Box::new(move || {
            images
                .iter()
                .take(LABELS_TO_CHECK)
                // A label file that cannot be read counts as missing.
                .filter_map(|image| read_text(&label_path(&image.path)).ok().flatten())
                .any(|text| !is_blank(&text) && !mode.label_fits(&text))
        })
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
        if !is_deleted_folder(&folder.root) {
            self.writer.save_position(&folder.root, index);
        }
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

    /// Saves files on the same thread as the position. Keep the session while
    /// the saver is used.
    pub fn saver(&self) -> Saver {
        self.writer.saver()
    }

    /// Waits until every write was tried once, also when some failed. The
    /// session can still be used after that.
    pub fn finish(&mut self) {
        self.writer.finish();
    }

    fn index(&self) -> Option<usize> {
        self.folder.as_ref()?.index
    }

    /// `None` also for a mode that is not registered any more.
    fn last_mode(&self, root: &Path) -> Option<Arc<dyn Mode>> {
        self.mode(self.state.modes.get(&folder_key(root))?)
    }

    fn mode(&self, id: &str) -> Option<Arc<dyn Mode>> {
        self.modes.iter().find(|mode| mode.id() == id).cloned()
    }

    fn remember(&mut self, change: AppState) {
        apply(&mut self.state, change.clone());
        self.writer.save_state(change);
    }
}

fn clamp_index(index: usize, count: usize) -> Option<usize> {
    count.checked_sub(1).map(|last| index.min(last))
}

/// `trim` alone leaves a byte order mark.
fn is_blank(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').trim().is_empty()
}

/// Whether deleted images are kept in this folder. Goes by the key, so that
/// every way to write the path counts.
pub fn is_deleted_folder(root: &Path) -> bool {
    Path::new(&folder_key(root))
        .file_name()
        .is_some_and(|name| name == DELETED_FOLDER)
}

fn ask(modes: &[Arc<dyn Mode>], root: &Path, lost: Option<String>) -> Next {
    let choices = choices(modes, root);
    let suggested = choices
        .iter()
        .find(|choice| matches!(choice.fit, Fit::Fits(_)))
        .expect("one mode fits every folder")
        .id;
    Next::Ask {
        choices,
        suggested,
        lost,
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
