use std::sync::atomic::AtomicBool;

use ml_update::{Check, Problem, Release, Version};

/// Where newer versions of the app come from. `check` and `download` can wait for the
/// network and the disk, so they are called in the background.
pub trait Updates: Send + Sync {
    fn current(&self) -> &Version;

    fn check(&self) -> Result<Check, Problem>;

    /// `progress` gets the bytes so far and the bytes in total, which are 0 when
    /// nobody knows.
    fn download(
        &self,
        release: &Release,
        cancel: &AtomicBool,
        progress: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem>;

    /// Whether no other window of the app is open. An installer cannot replace the
    /// program as long as there is one.
    fn is_alone(&self) -> bool;
}

/// Starts the installer that was downloaded. Is called in the background too.
pub type Start = Box<dyn FnOnce() -> Result<(), Problem> + Send>;
