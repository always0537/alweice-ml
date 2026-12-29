//! When a filter looks at the labels of a folder. What it looks for is up to the mode.

#[cfg(test)]
mod tests;

use ml_session::{Label, LabelSet};

use crate::labels::progress;

/// Whether an image with this label is wanted. Never asked about deleted images.
pub type Matches<D> = Box<dyn Fn(Label<D>) -> bool>;

/// Looks for the wanted images once after each change of the condition, as soon as
/// every label is read. It does not look again when labels change after that:
/// otherwise an image could disappear while the user edits it.
pub struct Filter<D> {
    stage: Stage<D>,
}

enum Stage<D> {
    Off,
    /// Labels are still being read.
    Waiting(Matches<D>),
    /// How many images were found.
    Done(usize),
}

impl<D> Default for Filter<D> {
    fn default() -> Self {
        Self { stage: Stage::Off }
    }
}

impl<D: Clone + PartialEq + Default + Send + 'static> Filter<D> {
    /// `None` is no condition. Returns what `Desk::list_only` has to be called with,
    /// or `None` when that is not known yet. The list stays as it is then.
    pub fn change(
        &mut self,
        matches: Option<Matches<D>>,
        set: &LabelSet<D>,
    ) -> Option<Option<Vec<usize>>> {
        let Some(matches) = matches else {
            self.stage = Stage::Off;
            return Some(None);
        };
        self.stage = Stage::Waiting(matches);
        self.labels_changed(set).map(Some)
    }

    /// Call it each time `Labels` notifies. Returns the images to list when this was
    /// what the filter waited for.
    pub fn labels_changed(&mut self, set: &LabelSet<D>) -> Option<Vec<usize>> {
        let Stage::Waiting(matches) = &self.stage else {
            return None;
        };
        let (read, all) = progress(set);
        if read < all {
            return None;
        }
        let found: Vec<_> = (0..set.count())
            .filter(|index| match set.get(*index) {
                Label::Removed => false,
                label => matches(label),
            })
            .collect();
        self.stage = Stage::Done(found.len());
        Some(found)
    }

    pub fn is_waiting(&self) -> bool {
        matches!(self.stage, Stage::Waiting(_))
    }

    /// How many images there were when the filter looked. `None` without a condition
    /// and while it waits.
    pub fn found(&self) -> Option<usize> {
        match self.stage {
            Stage::Done(count) => Some(count),
            Stage::Off | Stage::Waiting(_) => None,
        }
    }
}
