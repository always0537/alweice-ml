use std::io;
use std::sync::Arc;

use ml_files::{ImageFile, label_path};

use crate::saver::Saver;
use crate::session::Job;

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
    /// Stays like this until the folder is opened again.
    Unreadable(ReadProblem),
    /// Not in the format of the mode.
    Foreign(&'a D),
    Ready(&'a D),
}

/// Labels on their way from the job of `LabelSet::read` to `finish_read` of the
/// same set.
pub struct ReadLabels<D> {
    labels: Vec<(usize, State<D>)>,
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
}

enum State<D> {
    Unread,
    Unreadable(ReadProblem),
    Foreign(D),
    Ready(D),
}

impl<D: Clone + PartialEq + Default + Send + 'static> LabelSet<D> {
    pub fn new(images: Arc<[ImageFile]>, saver: Saver, format: Format<D>, read_only: bool) -> Self {
        Self {
            states: images.iter().map(|_| State::Unread).collect(),
            images,
            saver,
            format,
            read_only,
        }
    }

    /// `Unread` also when there is no such image.
    pub fn get(&self, index: usize) -> Label<'_, D> {
        match self.states.get(index) {
            None | Some(State::Unread) => Label::Unread,
            Some(State::Unreadable(problem)) => Label::Unreadable(*problem),
            Some(State::Foreign(content)) => Label::Foreign(content),
            Some(State::Ready(content)) => Label::Ready(content),
        }
    }

    /// Nothing changes until the result is given to `finish_read`.
    pub fn read(&self, indices: Vec<usize>) -> Job<ReadLabels<D>> {
        let images = self.images.clone();
        let saver = self.saver.clone();
        let parse = self.format.parse.clone();
        Box::new(move || ReadLabels {
            labels: indices
                .into_iter()
                .filter_map(|index| {
                    let text = saver.read(&label_path(&images.get(index)?.path));
                    Some((index, state(text, parse.as_ref())))
                })
                .collect(),
        })
    }

    /// Leaves labels alone that were read before, because they may have been
    /// edited since.
    pub fn finish_read(&mut self, read: ReadLabels<D>) {
        for (index, label) in read.labels {
            if let Some(state @ State::Unread) = self.states.get_mut(index) {
                *state = label;
            }
        }
    }

    pub fn can_edit(&self, index: usize) -> bool {
        !self.read_only && matches!(self.get(index), Label::Ready(_))
    }

    /// Returns whether the label changed. It is saved then.
    pub fn edit(&mut self, index: usize, new: D) -> bool {
        let Some(content) = self.editable(index) else {
            return false;
        };
        if *content == new {
            return false;
        }
        *content = new;
        self.save(index);
        true
    }

    fn editable(&mut self, index: usize) -> Option<&mut D> {
        match self.states.get_mut(index) {
            Some(State::Ready(content)) if !self.read_only => Some(content),
            _ => None,
        }
    }

    fn save(&self, index: usize) {
        if let Label::Ready(content) = self.get(index) {
            let file = label_path(&self.images[index].path);
            self.saver.save(&file, (self.format.to_text)(content));
        }
    }
}

fn state<D>(text: io::Result<Option<String>>, parse: &dyn Fn(&str) -> Parsed<D>) -> State<D> {
    match text {
        Ok(text) => match parse(&text.unwrap_or_default()) {
            Parsed {
                content,
                fits: true,
            } => State::Ready(content),
            Parsed { content, .. } => State::Foreign(content),
        },
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            State::Unreadable(ReadProblem::NotText)
        }
        Err(_) => State::Unreadable(ReadProblem::Other),
    }
}
