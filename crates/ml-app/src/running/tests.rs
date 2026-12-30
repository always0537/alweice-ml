use std::process;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

use super::*;

fn exists(name: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: `name` ends with a zero and lives until the call returns.
    let mutex = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    if mutex.is_null() {
        return false;
    }
    // SAFETY: the handle was just opened and is not used again.
    unsafe { CloseHandle(mutex) };
    true
}

#[test]
fn a_held_mutex_can_be_found_and_held_again() {
    let name = format!(r"Local\Alweice-ML-test-{}", process::id());
    assert!(!exists(&name));

    let first = hold_mutex(&name).unwrap();
    assert!(exists(&name));

    let second = hold_mutex(&name).unwrap();
    drop(first);
    assert!(exists(&name));
    drop(second);
    assert!(!exists(&name));
}

#[test]
fn another_handle_is_noticed_as_long_as_it_is_open() {
    let name = format!(r"Local\Alweice-ML-test-alone-{}", process::id());
    let mutex = hold_mutex(&name).unwrap();
    assert!(mutex.is_alone());

    let other = hold_mutex(&name).unwrap();
    assert!(!mutex.is_alone());
    assert!(!other.is_alone());

    drop(other);
    assert!(mutex.is_alone());
    assert!(exists(&name));
}

#[test]
fn the_installer_and_its_test_app_use_the_same_name() {
    let installer = include_str!("../../../../installer/alweice-ml.iss");
    let line = format!("#define AppMutexName \"{MUTEX_NAME}\"");
    assert!(installer.lines().any(|found| found == line));

    let test_app = include_str!("../../../../installer/test-app/src/main.rs");
    let line = format!("const MUTEX_NAME: &str = r\"{MUTEX_NAME}\";");
    assert!(test_app.lines().any(|found| found == line));
}
