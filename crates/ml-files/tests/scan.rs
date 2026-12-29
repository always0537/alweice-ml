use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use ml_files::{ImageFile, ScanEnd, scan};
use tempfile::tempdir;

/// Creates the file and its folders. A scan does not decode, so any bytes do.
fn add(root: &Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn add_images(root: &Path, count: usize) {
    for index in 0..count {
        add(root, &format!("{index}.jpg"), b"");
    }
}

fn scan_all(root: &Path) -> ScanEnd {
    scan(root, &AtomicBool::new(false), &|_| {})
}

fn relative_paths(root: &Path) -> Vec<String> {
    let ScanEnd::Done(images) = scan_all(root) else {
        panic!("the scan did not finish");
    };
    images
        .iter()
        .map(|image| {
            let path = image.path.strip_prefix(root).unwrap();
            path.to_str().unwrap().to_string()
        })
        .collect()
}

#[test]
fn scan_lists_images_in_all_folders() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let images = [
        ("1.jpg", 1),
        ("2.JPEG", 2),
        ("3.Png", 3),
        ("4.bmp", 0),
        (r"sub\5.WEBP", 5),
        (r"sub\deep\6.tiff", 6),
        (r"sub\deep\車.TIF", 7),
    ];
    for (file, size) in images {
        add(root, file, &vec![0; size]);
    }
    for other in ["1.txt", "jpg", ".jpg", "a.jpg.bak", r"sub\notes.gif"] {
        add(root, other, b"other");
    }
    fs::create_dir(root.join("folder.jpg")).unwrap();

    let expected = images
        .map(|(file, size)| ImageFile {
            path: root.join(file),
            name: file.rsplit('\\').next().unwrap().to_string(),
            bytes: size as u64,
        })
        .to_vec();
    assert_eq!(scan_all(root), ScanEnd::Done(expected));
}

#[test]
fn scan_skips_ignored_folders() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    for ignored in [
        ".deleted",
        ".delete",
        "__MACOSX",
        ".git",
        ".ipynb_checkpoints",
        "$RECYCLE.BIN",
        "System Volume Information",
    ] {
        add(root, &format!(r"{ignored}\1.jpg"), b"");
        add(root, &format!(r"sub\{ignored}\deep\1.jpg"), b"");
    }
    add(root, r"other\.DELETED\1.jpg", b"");
    add(root, r"other\.deleted.old\1.jpg", b"");
    assert_eq!(
        relative_paths(root),
        [r"other\.DELETED\1.jpg", r"other\.deleted.old\1.jpg"]
    );
}

#[test]
fn scan_opens_a_deleted_folder_itself() {
    let folder = tempdir().unwrap();
    let root = folder.path().join(".deleted");
    add(&root, "1.jpg", b"");
    add(&root, r"sub\2.jpg", b"");
    assert_eq!(relative_paths(&root), ["1.jpg", r"sub\2.jpg"]);
}

#[test]
fn scan_does_not_follow_links_to_folders() {
    let folder = tempdir().unwrap();
    let root = folder.path().join("root");
    let outside = folder.path().join("outside");
    add(&root, "1.jpg", b"");
    add(&outside, "2.jpg", b"");
    // A junction, because a symbolic link needs extra rights on Windows.
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([root.join("link"), outside])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(root.join(r"link\2.jpg").exists());

    assert_eq!(relative_paths(&root), ["1.jpg"]);
}

#[test]
fn scan_sorts_by_the_bytes_of_the_path() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    for file in [r"a\1.jpg", r"a-b\1.jpg", "B.jpg", "10.jpg", "9.jpg"] {
        add(root, file, b"");
    }
    assert_eq!(
        relative_paths(root),
        ["10.jpg", "9.jpg", "B.jpg", r"a-b\1.jpg", r"a\1.jpg"]
    );
}

#[test]
fn scan_reports_every_256_images() {
    let folder = tempdir().unwrap();
    add_images(folder.path(), 600);
    let reports = RefCell::new(Vec::new());
    let end = scan(folder.path(), &AtomicBool::new(false), &|count| {
        reports.borrow_mut().push(count);
    });
    assert!(matches!(end, ScanEnd::Done(images) if images.len() == 600));
    assert_eq!(reports.into_inner(), [256, 512]);
}

#[test]
fn scan_stops_when_cancelled() {
    let folder = tempdir().unwrap();
    add_images(folder.path(), 600);
    let end = scan(folder.path(), &AtomicBool::new(true), &|_| {});
    assert_eq!(end, ScanEnd::Cancelled);

    let cancel = AtomicBool::new(false);
    let reports = RefCell::new(Vec::new());
    let end = scan(folder.path(), &cancel, &|count| {
        reports.borrow_mut().push(count);
        cancel.store(true, Ordering::Relaxed);
    });
    assert_eq!(end, ScanEnd::Cancelled);
    assert_eq!(reports.into_inner(), [256]);
}

#[test]
fn scan_of_a_missing_folder() {
    let folder = tempdir().unwrap();
    assert_eq!(scan_all(&folder.path().join("missing")), ScanEnd::NotFound);
}

#[test]
fn scan_of_a_file_fails() {
    let folder = tempdir().unwrap();
    add(folder.path(), "1.jpg", b"");
    let end = scan_all(&folder.path().join("1.jpg"));
    assert!(matches!(end, ScanEnd::Failed(_)), "{end:?}");
}

#[test]
fn scan_of_an_empty_folder() {
    let folder = tempdir().unwrap();
    assert_eq!(scan_all(folder.path()), ScanEnd::Done(vec![]));
}
