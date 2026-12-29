#[cfg(test)]
mod tests;

use std::ops::Range;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task};
use ml_session::{Job, Label, LabelSet, ReadLabels};

const BATCH: usize = 64;

/// The labels of a folder, read in the background until all are there. Observers
/// are notified after each batch and each change.
pub struct Labels<D> {
    set: LabelSet<D>,
    current: usize,
    visible: Range<usize>,
    /// Dropping it is what discards the batch on its way.
    _reading: Task<()>,
}

impl<D: Clone + PartialEq + Default + Send + 'static> Labels<D> {
    pub fn new(set: LabelSet<D>, cx: &mut Context<Self>) -> Self {
        let reading = cx.spawn(async move |this, cx| {
            while let Ok(Some(read)) = this.read_with(cx, |this, _| this.next_read()) {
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
        Self {
            set,
            current: 0,
            visible: 0..0,
            _reading: reading,
        }
    }

    /// Reads these before the others, from the next batch on.
    pub fn first(&mut self, current: usize, visible: Range<usize>) {
        self.current = current;
        self.visible = visible;
    }

    pub fn set(&self) -> &LabelSet<D> {
        &self.set
    }

    pub fn change<R>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut LabelSet<D>) -> R,
    ) -> R {
        let result = change(&mut self.set);
        cx.notify();
        result
    }

    /// `None` when every label was read.
    fn next_read(&self) -> Option<Job<ReadLabels<D>>> {
        let batch = next_batch(
            self.set.count(),
            self.current,
            self.visible.clone(),
            |index| matches!(self.set.get(index), Label::Unread),
        );
        (!batch.is_empty()).then(|| self.set.read(batch))
    }
}

/// The current image, then the visible ones, then the others in their order.
fn next_batch(
    count: usize,
    current: usize,
    visible: Range<usize>,
    is_unread: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let visible = visible.start..visible.end.min(count);
    let is_urgent = |index: &usize| *index == current || visible.contains(index);
    let current_first = (current < count).then_some(current).into_iter();
    current_first
        .chain(visible.clone().filter(|index| *index != current))
        .chain((0..count).filter(|index| !is_urgent(index)))
        .filter(|index| is_unread(*index))
        .take(BATCH)
        .collect()
}
