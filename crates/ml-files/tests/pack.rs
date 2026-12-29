use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::{OpenOptionsExt, symlink_file};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use ml_files::{PackEnd, pack};
use tempfile::{TempDir, tempdir};
use zip::{CompressionMethod, DateTime, ZipArchive};

const OLD_ZIP: &[u8] = b"the old zip";

/// A folder to pack, and next to it a folder with an old zip to replace.
struct Folders {
    folder: TempDir,
    root: PathBuf,
    zip: PathBuf,
}

impl Folders {
    fn new(files: &[&str]) -> Self {
        let folder = tempdir().unwrap();
        let root = folder.path().join("root");
        let zip = folder.path().join("out").join("a.zip");
        fs::create_dir(&root).unwrap();
        fs::create_dir(zip.parent().unwrap()).unwrap();
        fs::write(&zip, OLD_ZIP).unwrap();
        add(&root, files);
        Self { folder, root, zip }
    }

    fn pack(&self) -> PackEnd {
        self.pack_with(&AtomicBool::new(false), &|_, _| {})
    }

    fn pack_with(&self, cancel: &AtomicBool, progress: &dyn Fn(usize, usize)) -> PackEnd {
        pack(&self.root, &self.zip, cancel, progress)
    }

    /// The old zip is as it was, and nothing else is next to it.
    fn expect_old_zip(&self) {
        assert_eq!(fs::read(&self.zip).unwrap(), OLD_ZIP);
        assert_eq!(names_in(self.zip.parent().unwrap()), ["a.zip"]);
    }
}

/// Creates the files and their folders. The content of each file is its path.
fn add(root: &Path, files: &[&str]) {
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Every path in the zip with its content.
fn contents(zip: &Path) -> BTreeMap<String, String> {
    let mut archive = ZipArchive::new(File::open(zip).unwrap()).unwrap();
    let mut contents = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut content = String::new();
        file.read_to_string(&mut content).unwrap();
        contents.insert(name, content);
    }
    assert_eq!(contents.len(), archive.len());
    contents
}

/// What `contents` gives for files that `add` made.
fn added(files: &[&str]) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|file| (file.replace('\\', "/"), file.to_string()))
        .collect()
}

fn expect_failed(end: PackEnd, expected: &Path) {
    let PackEnd::Failed { file, reason } = end else {
        panic!("{end:?}");
    };
    assert_eq!(file, expected);
    assert!(!reason.is_empty());
}

fn lock(path: &Path, share_mode: u32) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(share_mode)
        .open(path)
        .unwrap()
}

const SHARE_NOTHING: u32 = 0;
const SHARE_READ: u32 = 1;

fn junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .status()
        .unwrap();
    assert!(status.success());
}

fn icacls(folder: &Path, args: &[&str]) {
    let status = Command::new("icacls")
        .arg(folder)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn everything_but_our_own_files_is_packed() {
    let folder = tempdir().unwrap();
    let root = folder.path().join("My 資料夾");
    let packed = [
        "a.jpg",
        "a.txt",
        "class.name",
        "other.zip",
        r"車 輛\車 1.png",
        r"車 輛\車 1.txt",
        r"車 輛\.labeler.conf",
        r"車 輛\out.zip",
        r".deleted\sub\b.jpg",
        ".ml-files.txt",
        ".alweice-ml-1.zip",
    ];
    add(&root, &packed);
    add(
        &root,
        &[
            ".labeler.conf",
            "out.zip",
            ".alweice-ml-12.zip.tmp",
            ".ml-files-12-3.tmp",
            r"車 輛\.alweice-ml-12.zip.tmp",
            r"車 輛\.ml-files-12-3.tmp",
        ],
    );
    const HIDDEN: u32 = 2;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(HIDDEN)
        .open(root.join("hidden.dat"))
        .unwrap()
        .write_all(b"hidden.dat")
        .unwrap();
    fs::create_dir(root.join("empty")).unwrap();
    let before = names_in(&root);

    let to = root.join("out.zip").to_str().unwrap().to_uppercase();
    let to = PathBuf::from(to.replace('\\', "/"));
    let end = pack(&root, &to, &AtomicBool::new(false), &|_, _| {});

    let mut expected = added(&packed);
    expected.extend(added(&["hidden.dat"]));
    assert_eq!(contents(&to), expected);
    assert_eq!(end, PackEnd::Done(expected.len()));
    let after: Vec<_> = names_in(&root)
        .iter()
        .map(|name| name.replace("OUT.ZIP", "out.zip"))
        .collect();
    assert_eq!(after.len(), before.len());
    assert!(before.iter().all(|name| after.contains(name)), "{after:?}");
}

#[test]
fn compressed_images_are_stored() {
    let stored = ["1.JPG", "2.jpeg", "3.png", "4.webp"];
    let deflated = ["1.txt", "2.bmp", "3.tif"];
    let folders = Folders::new(&[&stored[..], &deflated[..]].concat());
    assert_eq!(folders.pack(), PackEnd::Done(7));

    let mut archive = ZipArchive::new(File::open(&folders.zip).unwrap()).unwrap();
    for (files, method) in [
        (&stored[..], CompressionMethod::Stored),
        (&deflated[..], CompressionMethod::Deflated),
    ] {
        for name in files {
            let file = archive.by_name(name).unwrap();
            assert_eq!(file.compression(), method, "{name}");
            let first_day = DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).unwrap();
            assert_eq!(file.last_modified(), Some(first_day), "{name}");
        }
    }
}

#[test]
fn links_to_folders_are_not_followed() {
    let folders = Folders::new(&["a.jpg"]);
    for name in ["outside", "gone"] {
        let target = folders.folder.path().join(name);
        add(&target, &["b.jpg"]);
        junction(&folders.root.join(format!("link to {name}")), &target);
    }
    fs::remove_dir_all(folders.folder.path().join("gone")).unwrap();

    assert_eq!(folders.pack(), PackEnd::Done(1));
    assert_eq!(contents(&folders.zip), added(&["a.jpg"]));
}

#[test]
fn links_to_files_are_packed() {
    let folders = Folders::new(&["a.jpg"]);
    let outside = folders.folder.path().join("outside.jpg");
    fs::write(&outside, "outside").unwrap();
    let link = folders.root.join("link.jpg");
    if let Err(error) = symlink_file(&outside, &link) {
        const ERROR_PRIVILEGE_NOT_HELD: i32 = 1314;
        assert_eq!(error.raw_os_error(), Some(ERROR_PRIVILEGE_NOT_HELD));
        eprintln!("not tested: this account may not create links to files");
        return;
    }

    assert_eq!(folders.pack(), PackEnd::Done(2));
    let mut expected = added(&["a.jpg"]);
    expected.insert("link.jpg".to_string(), "outside".to_string());
    assert_eq!(contents(&folders.zip), expected);

    // A zip that is replaced through a link is still not packed into itself.
    let zip_link = folders.root.join("link.zip");
    symlink_file(&folders.zip, &zip_link).unwrap();
    let end = pack(
        &folders.root,
        &zip_link,
        &AtomicBool::new(false),
        &|_, _| {},
    );
    assert_eq!(end, PackEnd::Done(2));

    // A broken link is not a label that was removed.
    fs::remove_file(&zip_link).unwrap();
    fs::write(&folders.zip, OLD_ZIP).unwrap();
    let broken = folders.root.join("broken.txt");
    symlink_file(folders.folder.path().join("missing.txt"), &broken).unwrap();
    expect_failed(folders.pack(), &broken);
    folders.expect_old_zip();
}

#[test]
fn progress_counts_files() {
    let folders = Folders::new(&["a.jpg", "a.txt", r"sub\b.jpg"]);
    let reports = RefCell::new(Vec::new());
    let end = folders.pack_with(&AtomicBool::new(false), &|done, total| {
        reports.borrow_mut().push((done, total));
    });
    assert_eq!(end, PackEnd::Done(3));
    assert_eq!(reports.into_inner(), [(0, 3), (1, 3), (2, 3), (3, 3)]);
}

#[test]
fn only_a_label_may_disappear() {
    let files = ["a.jpg", r"sub\b.jpg", r"sub\b.txt"];
    /// Removes the file or folder once the files are listed.
    fn pack_without(folders: &Folders, removed: &str) -> (PackEnd, (usize, usize)) {
        let removed = folders.root.join(removed);
        let last = RefCell::new((0, 0));
        let end = folders.pack_with(&AtomicBool::new(false), &|done, total| {
            last.replace((done, total));
            if done == 0 && removed.is_dir() {
                fs::remove_dir_all(&removed).unwrap();
            } else if done == 0 && removed.exists() {
                fs::remove_file(&removed).unwrap();
            }
        });
        (end, last.into_inner())
    }

    let folders = Folders::new(&files);
    let (end, last) = pack_without(&folders, r"sub\b.txt");
    assert_eq!(end, PackEnd::Done(2));
    assert_eq!(last, (2, 2));
    assert_eq!(contents(&folders.zip), added(&["a.jpg", r"sub\b.jpg"]));

    let folders = Folders::new(&files);
    let (end, _) = pack_without(&folders, r"sub\b.jpg");
    expect_failed(end, &folders.root.join(r"sub\b.jpg"));
    folders.expect_old_zip();

    let folders = Folders::new(&["a.jpg", r"sub\b.txt"]);
    let (end, _) = pack_without(&folders, "sub");
    expect_failed(end, &folders.root.join(r"sub\b.txt"));
    folders.expect_old_zip();
}

#[test]
fn an_unreadable_file_fails_the_whole_zip() {
    let folders = Folders::new(&["a.jpg", "b.jpg", r"sub\c.jpg"]);
    let locked = folders.root.join("b.jpg");
    let lock = lock(&locked, SHARE_NOTHING);
    expect_failed(folders.pack(), &locked);
    folders.expect_old_zip();
    drop(lock);

    let unreadable = folders.root.join("sub");
    icacls(&unreadable, &["/deny", "*S-1-1-0:(RD)"]);
    let end = folders.pack();
    // Before any assertion, or the temporary folder could not be removed.
    icacls(&unreadable, &["/remove:d", "*S-1-1-0"]);
    expect_failed(end, &unreadable);
    folders.expect_old_zip();

    for root in ["missing", r"root\a.jpg"] {
        let root = folders.folder.path().join(root);
        let end = pack(&root, &folders.zip, &AtomicBool::new(false), &|_, _| {});
        expect_failed(end, &root);
        folders.expect_old_zip();
    }
}

#[test]
fn cancelling_leaves_the_old_zip() {
    let folders = Folders::new(&["a.jpg", "b.jpg"]);
    let end = folders.pack_with(&AtomicBool::new(true), &|_, _| {
        panic!("files were packed");
    });
    assert_eq!(end, PackEnd::Cancelled);
    folders.expect_old_zip();

    // After the first file, and after the last one.
    for cancel_after in [1, 2] {
        let cancel = AtomicBool::new(false);
        let last = RefCell::new(0);
        let end = folders.pack_with(&cancel, &|done, _| {
            last.replace(done);
            if done == cancel_after {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert_eq!(end, PackEnd::Cancelled);
        assert_eq!(last.into_inner(), cancel_after);
        folders.expect_old_zip();
    }
}

#[test]
fn a_zip_that_cannot_be_written_is_reported() {
    let folders = Folders::new(&["a.jpg"]);
    let lock = lock(&folders.zip, SHARE_READ);
    expect_failed(folders.pack(), &folders.zip);
    drop(lock);
    folders.expect_old_zip();

    let missing = folders.folder.path().join(r"missing\a.zip");
    let end = pack(&folders.root, &missing, &AtomicBool::new(false), &|_, _| {});
    expect_failed(end, &missing);
    assert!(!missing.parent().unwrap().exists());
}

#[test]
fn an_empty_folder_can_be_packed() {
    let folders = Folders::new(&[]);
    assert_eq!(folders.pack(), PackEnd::Done(0));
    assert_eq!(contents(&folders.zip), BTreeMap::new());
}
