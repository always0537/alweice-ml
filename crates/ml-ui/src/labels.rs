#[cfg(test)]
mod tests;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task};
use ml_session::{Job, Label, LabelSet, ReadLabels};

const BATCH: usize = 64;

/// The labels of a folder, read in the background until all are there. Observers
/// are notified after each batch and each change.
pub struct Labels<D> {
    set: LabelSet<D>,
    current: usize,
    visible: Vec<usize>,
    is_reading: bool,
    /// Dropping it is what discards the batch on its way.
    _reading: Task<()>,
}

impl<D: Clone + PartialEq + Default + Send + 'static> Labels<D> {
    pub fn new(set: LabelSet<D>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            set,
            current: 0,
            visible: Vec::new(),
            is_reading: false,
            _reading: Task::ready(()),
        };
        this.read_unread(cx);
        this
    }

    /// Does nothing when labels are being read: that goes on until none is left.
    fn read_unread(&mut self, cx: &mut Context<Self>) {
        if self.is_reading || self.next_batch().is_empty() {
            return;
        }
        self.is_reading = true;
        self._reading = cx.spawn(async move |this, cx| {
            while let Ok(Some(read)) = this.update(cx, |this, _| this.next_read()) {
                let labels = cx.background_spawn(async move { read() }).await;
                let finished = this.update(cx, |this, cx| {
                    this.set.finish_read(labels);
                    cx.notify();
                });
                if finished.is_err() {
                    return;
                }
            }
        });
    }

    /// Reads these before the others, from the next batch on.
    pub fn first(&mut self, current: usize, visible: Vec<usize>) {
        self.current = current;
        self.visible = visible;
    }

    pub fn set(&self) -> &LabelSet<D> {
        &self.set
    }

    /// How many labels are read, and how many there are. Deleted images do not count.
    pub fn progress(&self) -> (usize, usize) {
        progress(&self.set)
    }

    /// Also starts reading again when a label is `Unread` after that.
    pub fn change<R>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut LabelSet<D>) -> R,
    ) -> R {
        let result = change(&mut self.set);
        self.read_unread(cx);
        cx.notify();
        result
    }

    /// `None` when every label was read, which ends the reading.
    fn next_read(&mut self) -> Option<Job<ReadLabels<D>>> {
        let batch = self.next_batch();
        self.is_reading = !batch.is_empty();
        self.is_reading.then(|| self.set.read(batch))
    }

    fn next_batch(&self) -> Vec<usize> {
        next_batch(self.set.count(), self.current, &self.visible, |index| {
            matches!(self.set.get(index), Label::Unread)
        })
    }
}

/// See `Labels::progress`.
pub fn progress<D: Clone + PartialEq + Default + Send + 'static>(
    set: &LabelSet<D>,
) -> (usize, usize) {
    let mut read = 0;
    let mut all = 0;
    for index in 0..set.count() {
        match set.get(index) {
            Label::Removed => {}
            Label::Unread => all += 1,
            Label::Unreadable(_) | Label::Foreign(_) | Label::Ready(_) => {
                read += 1;
                all += 1;
            }
        }
    }
    (read, all)
}

/// The current image, then the visible ones, then the others in their order.
fn next_batch(
    count: usize,
    current: usize,
    visible: &[usize],
    is_unread: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let is_urgent = |index: &usize| *index == current || visible.contains(index);
    let current_first = (current < count).then_some(current).into_iter();
    current_first
        .chain(visible.iter().copied().filter(|index| *index != current))
        .chain((0..count).filter(|index| !is_urgent(index)))
        .filter(|index| *index < count && is_unread(*index))
        .take(BATCH)
        .collect()
}
