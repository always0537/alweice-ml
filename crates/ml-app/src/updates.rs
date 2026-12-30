use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use ml_ui::{Check, Problem, Release, Start, Updates, Version};
use ml_update::Source;

use crate::running::HeldMutex;

/// Updates from the place where versions are published. Only the program itself makes
/// one: a test must not reach the network or start an installer.
pub struct OnlineUpdates {
    current: Version,
    source: Source,
    folder: PathBuf,
    mutex: Option<&'static HeldMutex>,
}

impl OnlineUpdates {
    /// `folder` is for the downloads. Without the mutex the installer still looks for
    /// other windows itself.
    pub fn new(folder: PathBuf, mutex: Option<&'static HeldMutex>) -> Self {
        let current = Version::parse(env!("CARGO_PKG_VERSION"));
        Self {
            current: current.expect("Cargo only takes a version that can be read"),
            source: Source::current(),
            folder,
            mutex,
        }
    }
}

impl Updates for OnlineUpdates {
    fn current(&self) -> &Version {
        &self.current
    }

    fn check(&self) -> Result<Check, Problem> {
        ml_update::check(&self.source, &self.current)
    }

    fn download(
        &self,
        release: &Release,
        cancel: &AtomicBool,
        progress: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem> {
        let installer = ml_update::download(&self.source, release, &self.folder, cancel, progress)?;
        Ok(Box::new(|| installer.start()))
    }

    fn is_alone(&self) -> bool {
        self.mutex.is_none_or(HeldMutex::is_alone)
    }
}
