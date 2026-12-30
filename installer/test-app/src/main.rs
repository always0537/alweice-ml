//! Stands in for the app when the installer is tested: it answers `--version`
//! and holds the same mutex, but opens no window and writes no files. With the feature
//! `update` and the option `--update` it also updates itself like the app does.

#![windows_subsystem = "windows"]

use std::env;
use std::io;
use std::ptr;
use std::thread;

#[cfg(feature = "update")]
mod update;

use windows_sys::Win32::System::Threading::CreateMutexW;

/// A test in `ml-app` checks that the app uses the same name.
const MUTEX_NAME: &str = r"Local\Alweice-ML";

const VERSION: &str = match option_env!("TEST_APP_VERSION") {
    Some(version) => version,
    None => "0.0.0",
};

fn main() -> io::Result<()> {
    if env::args_os().nth(1).is_some_and(|arg| arg == "--version") {
        println!("alweice-ml {VERSION}");
        return Ok(());
    }

    let name: Vec<u16> = MUTEX_NAME.encode_utf16().chain([0]).collect();
    // SAFETY: `name` ends with a zero and lives until the call returns, and the
    // security attributes may be null.
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() {
        return Err(io::Error::last_os_error());
    }
    #[cfg(feature = "update")]
    if env::args_os().nth(1).is_some_and(|arg| arg == "--update") {
        return update::run(VERSION);
    }
    // The test ends this process, and Windows then closes the mutex.
    loop {
        thread::park();
    }
}
