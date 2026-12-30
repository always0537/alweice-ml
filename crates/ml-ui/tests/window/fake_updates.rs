//! Updates that a test decides about. Nothing here reaches the network.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ml_ui::{Check, Problem, Release, Start, Updates, Version};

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
        }
    }

    pub fn set_answer(&self, answer: Result<Check, Problem>) {
        *self.answer.lock().unwrap() = answer;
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
        _: &Release,
        _: &AtomicBool,
        _: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem> {
        panic!("this test does not download anything");
    }

    fn is_alone(&self) -> bool {
        true
    }
}
