use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ml_session::Session;

use crate::common::{FIRST, FIRST_FILE, Place, SECOND, open};

fn write_label(root: &Path, index: usize, text: &str) {
    fs::write(root.join(format!("{index}.txt")), text).unwrap();
}

/// A session with a folder of 10 images open in the second mode.
fn open_ten(place: &Place, root: &Path) -> Session {
    let mut session = place.session();
    open(&mut session, root, 10);
    assert_eq!(session.folder().unwrap().mode, Some(SECOND));
    session
}

#[test]
fn a_label_of_another_format_is_noticed() {
    let place = Place::new();
    let root = place.image_folder("a");
    write_label(&root, 0, "second 1");
    write_label(&root, 7, "first 1");
    let mut session = open_ten(&place, &root);
    assert!(session.labels_look_wrong()());

    // It is the current mode that counts.
    write_label(&root, 0, "first 1");
    session.switch_mode(FIRST);
    assert!(!session.labels_look_wrong()());
}

#[test]
fn matching_and_missing_labels_are_fine() {
    let place = Place::new();
    let mut session = place.session();
    assert!(!session.labels_look_wrong()(), "no folder");
    open(&mut session, &place.image_folder("empty"), 0);
    assert!(!session.labels_look_wrong()(), "no images");

    let root = place.image_folder("a");
    let session = open_ten(&place, &root);
    assert!(!session.labels_look_wrong()(), "no label files");

    write_label(&root, 0, "second 1");
    write_label(&root, 1, "");
    write_label(&root, 2, " \r\n\t\n");
    write_label(&root, 3, "\u{feff}");
    write_label(&root, 4, "\u{feff}\r\n");
    fs::create_dir(root.join("5.txt")).unwrap();
    fs::write(root.join("6.txt"), b"\xa5\x64").unwrap();
    // Image 7 has no label file, and the ninth image is not looked at.
    write_label(&root, 8, "first 1");
    assert!(!session.labels_look_wrong()());
}

#[test]
fn label_files_are_never_touched() {
    let place = Place::new();
    let root = place.image_folder("a");
    for (name, text) in [
        ("0.jpg", "image 0"),
        ("1.jpg", "image 1"),
        ("0.txt", "first 1\r\n"),
        ("1.txt", "\u{feff}"),
        ("class.name", "car\r\n\r\n"),
        ("plate.names", "single text"),
        (FIRST_FILE, "car"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }
    let before = files(&root);

    let mut session = place.session();
    open(&mut session, &root, 2);
    session.next();
    session.mode_choices()();
    session.switch_mode(SECOND);
    assert!(session.labels_look_wrong()());
    session.first();
    session.finish();

    let mut after = files(&root);
    after.retain(|(name, ..)| name != ".labeler.conf");
    assert_eq!(after, before);
}

fn files(root: &Path) -> Vec<(String, Vec<u8>, SystemTime)> {
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().into_string().unwrap(),
                fs::read(entry.path()).unwrap(),
                entry.metadata().unwrap().modified().unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}
