mod history;

use std::io;
use std::sync::Arc;

use ml_files::{ImageFile, label_path};

use crate::saver::Saver;
use crate::session::Job;
use history::History;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed<D> {
    pub content: D,
    pub fits: bool,
}

pub struct Format<D> {
    #[allow(clippy::type_complexity)]
    pub parse: Arc<dyn Fn(&str) -> Parsed<D> + Send + Sync>,
    pub to_text: fn(&D) -> Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadProblem {
    NotText,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label<'a, D> {
    Unread,
    Removed,
    Unreadable(ReadProblem),
    Foreign(&'a D),
    Ready(&'a D),
}

pub struct ReadLabels<D> {
    labels: Vec<ReadLabel<D>>,
}

struct ReadLabel<D> {
    index: usize,
    moves: u64,
    state: State<D>,
}

pub struct LabelSet<D> {
    images: Arc<[ImageFile]>,
    saver: Saver,
    format: Format<D>,
    read_only: bool,
    states: Vec<State<D>>,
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

    pub fn count(&self) -> usize {
        self.states.len()
    }

    pub fn get(&self, index: usize) -> Label<'_, D> {
        match self.states.get(index) {
            None | Some(State::Unread) => Label::Unread,
            Some(State::Removed) => Label::Removed,
            Some(State::Unreadable(problem)) => Label::Unreadable(*problem),
            Some(State::Foreign(content)) => Label::Foreign(content),
            Some(State::Ready(history)) => Label::Ready(history.content()),
        }
    }

    pub fn remove(&mut self, index: usize) {
        if let Some(state) = self.states.get_mut(index)
            && !matches!(state, State::Removed)
        {
            *state = State::Removed;
            self.moves[index] += 1;
        }
    }

    pub fn put_back(&mut self, index: usize) {
        if let Some(state @ State::Removed) = self.states.get_mut(index) {
            *state = State::Unread;
            self.moves[index] += 1;
        }
    }

    pub fn add(&mut self, images: Arc<[ImageFile]>) {
        if images.len() < self.images.len() {
            return;
        }
        self.states.resize_with(images.len(), || State::Unread);
        self.moves.resize(images.len(), 0);
        self.images = images;
    }

    pub fn read(&self, indices: Vec<usize>) -> Job<ReadLabels<D>> {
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

    pub fn edit(&mut self, index: usize, new: D) -> bool {
        self.change(index, |history| history.edit(new))
    }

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
