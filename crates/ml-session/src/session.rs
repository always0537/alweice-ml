#[cfg(test)]
mod tests;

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

pub const DELETED_FOLDER: &str = ".deleted";

const LABELS_TO_CHECK: usize = 8;

pub type Job<T> = Box<dyn FnOnce() -> T + Send>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub root: PathBuf,
    pub images: Vec<ImageFile>,
    pub last_index: usize,
    pub next: Next,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    Empty,
    Ready(ModeId),
    Ask {
        choices: Vec<Choice>,
        suggested: ModeId,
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
    pub mode: Option<ModeId>,
    pub shown: Arc<[usize]>,
    pub index: Option<usize>,
    pub opened: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    pub returned: Vec<usize>,
    pub added: Range<usize>,
    pub reopen: bool,
}

struct Open {
    folder: Folder,
    listing: Listing,
}

impl Open {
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

pub struct Session {
    modes: Arc<[Arc<dyn Mode>]>,
    open: Option<Open>,
    outside: Option<Open>,
    last_opened: u64,
    state: AppState,
    writer: Writer,
}

impl Session {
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

    pub fn folder_to_reopen(&self) -> Option<PathBuf> {
        self.state.last_folder.clone()
    }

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

    pub fn remember_folder(&self) {
        if let Some(open) = self.outside.as_ref().or(self.open.as_ref()) {
            self.writer.save_state(AppState {
                last_folder: Some(open.folder.root.clone()),
                ..AppState::default()
            });
        }
    }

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

    pub fn is_trash(&self) -> bool {
        self.folder()
            .is_some_and(|folder| is_deleted_folder(&folder.root))
    }

    pub fn folder(&self) -> Option<&Folder> {
        self.open.as_ref().map(|open| &open.folder)
    }

    pub fn mode_choices(&self) -> Job<Vec<Choice>> {
        let modes = self.modes.clone();
        let root = self.folder().map(|folder| folder.root.clone());
        Box::new(move || root.map_or_else(Vec::new, |root| choices(&modes, &root)))
    }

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
                .filter_map(|image| read_text(&label_path(&image.path)).ok().flatten())
                .any(|text| !is_blank(&text) && !mode.label_fits(&text))
        })
    }

    pub fn place(&self) -> Option<(usize, usize)> {
        let listing = &self.open.as_ref()?.listing;
        Some((listing.place()?, listing.shown().len()))
    }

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

    pub fn remove(&mut self, index: usize) {
        self.change_removed(|listing| listing.remove(index));
    }

    pub fn put_back(&mut self, index: usize) {
        self.change_removed(|listing| listing.put_back(index));
    }

    pub fn go_to(&mut self, index: usize) -> bool {
        self.change(|listing| listing.go_to(index))
    }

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

    pub fn saver(&self) -> Saver {
        self.writer.saver()
    }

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

    fn change_removed(&mut self, change: impl FnOnce(&mut Listing) -> bool) {
        if let Some(open) = &mut self.open
            && change(&mut open.listing)
        {
            open.update_folder();
            save_position(&self.writer, open);
        }
    }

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
    mode.fit(&|name| read_text(&root.join(name)).ok().flatten())
}
