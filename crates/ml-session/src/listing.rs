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
    /// is `None`.
    remembered: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Listed,
    /// Does not match the filter.
    Hidden,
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
        self.states.fill(others);
        for index in matches.unwrap_or_default() {
            if let Some(state) = self.states.get_mut(*index) {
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

    fn update_shown(&mut self) {
        self.shown = (0..self.states.len())
            .filter(|index| self.states[*index] == State::Listed)
            .collect();
    }
}
