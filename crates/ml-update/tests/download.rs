mod common;

use std::cell::RefCell;
use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Reply, Server, installer_path, public_key, release_files, signature_path, sums_path};
use ml_update::{Installer, Problem, Release, Source, Url, Version, download};
use tempfile::tempdir;

const VERSION: &str = "1.2.3";
const INSTALLER: &str = "alweice-ml-1.2.3-setup.exe";

fn source(server: &Server) -> Source {
    Source {
        base: Url::parse(&server.url).unwrap(),
        public_key: Some(public_key()),
    }
}

fn release() -> Release {
    Release {
        version: Version::parse(VERSION).unwrap(),
    }
}

fn download_from(server: &Server, folder: &Path) -> Result<Installer, Problem> {
    download(
        &source(server),
        &release(),
        folder,
        &AtomicBool::new(false),
        &|_, _| {},
    )
}

/// The files of a signed release, with another answer at `path`.
fn release_with(installer: &[u8], path: &str, reply: Reply) -> Vec<(String, Reply)> {
    let mut files = release_files(VERSION, installer);
    files.retain(|(known, _)| known != path);
    files.push((path.to_string(), reply));
    files
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The folder of the only download in `folder`.
fn only_download(folder: &Path) -> PathBuf {
    let names = names_in(folder);
    assert_eq!(names.len(), 1, "{names:?}");
    folder.join(&names[0])
}

/// Downloads from `files`, which has to fail and leave nothing.
fn failed_download(files: Vec<(String, Reply)>) -> (Problem, Vec<String>) {
    let server = Server::start(files);
    let folder = tempdir().unwrap();
    let problem = download_from(&server, folder.path()).unwrap_err();
    assert_eq!(names_in(folder.path()), Vec::<String>::new());
    (problem, server.requests())
}

#[test]
fn a_signed_installer_is_downloaded() {
    let content: Vec<u8> = (0..3_000_000_u32).flat_map(u32::to_le_bytes).collect();
    let length = content.len() as u64;
    let server = Server::start(release_files(VERSION, &content));
    let folder = tempdir().unwrap();
    let reports = RefCell::new(Vec::new());

    let installer = download(
        &source(&server),
        &release(),
        folder.path(),
        &AtomicBool::new(false),
        &|received, total| reports.borrow_mut().push((received, total)),
    )
    .unwrap();

    let own_folder = only_download(folder.path());
    let name = own_folder.file_name().unwrap().to_str().unwrap();
    assert_eq!(name, format!("download-{}-1", std::process::id()));
    assert_eq!(names_in(&own_folder), [INSTALLER]);
    assert!(fs::read(own_folder.join(INSTALLER)).unwrap() == content);
    let reports = reports.into_inner();
    assert!(reports.is_sorted_by(|a, b| a.0 < b.0), "{reports:?}");
    assert!(reports.iter().all(|report| report.1 == length));
    assert_eq!(reports.last(), Some(&(length, length)));
    drop(installer);
}

#[test]
fn the_total_is_zero_when_the_server_does_not_say() {
    let reply = Reply::file("setup").with_length(None);
    let server = Server::start(release_with(b"setup", &installer_path(VERSION), reply));
    let folder = tempdir().unwrap();
    let last = RefCell::new(None);

    let result = download(
        &source(&server),
        &release(),
        folder.path(),
        &AtomicBool::new(false),
        &|received, total| *last.borrow_mut() = Some((received, total)),
    );

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(last.into_inner(), Some((5, 0)));
}

#[test]
fn nothing_is_asked_without_a_key() {
    let server = Server::start(release_files(VERSION, b"setup"));
    let source = Source {
        public_key: None,
        ..source(&server)
    };
    let folder = tempdir().unwrap();

    let result = download(
        &source,
        &release(),
        folder.path(),
        &AtomicBool::new(false),
        &|_, _| {},
    );

    assert_eq!(result.unwrap_err(), Problem::NoKey);
    assert_eq!(server.requests(), Vec::<String>::new());
}

#[test]
fn nothing_is_downloaded_without_a_valid_signature() {
    let other = release_files(VERSION, b"another installer");
    let (_, other_signature) = other
        .into_iter()
        .find(|(path, _)| *path == signature_path(VERSION))
        .unwrap();
    for signature in [other_signature, Reply::file(""), Reply::file("not base64!")] {
        let files = release_with(b"setup", &signature_path(VERSION), signature);

        let (problem, requests) = failed_download(files);

        assert_eq!(problem, Problem::Invalid);
        assert_eq!(requests, [sums_path(VERSION), signature_path(VERSION)]);
    }
}

#[test]
fn an_old_release_cannot_pass_for_a_new_one() {
    let old = release_files("1.0.0", b"old setup");
    let moved = old
        .into_iter()
        .map(|(path, reply)| (path.replace("1.0.0", VERSION), reply))
        .collect();

    let (problem, _) = failed_download(moved);

    assert_eq!(problem, Problem::Invalid);
}

#[test]
fn a_changed_installer_is_thrown_away() {
    for changed in ["Setup", "setup and more", "set"] {
        let files = release_with(b"setup", &installer_path(VERSION), Reply::file(changed));
        assert_eq!(failed_download(files).0, Problem::Invalid, "{changed}");
    }
}

#[test]
fn a_broken_download_is_thrown_away() {
    let cut_off = Reply::file("set").with_length(Some(5));
    let files = release_with(b"setup", &installer_path(VERSION), cut_off);
    let (problem, _) = failed_download(files);
    assert!(
        matches!(&problem, Problem::Offline(reason) if !reason.is_empty()),
        "{problem:?}"
    );

    for path in [
        sums_path(VERSION),
        signature_path(VERSION),
        installer_path(VERSION),
    ] {
        let files = release_with(b"setup", &path, Reply::status(404));
        assert_eq!(failed_download(files).0, Problem::NotFound, "{path}");
    }
}

#[test]
fn an_installer_that_is_too_large_is_not_read() {
    // Reading would fail as `Offline`, because nothing follows.
    let huge = Reply::file("").with_length(Some(500 * 1024 * 1024 + 1));
    let files = release_with(b"setup", &installer_path(VERSION), huge);

    assert_eq!(failed_download(files).0, Problem::Invalid);
}

#[test]
fn a_download_can_be_cancelled() {
    let server = Server::start(release_files(VERSION, &vec![1; 1_000_000]));
    let folder = tempdir().unwrap();

    let cancel = AtomicBool::new(false);
    let reports = RefCell::new(0);
    let result = download(
        &source(&server),
        &release(),
        folder.path(),
        &cancel,
        &|_, _| {
            *reports.borrow_mut() += 1;
            cancel.store(true, Ordering::Relaxed);
        },
    );
    assert_eq!(result.unwrap_err(), Problem::Cancelled);
    assert_eq!(reports.into_inner(), 1);
    assert_eq!(names_in(folder.path()), Vec::<String>::new());

    let asked = server.requests().len();
    let result = download(
        &source(&server),
        &release(),
        folder.path(),
        &AtomicBool::new(true),
        &|_, _| {},
    );
    assert_eq!(result.unwrap_err(), Problem::Cancelled);
    assert_eq!(server.requests().len(), asked);
    assert_eq!(names_in(folder.path()), Vec::<String>::new());
}

#[test]
fn only_old_downloads_are_cleared() {
    let root = tempdir().unwrap();
    let folder = root.path().join("update");
    let outside = root.path().join("outside");
    for other in ["download-1-1", "download-2-1", "download-old"] {
        fs::create_dir_all(folder.join(other)).unwrap();
        fs::write(folder.join(other).join("setup.exe"), "old").unwrap();
        fs::write(folder.join(other).join("notes.txt"), "old").unwrap();
    }
    // Somebody else is still downloading this one.
    let in_use = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(1)
        .open(folder.join("download-2-1").join("a.part"))
        .unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("other.exe"), "other").unwrap();
    // A junction, because a symbolic link needs extra rights on Windows.
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&folder.join("download-3-1"), &outside])
        .status()
        .unwrap();
    assert!(status.success());

    let server = Server::start(release_files(VERSION, b"setup"));
    let installer = download_from(&server, &folder).unwrap();

    let own_name = format!("download-{}-1", std::process::id());
    let mut expected = ["download-2-1", "download-3-1", "download-old", &own_name];
    expected.sort_unstable();
    assert_eq!(names_in(&folder), expected);
    assert!(folder.join("download-2-1").join("a.part").exists());
    assert_eq!(names_in(&outside), ["other.exe"]);
    assert_eq!(
        names_in(&folder.join("download-old")),
        ["notes.txt", "setup.exe"]
    );
    drop((in_use, installer));
}

#[test]
fn a_second_download_leaves_the_first_one_alone() {
    let server = Server::start(release_files(VERSION, b"setup"));
    let folder = tempdir().unwrap();
    let id = std::process::id();

    let first = download_from(&server, folder.path()).unwrap();
    let second = download_from(&server, folder.path()).unwrap();
    assert_eq!(
        names_in(folder.path()),
        [format!("download-{id}-1"), format!("download-{id}-2")]
    );

    drop((first, second));
    let third = download_from(&server, folder.path()).unwrap();
    assert_eq!(names_in(folder.path()), [format!("download-{id}-1")]);
    drop(third);
}

#[test]
fn the_folder_is_created() {
    let server = Server::start(release_files(VERSION, b"setup"));
    let root = tempdir().unwrap();

    let folder = root.path().join("app").join("update");
    let installer = download_from(&server, &folder).unwrap();
    assert_eq!(names_in(&only_download(&folder)), [INSTALLER]);
    drop(installer);

    let file = root.path().join("file");
    fs::write(&file, "not a folder").unwrap();
    let problem = download_from(&server, &file).unwrap_err();
    assert!(
        matches!(&problem, Problem::Io(reason) if !reason.is_empty()),
        "{problem:?}"
    );
}
