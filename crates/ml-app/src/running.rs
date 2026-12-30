#[cfg(test)]
mod tests;

use std::io;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::ptr;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// The installer looks for this name.
pub const MUTEX_NAME: &str = r"Local\Alweice-ML";

pub struct HeldMutex {
    name: Vec<u16>,
    handle: Mutex<Option<OwnedHandle>>,
}

pub fn hold_mutex(name: &str) -> io::Result<HeldMutex> {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let (handle, _) = open(&name)?;
    Ok(HeldMutex {
        name,
        handle: Mutex::new(Some(handle)),
    })
}

impl HeldMutex {
    pub fn is_alone(&self) -> bool {
        let mut handle = self.handle.lock().unwrap();
        // Windows does not count the handles of a mutex. It only tells whether there
        // was one before, so our own has to go first.
        *handle = None;
        match open(&self.name) {
            Ok((own, existed)) => {
                *handle = Some(own);
                !existed
            }
            Err(_) => true,
        }
    }
}

/// `name` has to end with a zero.
fn open(name: &[u16]) -> io::Result<(OwnedHandle, bool)> {
    assert_eq!(name.last(), Some(&0));
    // SAFETY: `name` ends with a zero and lives until the call returns, and the
    // security attributes may be null.
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
    // Before anything else, because any other call can change it.
    // SAFETY: it has no conditions.
    let error = unsafe { GetLastError() };
    if mutex.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    // SAFETY: the handle was just opened, and nothing else closes it.
    let handle = unsafe { OwnedHandle::from_raw_handle(mutex) };
    Ok((handle, error == ERROR_ALREADY_EXISTS))
}
