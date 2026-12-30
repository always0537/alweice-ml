#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::mem;
use std::sync::Arc;

use ml_files::ImageFile;

#[derive(Clone)]
pub struct Listing {
    states: Vec<State>,
    order: Vec<usize>,
    shown: Arc<[usize]>,
    index: Option<usize>,
    remembered: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Listed,
    Hidden,
    Removed,
}

impl Listing {
    pub fn new(count: usize, index: usize) -> Self {
        Self {
            states: vec![State::Listed; count],
            order: (0..count).collect(),
            shown: (0..count).collect(),
            index: count.checked_sub(1).map(|last| index.min(last)),
            remembered: None,
        }
    }

    pub fn shown(&self) -> &Arc<[usize]> {
        &self.shown
    }

    pub fn index(&self) -> Option<usize> {
        self.index
    }

    pub fn place(&self) -> Option<usize> {
        let index = self.index?;
        let before = self.shown.iter().position(|shown| *shown == index)?;
        Some(before + 1)
    }

    pub fn position(&self) -> Option<usize> {
        let index = self.index?;
        let before = self.order.iter().take_while(|other| **other != index);
        Some(before.filter(|other| !self.is_removed(**other)).count())
    }

    pub fn is_removed(&self, index: usize) -> bool {
        self.states.get(index) == Some(&State::Removed)
    }

    pub fn go_to(&mut self, index: usize) {
        if self.states.get(index) == Some(&State::Listed) {
            self.index = Some(index);
        }
    }

    pub fn go_to_place(&mut self, place: usize) {
        let index = place
            .checked_sub(1)
            .and_then(|before| self.shown.get(before));
        if let Some(index) = index {
            self.index = Some(*index);
        }
    }

    pub fn list_only(&mut self, matches: Option<&[usize]>) {
        let others = match matches {
            None => State::Listed,
            Some(_) => State::Hidden,
        };
        for state in &mut self.states {
            if *state != State::Removed {
                *state = others;
            }
        }
        for index in matches.unwrap_or_default() {
            if let Some(state @ State::Hidden) = self.states.get_mut(*index) {
                *state = State::Listed;
            }
        }
        self.update_shown();

        let current = self.index.or(self.remembered);
        self.index = current
            .filter(|index| self.states[*index] == State::Listed)
            .or(self.shown.first().copied());
        self.remembered = match self.index {
            Some(_) => None,
            None => current,
        };
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.states.len() || self.is_removed(index) {
            return false;
        }
        if self.index.or(self.remembered) == Some(index) {
            let next = self.neighbor(index, |state| state == State::Listed);
            self.remembered = match next {
                Some(_) => None,
                None => self.neighbor(index, |state| state != State::Removed),
            };
            self.index = next;
        }
        self.states[index] = State::Removed;
        self.update_shown();
        true
    }

    pub fn put_back(&mut self, index: usize) -> bool {
        if !self.is_removed(index) {
            return false;
        }
        self.states[index] = State::Listed;
        self.update_shown();
        self.index = Some(index);
        self.remembered = None;
        true
    }

    pub fn bring_back(&mut self, removed: &[usize], images: &[ImageFile]) {
        for index in removed {
            self.states[*index] = State::Listed;
        }
        self.add(images);
        self.update_shown();
        if self.index.is_none() {
            self.index = self.shown.first().copied();
            self.remembered = None;
        }
    }

    fn add(&mut self, images: &[ImageFile]) {
        let path = |index: usize| path_text(&images[index]);
        let mut new: Vec<_> = (self.states.len()..images.len()).collect();
        new.sort_by_cached_key(|index| path(*index));
        self.states.resize(images.len(), State::Listed);

        let mut new = new.into_iter().peekable();
        for index in mem::take(&mut self.order) {
            while let Some(new) = new.next_if(|new| path(*new) < path(index)) {
                self.order.push(new);
            }
            self.order.push(index);
        }
        self.order.extend(new);
    }

    fn neighbor(&self, index: usize, is_wanted: impl Fn(State) -> bool) -> Option<usize> {
        let at = self.order.iter().position(|other| *other == index)?;
        let is_wanted = |index: &&usize| is_wanted(self.states[**index]);
        self.order[at + 1..]
            .iter()
            .find(is_wanted)
            .or_else(|| self.order[..at].iter().rev().find(is_wanted))
            .copied()
    }

    fn update_shown(&mut self) {
        self.shown = self
            .order
            .iter()
            .copied()
            .filter(|index| self.states[*index] == State::Listed)
            .collect();
    }
}

/// `PathBuf` compares part by part, which is not the order of a scan.
fn path_text(image: &ImageFile) -> Cow<'_, str> {
    image.path.to_string_lossy()
}
