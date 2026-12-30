use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::{
    AppState, ImageFile, folder_key, label_path, load_state, read_last_index, read_text,
};

use crate::listing::Listing;
use crate::mode::{Fit, Mode, ModeId};
use crate::saver::Saver;
use crate::writer::{Writer, apply};

/// Deleted images are moved to a folder with this name.
pub const DELETED_FOLDER: &str = ".deleted";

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
    /// An index into these always means the same image: removed images stay
    /// here.
    pub images: Arc<[ImageFile]>,
    /// `None` when there were no images when the folder was opened.
    pub mode: Option<ModeId>,
    /// The images to list, as indices into `images`, in the order of their
    /// paths.
    pub shown: Arc<[usize]>,
    /// The current image, as an index into `images`. Always one of `shown`;
    /// `None` when that is empty.
    pub index: Option<usize>,
    /// Counts up from 1 and is never used again. Tells results that belong to an
    /// earlier folder apart.
    pub opened: u64,
}

/// What came back from the trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    /// The images that `Session::remove` took off, by their old index.
    pub returned: Vec<usize>,
    /// The images that were deleted before the folder was opened. They are at the
    /// end of `images` now.
    pub added: Range<usize>,
    /// The folder was opened without images and has some now. Nothing was added:
    /// open it again, so that it gets a mode.
    pub reopen: bool,
}

struct Open {
    folder: Folder,
    /// What `shown` and `index` of the folder are taken from.
    listing: Listing,
}

impl Open {
    /// Returns whether the current image is now another one.
    fn change(&mut self, change: impl FnOnce(&mut Listing)) -> bool {
        let before = self.folder.index;
        change(&mut self.listing);
        self.update_folder();
        self.folder.index != before
    }

    fn update_folder(&mut self) {
        self.folder.shown = self.listing.shown().clone();
        self.folder.index = self.listing.index();
    }
}

/// Apart from `new`, it never touches files itself, so it can be used on the
/// thread that draws the screen. Files are read in the jobs it returns and
/// written on a thread of its own. Dropping it waits for that, like `finish`.
pub struct Session {
    modes: Arc<[Arc<dyn Mode>]>,
    open: Option<Open>,
    /// The folder to go back to. Only while its trash is `open`.
    outside: Option<Open>,
    last_opened: u64,
    state: AppState,
    writer: Writer,
}

impl Session {
    /// The first of `modes` that fits a folder is the one suggested for it. One
    /// of them has to fit every folder. Reads the state file.
    pub fn new(modes: Vec<Arc<dyn Mode>>, state_file: PathBuf) -> Self {
        Self {
            modes: modes.into(),
            open: None,
            outside: None,
            last_opened: 0,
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
        self.outside = None;
        self.open_at(prepared.root, prepared.images, mode, prepared.last_index);
    }

    /// Saves the open folder once more as the one opened last: another running app may
    /// have saved its own since. In the trash, it is the folder of that. Does nothing
    /// when no folder is open.
    pub fn remember_folder(&self) {
        if let Some(open) = self.outside.as_ref().or(self.open.as_ref()) {
            self.writer.save_state(AppState {
                last_folder: Some(open.folder.root.clone()),
                ..AppState::default()
            });
        }
    }

    /// Opens the images that were deleted from this folder, starting at the first
    /// one, and keeps the folder for `leave_trash`. The app does not remember the
    /// trash as the folder opened last. Does nothing in the trash and when no
    /// folder is open.
    pub fn enter_trash(&mut self, images: Vec<ImageFile>) {
        if self.is_trash() {
            return;
        }
        let Some(outside) = self.open.take() else {
            return;
        };
        let root = outside.folder.root.join(DELETED_FOLDER);
        self.open_at(root, images, outside.folder.mode, 0);
        self.outside = Some(outside);
    }

    /// Goes back to the folder as it was before `enter_trash` and lists the
    /// restored images too, also when they do not match the filter. They come with
    /// the path they have now. The current image stays; when there was none, it is
    /// the first one listed.
    pub fn leave_trash(&mut self, restored: Vec<ImageFile>) -> Back {
        let outside = self.outside.take();
        let was_in_trash = outside.is_some();
        self.open = outside.or(self.open.take());

        let count = self.folder().map_or(0, |folder| folder.images.len());
        let mut back = Back {
            returned: Vec::new(),
            added: count..count,
            reopen: false,
        };
        let Some(open) = self.open.as_mut().filter(|_| was_in_trash) else {
            return back;
        };
        if restored.is_empty() {
            return back;
        }
        if open.folder.mode.is_none() {
            back.reopen = true;
            return back;
        }

        let known: HashMap<_, _> = (open.folder.images.iter().enumerate())
            .map(|(index, image)| (folder_key(&image.path), index))
            .collect();
        let mut seen = HashSet::new();
        let mut added = Vec::new();
        let mut images = open.folder.images.to_vec();
        for image in restored {
            let key = folder_key(&image.path);
            match known.get(&key) {
                _ if seen.contains(&key) => {}
                None => added.push(image),
                Some(index) if open.listing.is_removed(*index) => {
                    back.returned.push(*index);
                    // It can be another image that had the same name.
                    images[*index] = image;
                }
                Some(_) => {}
            }
            seen.insert(key);
        }
        if back.returned.is_empty() && added.is_empty() {
            return back;
        }
        back.added.end += added.len();
        images.extend(added);
        open.folder.images = images.into();
        open.listing.bring_back(&back.returned, &open.folder.images);
        open.update_folder();
        save_position(&self.writer, open);
        back
    }

    /// Whether the open folder holds deleted images: the trash of a folder, or a
    /// `.deleted` folder that was opened itself.
    pub fn is_trash(&self) -> bool {
        self.folder()
            .is_some_and(|folder| is_deleted_folder(&folder.root))
    }

    pub fn folder(&self) -> Option<&Folder> {
        self.open.as_ref().map(|open| &open.folder)
    }

    /// All modes for the open folder, in the order they were registered. Looks
    /// at the files again each time, because the user may have added one.
    pub fn mode_choices(&self) -> Job<Vec<Choice>> {
        let modes = self.modes.clone();
        let root = self.folder().map(|folder| folder.root.clone());
        Box::new(move || root.map_or_else(Vec::new, |root| choices(&modes, &root)))
    }

    /// Lists all images again. Does nothing when no folder is open, when it was
    /// opened without a mode, and after `enter_trash`.
    pub fn switch_mode(&mut self, mode: ModeId) {
        if self.outside.is_some() {
            return;
        }
        let Some(open) = &mut self.open else {
            return;
        };
        if open.folder.mode.is_none() {
            return;
        }
        open.folder.mode = Some(mode);
        let key = folder_key(&open.folder.root);
        self.change(|listing| listing.list_only(None));
        self.remember(AppState {
            last_folder: None,
            modes: [(key, mode.to_string())].into(),
        });
    }

    /// Whether a label file of the first few images is not in the format of the
    /// current mode.
    pub fn labels_look_wrong(&self) -> Job<bool> {
        let Some((folder, mode)) = self
            .folder()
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

    /// Where the current image is among the listed ones, from 1, and how many are
    /// listed.
    pub fn place(&self) -> Option<(usize, usize)> {
        let listing = &self.open.as_ref()?.listing;
        Some((listing.place()?, listing.shown().len()))
    }

    /// Lists only these images, or all of them for `None`. They are indices into
    /// `images` of the folder with this `opened`; does nothing when that folder is
    /// not open any more. A folder whose trash is open still counts. When the
    /// current image is not listed, the first one that is becomes the current one.
    /// When nothing is listed, the session remembers the current image and goes
    /// back to it once it is listed again.
    pub fn list_only(&mut self, opened: u64, matches: Option<Vec<usize>>) {
        let open = [&mut self.open, &mut self.outside]
            .into_iter()
            .flatten()
            .find(|open| open.folder.opened == opened);
        if let Some(open) = open
            && open.change(|listing| listing.list_only(matches.as_deref()))
        {
            save_position(&self.writer, open);
        }
    }

    pub fn is_removed(&self, index: usize) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.listing.is_removed(index))
    }

    /// Stops listing an image that was deleted. Does not touch its files. When it
    /// is the current image, the next listed one becomes the current one, or the
    /// one before when there is none.
    pub fn remove(&mut self, index: usize) {
        self.change_removed(|listing| listing.remove(index));
    }

    /// Lists an image again that `remove` took off, also when it does not match
    /// the filter, and goes to it. Does not touch its files.
    pub fn put_back(&mut self, index: usize) {
        self.change_removed(|listing| listing.put_back(index));
    }

    /// Takes an index into `images`, and stays when that image is not listed. Like
    /// the other functions that move, returns whether the current image is now
    /// another one.
    pub fn go_to(&mut self, index: usize) -> bool {
        self.change(|listing| listing.go_to(index))
    }

    /// Goes to a listed image, counted from 1.
    pub fn go_to_place(&mut self, place: usize) -> bool {
        self.change(|listing| listing.go_to_place(place))
    }

    pub fn first(&mut self) -> bool {
        self.go_to_place(1)
    }

    pub fn previous(&mut self) -> bool {
        self.place()
            .is_some_and(|(place, _)| self.go_to_place(place - 1))
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        self.place()
            .is_some_and(|(place, _)| self.go_to_place(place + 1))
    }

    pub fn last(&mut self) -> bool {
        self.place()
            .is_some_and(|(_, count)| self.go_to_place(count))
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

    fn open_at(
        &mut self,
        root: PathBuf,
        images: Vec<ImageFile>,
        mode: Option<ModeId>,
        index: usize,
    ) {
        self.last_opened += 1;
        let listing = Listing::new(images.len(), index);
        self.open = Some(Open {
            folder: Folder {
                root,
                images: images.into(),
                mode,
                shown: listing.shown().clone(),
                index: listing.index(),
                opened: self.last_opened,
            },
            listing,
        });
    }

    /// Saves the position when the current image is now another one, and returns
    /// whether it is.
    fn change(&mut self, change: impl FnOnce(&mut Listing)) -> bool {
        let Some(open) = &mut self.open else {
            return false;
        };
        let moved = open.change(change);
        if moved {
            save_position(&self.writer, open);
        }
        moved
    }

    /// Saves the position even when the current image stays: it counts the images
    /// before that one. `change` returns whether it did anything.
    fn change_removed(&mut self, change: impl FnOnce(&mut Listing) -> bool) {
        if let Some(open) = &mut self.open
            && change(&mut open.listing)
        {
            open.update_folder();
            save_position(&self.writer, open);
        }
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

/// Does nothing when there is no current image, and for deleted images: the trash
/// of a folder is a `.deleted` folder too.
fn save_position(writer: &Writer, open: &Open) {
    if let Some(position) = open.listing.position()
        && !is_deleted_folder(&open.folder.root)
    {
        writer.save_position(&open.folder.root, position);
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
