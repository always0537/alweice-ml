use std::env;
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;

use ml_update::{Check, Problem, Source, Version, check, download};

/// The mutex is held for this long after the installer was started. The installer has to
/// wait for it.
const STAYS_OPEN: Duration = Duration::from_secs(2);

pub fn run(version: &str) -> io::Result<()> {
    let version = Version::parse(version).map_err(io::Error::other)?;
    let source = Source::current();
    let Check::New(release) = check(&source, &version).map_err(failed)? else {
        return Err(io::Error::other("there is no newer version"));
    };
    let folder = env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    let folder = Path::new(&folder).join("Alweice-ML").join("update");
    let installer = download(
        &source,
        &release,
        &folder,
        &AtomicBool::new(false),
        &|_, _| {},
    )
    .map_err(failed)?;
    installer.start().map_err(failed)?;
    thread::sleep(STAYS_OPEN);
    Ok(())
}

fn failed(problem: Problem) -> io::Error {
    io::Error::other(format!("{problem:?}"))
}
