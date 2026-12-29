#[cfg(test)]
mod tests;

use std::sync::Arc;

/// Which images of a folder are listed and which of them is the current one.
/// Images go by their index in the folder, which never changes. Knows nothing
/// about files.
#[derive(Clone)]
pub struct Listing {
    /// One for each image.
    states: Vec<State>,
    /// The images that are `Listed`.
    shown: Arc<[usize]>,
    /// Always in `shown`; `None` only when that is empty.
    index: Option<usize>,
    /// The image to go back to once images are listed again. Only while `index`
    /// is `None`, and never a removed one.
    remembered: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Listed,
    /// Does not match the filter.
    Hidden,
    /// Deleted. Keeps its index, so that no other image ever gets it.
    Removed,
}

impl Listing {
    /// Lists all images. `index` is only used when there is such an image.
    pub fn new(count: usize, index: usize) -> Self {
        Self {
            states: vec![State::Listed; count],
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

    /// Where the current image is in `shown`, from 1.
    pub fn place(&self) -> Option<usize> {
        let index = self.index?;
        let before = self.shown.iter().position(|shown| *shown == index)?;
        Some(before + 1)
    }

    /// How many images that are not removed come before the current one. A new
    /// scan of the folder finds the current image there.
    pub fn position(&self) -> Option<usize> {
        let index = self.index?;
        let before = (0..index).filter(|index| !self.is_removed(*index));
        Some(before.count())
    }

    pub fn is_removed(&self, index: usize) -> bool {
        self.states.get(index) == Some(&State::Removed)
    }

    /// Does nothing when the image is not listed.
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

    /// `None` lists all images. Stays at the current image when it is listed,
    /// and goes to the first one otherwise.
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

    /// The next listed image becomes the current one when it was this one, or the
    /// one before when there is none. Returns whether the image was there to be
    /// removed.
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

    /// Lists a removed image again, also when it does not match the filter, and
    /// goes to it. Returns whether it was removed.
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

    /// The first such image after this one, or else the last one before it.
    fn neighbor(&self, index: usize, is_wanted: impl Fn(State) -> bool) -> Option<usize> {
        let is_wanted = |index: &usize| is_wanted(self.states[*index]);
        (index + 1..self.states.len())
            .find(is_wanted)
            .or_else(|| (0..index).rev().find(is_wanted))
    }

    fn update_shown(&mut self) {
        self.shown = (0..self.states.len())
            .filter(|index| self.states[*index] == State::Listed)
            .collect();
    }
}
