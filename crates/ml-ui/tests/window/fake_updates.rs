//! Updates that a test decides about. Nothing here reaches the network.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ml_ui::{Check, Problem, Release, Start, Updates, Version};

type Download = dyn FnMut(&dyn Fn(u64, u64)) -> Result<Start, Problem> + Send;

/// The version that runs.
pub const CURRENT: Version = Version::new(1, 2, 3);
pub const NEWER: Version = Version::new(1, 3, 0);

pub fn newer() -> Check {
    Check::New(Release { version: NEWER })
}

pub struct FakeUpdates {
    current: Version,
    answer: Mutex<Result<Check, Problem>>,
    checks: AtomicUsize,
    download: Mutex<Box<Download>>,
    downloads: AtomicUsize,
}

impl Default for FakeUpdates {
    fn default() -> Self {
        Self::with_answer(Ok(Check::UpToDate))
    }
}

impl FakeUpdates {
    pub fn with_answer(answer: Result<Check, Problem>) -> Self {
        Self {
            current: CURRENT,
            answer: Mutex::new(answer),
            checks: AtomicUsize::new(0),
            download: Mutex::new(Box::new(|_| panic!("this test does not download anything"))),
            downloads: AtomicUsize::new(0),
        }
    }

    pub fn set_answer(&self, answer: Result<Check, Problem>) {
        *self.answer.lock().unwrap() = answer;
    }

    pub fn on_download(
        &self,
        download: impl FnMut(&dyn Fn(u64, u64)) -> Result<Start, Problem> + Send + 'static,
    ) {
        *self.download.lock().unwrap() = Box::new(download);
    }

    /// How many downloads have begun and were not cancelled before that.
    pub fn downloads(&self) -> usize {
        self.downloads.load(Ordering::Relaxed)
    }

    /// How many checks have begun.
    pub fn checks(&self) -> usize {
        self.checks.load(Ordering::Relaxed)
    }
}

impl Updates for FakeUpdates {
    fn current(&self) -> &Version {
        &self.current
    }

    fn check(&self) -> Result<Check, Problem> {
        self.checks.fetch_add(1, Ordering::Relaxed);
        self.answer.lock().unwrap().clone()
    }

    fn download(
        &self,
        release: &Release,
        cancel: &AtomicBool,
        progress: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem> {
        assert_eq!(release.version, NEWER);
        if cancel.load(Ordering::Relaxed) {
            return Err(Problem::Cancelled);
        }
        self.downloads.fetch_add(1, Ordering::Relaxed);
        (self.download.lock().unwrap())(progress)
    }

    fn is_alone(&self) -> bool {
        true
    }
}
