//! Updates that a test decides about. Nothing here reaches the network or starts
//! anything. The unit tests of the main window use it too.

#![allow(dead_code, reason = "each test program uses another part of this")]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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
    has_others: AtomicBool,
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
            has_others: AtomicBool::new(false),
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

    /// Downloads an installer that does this when it is started.
    pub fn on_start(&self, start: impl Fn() -> Result<(), Problem> + Send + Sync + 'static) {
        let start = Arc::new(start);
        self.on_download(move |_| {
            let start = start.clone();
            Ok(Box::new(move || start()))
        });
    }

    /// Whether another window of the app is open.
    pub fn set_others(&self, has_others: bool) {
        self.has_others.store(has_others, Ordering::Relaxed);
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
        !self.has_others.load(Ordering::Relaxed)
    }
}
