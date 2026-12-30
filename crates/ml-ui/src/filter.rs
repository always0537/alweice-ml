#[cfg(test)]
mod tests;

use ml_session::{Label, LabelSet};

use crate::labels::progress;

pub type Matches<D> = Box<dyn Fn(Label<D>) -> bool>;

pub struct Filter<D> {
    stage: Stage<D>,
}

enum Stage<D> {
    Off,
    Waiting(Matches<D>),
    Done(usize),
}

impl<D> Default for Filter<D> {
    fn default() -> Self {
        Self { stage: Stage::Off }
    }
}

impl<D: Clone + PartialEq + Default + Send + 'static> Filter<D> {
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

    pub fn found(&self) -> Option<usize> {
        match self.stage {
            Stage::Done(count) => Some(count),
            Stage::Off | Stage::Waiting(_) => None,
        }
    }
}
