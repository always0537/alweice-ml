use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task, Window};
use ml_update::{Problem, Release};

use super::{State, Updating};
use crate::main_view::MainView;
use crate::updates::Start;

/// Dropping it cancels the download and discards the result, also when that is there
/// already.
pub struct Download {
    cancel: Arc<AtomicBool>,
    pub amount: Amount,
    _task: Task<()>,
}

impl Download {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// As much as the screen tells. The rest of the progress is not worth drawing for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    Percent(u64),
    /// Tenths of a megabyte, because nobody knows how many there will be.
    Tenths(u64),
}

impl Amount {
    /// `total` is 0 when nobody knows.
    pub fn new(done: u64, total: u64) -> Self {
        const MB: u64 = 1024 * 1024;
        match (done * 100).checked_div(total) {
            Some(percent) => Self::Percent(percent.min(100)),
            None => Self::Tenths(done * 10 / MB),
        }
    }

    pub fn text(self) -> String {
        match self {
            Self::Percent(percent) => format!("{percent}%"),
            Self::Tenths(tenths) => format!("{}.{} MB", tenths / 10, tenths % 10),
        }
    }
}

impl Updating {
    /// Does not wait for the download to stop.
    pub fn cancel_download(&self) {
        if let State::Downloading(_, download) = &self.state {
            download.cancel();
        }
    }
}

impl MainView {
    pub(super) fn download_update(
        &mut self,
        release: Release,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cancel = Arc::new(AtomicBool::new(false));
        let bytes = Arc::new((AtomicU64::new(0), AtomicU64::new(0)));
        // The progress comes with each piece of the file. One signal is enough: whoever
        // gets it looks at the newest numbers.
        let (sender, changes) = async_channel::bounded(1);
        let downloaded = cx.background_spawn({
            let updates = self.updating.updates.clone();
            let (release, cancel, bytes) = (release.clone(), cancel.clone(), bytes.clone());
            async move {
                updates.download(&release, &cancel, &|done, total| {
                    bytes.0.store(done, Ordering::Relaxed);
                    bytes.1.store(total, Ordering::Relaxed);
                    // Fails when a signal waits already or nobody waits for the result.
                    let _ = sender.try_send(());
                })
            }
        });
        let task = cx.spawn_in(window, async move |this, cx| {
            // Ends when the download drops the sender.
            while changes.recv().await.is_ok() {
                let (done, total) = &*bytes;
                let amount =
                    Amount::new(done.load(Ordering::Relaxed), total.load(Ordering::Relaxed));
                this.update(cx, |this, cx| this.set_amount(amount, cx)).ok();
            }
            let result = downloaded.await;
            this.update_in(cx, |this, window, cx| this.end_download(result, window, cx))
                .ok();
        });
        let download = Download {
            cancel,
            amount: Amount::Percent(0),
            _task: task,
        };
        self.set_updating(State::Downloading(release, download), window, cx);
    }

    pub(super) fn set_amount(&mut self, amount: Amount, cx: &mut Context<Self>) {
        if let State::Downloading(_, download) = &mut self.updating.state
            && download.amount != amount
        {
            download.amount = amount;
            cx.notify();
        }
    }

    fn end_download(
        &mut self,
        result: Result<Start, Problem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let State::Downloading(release, _) = &self.updating.state else {
            return;
        };
        let release = release.clone();
        let state = match result {
            // Nothing installs it yet.
            Ok(_) | Err(Problem::Cancelled) => State::New(release),
            Err(problem) => State::Stopped(release, problem),
        };
        self.set_updating(state, window, cx);
    }
}

#[cfg(test)]
impl Download {
    /// Goes on for as long as the test wants.
    pub fn held(cancel: Arc<AtomicBool>) -> Self {
        Self {
            cancel,
            amount: Amount::Percent(0),
            _task: Task::ready(()),
        }
    }
}
