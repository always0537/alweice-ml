use std::sync::atomic::AtomicBool;

use ml_update::{Check, Problem, Release, Version};

pub trait Updates: Send + Sync {
    fn current(&self) -> &Version;

    fn check(&self) -> Result<Check, Problem>;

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

pub type Start = Box<dyn FnOnce() -> Result<(), Problem> + Send>;
