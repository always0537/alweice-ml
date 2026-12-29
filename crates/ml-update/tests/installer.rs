mod common;

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;

use common::{Server, public_key, release_files};
use ml_update::{Installer, Problem, Release, Source, Url, Version, download};
use tempfile::{TempDir, tempdir};

/// An installer with this content, downloaded into a new folder.
fn downloaded(content: &[u8]) -> (Installer, PathBuf, TempDir) {
    let server = Server::start(release_files("1.2.3", content));
    let source = Source {
        base: Url::parse(&server.url).unwrap(),
        public_key: Some(public_key()),
    };
    let release = Release {
        version: Version::new(1, 2, 3),
    };
    let folder = tempdir().unwrap();
    let cancel = AtomicBool::new(false);
    let installer = download(&source, &release, folder.path(), &cancel, &|_, _| {}).unwrap();
    let path = folder
        .path()
        .join(format!("download-{}-1", std::process::id()))
        .join("alweice-ml-1.2.3-setup.exe");
    assert!(path.exists());
    (installer, path, folder)
}

#[test]
fn the_installer_cannot_be_changed_while_it_is_held() {
    let (installer, path, _folder) = downloaded(b"setup");

    assert!(OpenOptions::new().write(true).open(&path).is_err());
    assert!(fs::rename(&path, path.with_extension("old")).is_err());
    assert!(fs::remove_file(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"setup");

    // It is the installer that protects the file, not the file itself.
    drop(installer);
    fs::remove_file(&path).unwrap();
}

#[test]
fn a_verified_installer_starts() {
    let program = fs::read(r"C:\Windows\System32\where.exe").unwrap();
    let (installer, path, _folder) = downloaded(&program);

    assert_eq!(installer.start(), Ok(()));

    // The temporary folder can only be removed after the program has ended.
    for _ in 0..100 {
        if fs::remove_file(&path).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn an_installer_that_cannot_start_is_reported() {
    let (installer, _, _folder) = downloaded(b"signed, but not a program");

    let result = installer.start();

    assert!(
        matches!(&result, Err(Problem::Io(reason)) if !reason.is_empty()),
        "{result:?}"
    );
}

#[test]
fn an_installer_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Installer>();
}
