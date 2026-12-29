mod history;

use std::io;
use std::sync::Arc;

use ml_files::{ImageFile, label_path};

use crate::saver::Saver;
use crate::session::Job;
use history::History;

/// What a label file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed<D> {
    pub content: D,
    /// `false` when the text is not in the format of the mode. It cannot be
    /// edited then.
    pub fits: bool,
}

/// How the text of a label file turns into content and back.
pub struct Format<D> {
    /// Gets `""` when there is no file. A byte order mark is left in.
    // An alias would hide what a mode has to provide.
    #[allow(clippy::type_complexity)]
    pub parse: Arc<dyn Fn(&str) -> Parsed<D> + Send + Sync>,
    /// `None` deletes the file.
    pub to_text: fn(&D) -> Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadProblem {
    /// The file is not UTF-8.
    NotText,
    /// Another program has it locked, for example, or it is not permitted.
    Other,
}

/// What is known about the label of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label<'a, D> {
    Unread,
    /// The image was deleted. Its label is not read and cannot be edited.
    Removed,
    /// Stays like this until the folder is opened again.
    Unreadable(ReadProblem),
    /// Not in the format of the mode.
    Foreign(&'a D),
    Ready(&'a D),
}

/// Labels on their way from the job of `LabelSet::read` to `finish_read` of the
/// same set.
pub struct ReadLabels<D> {
    labels: Vec<ReadLabel<D>>,
}

struct ReadLabel<D> {
    index: usize,
    /// The `LabelSet::moves` of the image when the read was asked for.
    moves: u64,
    state: State<D>,
}

/// The labels of all images of a folder in one mode. Make a new one for another
/// folder or mode. It never reads files itself, and saves each edit in the
/// background. When that fails, the edit stays here and in the `Saver`.
pub struct LabelSet<D> {
    images: Arc<[ImageFile]>,
    saver: Saver,
    format: Format<D>,
    read_only: bool,
    /// One for each image. Two images with the same label file do not share
    /// their label; the file gets the one edited last.
    states: Vec<State<D>>,
    /// How often each image was removed or put back. A read that began before
    /// the last of these may have looked while the file was away, and "no file"
    /// would pass for an empty label. Being `Unread` does not tell: an image that
    /// was put back is `Unread` again.
    moves: Vec<u64>,
}

enum State<D> {
    Unread,
    Removed,
    Unreadable(ReadProblem),
    Foreign(D),
    Ready(History<D>),
}

impl<D: Clone + PartialEq + Default + Send + 'static> LabelSet<D> {
    pub fn new(images: Arc<[ImageFile]>, saver: Saver, format: Format<D>, read_only: bool) -> Self {
        Self {
            states: images.iter().map(|_| State::Unread).collect(),
            moves: vec![0; images.len()],
            images,
            saver,
            format,
            read_only,
        }
    }

    /// How many images there are, with the removed ones.
    pub fn count(&self) -> usize {
        self.states.len()
    }

    /// `Unread` also when there is no such image.
    pub fn get(&self, index: usize) -> Label<'_, D> {
        match self.states.get(index) {
            None | Some(State::Unread) => Label::Unread,
            Some(State::Removed) => Label::Removed,
            Some(State::Unreadable(problem)) => Label::Unreadable(*problem),
            Some(State::Foreign(content)) => Label::Foreign(content),
            Some(State::Ready(history)) => Label::Ready(history.content()),
        }
    }

    /// Forgets the label of an image that is deleted, with its undo steps.
    ///
    /// Its edits must be on the disk before, see `Saver::settle`. Call this
    /// before the files are moved when the label is still `Unread`, and
    /// `put_back` when moving them fails. Otherwise a read in the background can
    /// find no file half way, the label counts as empty, and the next edit
    /// replaces the real one.
    pub fn remove(&mut self, index: usize) {
        if let Some(state) = self.states.get_mut(index)
            && !matches!(state, State::Removed)
        {
            *state = State::Removed;
            self.moves[index] += 1;
        }
    }

    /// Makes the label of a removed image `Unread`, so that it is read again.
    /// Call it after the files are back.
    pub fn put_back(&mut self, index: usize) {
        if let Some(state @ State::Removed) = self.states.get_mut(index) {
            *state = State::Unread;
            self.moves[index] += 1;
        }
    }

    /// `images` has to begin with the images that are here already. Does nothing
    /// when it is shorter.
    pub fn add(&mut self, images: Arc<[ImageFile]>) {
        if images.len() < self.images.len() {
            return;
        }
        self.states.resize_with(images.len(), || State::Unread);
        self.moves.resize(images.len(), 0);
        self.images = images;
    }

    /// Leaves out removed images. Nothing changes until the result is given to
    /// `finish_read`.
    pub fn read(&self, indices: Vec<usize>) -> Job<ReadLabels<D>> {
        // Not in the job: by the time it runs, the image may have been moved.
        let wanted: Vec<_> = indices
            .into_iter()
            .filter(|index| !matches!(self.states.get(*index), None | Some(State::Removed)))
            .map(|index| (index, self.moves[index]))
            .collect();
        let images = self.images.clone();
        let saver = self.saver.clone();
        let parse = self.format.parse.clone();
        Box::new(move || ReadLabels {
            labels: wanted
                .into_iter()
                .map(|(index, moves)| {
                    let text = saver.read(&label_path(&images[index].path));
                    ReadLabel {
                        index,
                        moves,
                        state: state(text, parse.as_ref()),
                    }
                })
                .collect(),
        })
    }

    /// Leaves labels alone that were read before, because they may have been
    /// edited since, and those of images that were removed or put back since the
    /// read was asked for.
    pub fn finish_read(&mut self, read: ReadLabels<D>) {
        for label in read.labels {
            if self.moves.get(label.index) != Some(&label.moves) {
                continue;
            }
            if let Some(state @ State::Unread) = self.states.get_mut(label.index) {
                *state = label.state;
            }
        }
    }

    pub fn can_edit(&self, index: usize) -> bool {
        self.editable(index).is_some()
    }

    /// Like `undo` and `redo`, returns whether the label changed. It is saved
    /// then. What was undone cannot be redone after an edit.
    pub fn edit(&mut self, index: usize, new: D) -> bool {
        self.change(index, |history| history.edit(new))
    }

    /// Each image has its own steps, 50 at most.
    pub fn undo(&mut self, index: usize) -> bool {
        self.change(index, History::undo)
    }

    pub fn redo(&mut self, index: usize) -> bool {
        self.change(index, History::redo)
    }

    pub fn can_undo(&self, index: usize) -> bool {
        self.editable(index).is_some_and(History::can_undo)
    }

    pub fn can_redo(&self, index: usize) -> bool {
        self.editable(index).is_some_and(History::can_redo)
    }

    /// Makes a `Foreign` label empty, so that it can be edited. The file stays
    /// as it is until the first edit; after that, its text is gone for good.
    /// Returns whether the label changed.
    pub fn start_over(&mut self, index: usize) -> bool {
        if self.read_only {
            return false;
        }
        let Some(state @ State::Foreign(_)) = self.states.get_mut(index) else {
            return false;
        };
        *state = State::Ready(History::new(D::default()));
        true
    }

    fn editable(&self, index: usize) -> Option<&History<D>> {
        match self.states.get(index)? {
            State::Ready(history) if !self.read_only => Some(history),
            _ => None,
        }
    }

    fn change(&mut self, index: usize, change: impl FnOnce(&mut History<D>) -> bool) -> bool {
        if self.read_only {
            return false;
        }
        let Some(State::Ready(history)) = self.states.get_mut(index) else {
            return false;
        };
        if !change(history) {
            return false;
        }
        let file = label_path(&self.images[index].path);
        let text = (self.format.to_text)(history.content());
        self.saver.save(&file, text);
        true
    }
}

fn state<D: PartialEq>(
    text: io::Result<Option<String>>,
    parse: &dyn Fn(&str) -> Parsed<D>,
) -> State<D> {
    match text {
        Ok(text) => match parse(&text.unwrap_or_default()) {
            Parsed {
                content,
                fits: true,
            } => State::Ready(History::new(content)),
            Parsed { content, .. } => State::Foreign(content),
        },
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            State::Unreadable(ReadProblem::NotText)
        }
        Err(_) => State::Unreadable(ReadProblem::Other),
    }
}
