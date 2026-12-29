//! Lets the installer see that the app is open.

#[cfg(test)]
mod tests;

use std::io;
use std::ptr;

use windows_sys::Win32::System::Threading::CreateMutexW;

/// The installer looks for this name, so changing it makes installers miss
/// apps that are open.
pub const MUTEX_NAME: &str = r"Local\Alweice-ML";

/// Keeps a mutex with this name until the process ends. Any number of processes
/// can hold the same name, so this does not stop a second window.
pub fn hold_mutex(name: &str) -> io::Result<()> {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: `name` ends with a zero and lives until the call returns, and the
    // security attributes may be null.
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() {
        return Err(io::Error::last_os_error());
    }
    // The handle stays open on purpose: Windows closes it when the process
    // ends, however it ends.
    Ok(())
}
