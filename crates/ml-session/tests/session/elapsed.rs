use std::fs;
use std::path::{Path, PathBuf};

use ml_files::{read_elapsed, read_last_index};

use crate::common::{Place, keep_others_from_reading, keep_others_from_writing, open};

fn conf(root: &Path) -> PathBuf {
    root.join(".labeler.conf")
}

/// Writes a file that says 1000 ms were spent on the folder.
fn write_thousand(root: &Path) -> PathBuf {
    let conf = conf(root);
    fs::write(&conf, r#"{"theme": "dark", "totalElapsedMs": 1000}"#).unwrap();
    conf
}

#[test]
fn time_is_added_to_the_folder() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let conf = write_thousand(&root);
    open(&mut session, &root, 5);
    for milliseconds in [1, 20, 300] {
        session.next();
        saver.add_elapsed(&root, milliseconds);
    }
    session.finish();
    assert_eq!(read_elapsed(&root).unwrap(), 1321);
    assert_eq!(read_last_index(&root), 3);
    let text = fs::read_to_string(conf).unwrap();
    assert!(text.contains(r#""theme": "dark""#), "{text}");
}

#[test]
fn time_that_could_not_be_saved_is_added_later() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let in_use = keep_others_from_reading(&write_thousand(&root));
    for milliseconds in [30, 5] {
        saver.add_elapsed(&root, milliseconds);
        session.finish();
        assert!(saver.failures().is_empty());
    }
    drop(in_use);
    assert_eq!(read_elapsed(&root).unwrap(), 1000);
    saver.add_elapsed(&root, 7);
    session.finish();
    assert_eq!(read_elapsed(&root).unwrap(), 1042);
}

#[test]
fn each_folder_has_its_own_time() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let [a, b, untouched] = ["a", "b", "untouched"].map(|name| place.image_folder(name));
    let in_use = keep_others_from_writing(&write_thousand(&a));
    saver.add_elapsed(&a, 30);
    saver.add_elapsed(&b, 5);
    saver.add_elapsed(&untouched, 0);
    session.finish();
    assert_eq!(read_elapsed(&a).unwrap(), 1000);
    assert_eq!(read_elapsed(&b).unwrap(), 5);
    assert!(!conf(&untouched).exists());

    drop(in_use);
    saver.add_elapsed(&b, 6);
    saver.add_elapsed(&a, 7);
    drop(session);
    assert_eq!(read_elapsed(&a).unwrap(), 1037);
    assert_eq!(read_elapsed(&b).unwrap(), 11);
}

#[test]
fn time_not_written_yet_is_included() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    assert_eq!(saver.read_elapsed(&root).unwrap(), 0);
    write_thousand(&root);
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1000);
    saver.add_elapsed(&root, 5);
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1005);
    session.finish();
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1005);
}

#[test]
fn time_that_could_not_be_saved_is_included() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let in_use = keep_others_from_writing(&write_thousand(&root));
    saver.add_elapsed(&root, 30);
    session.finish();
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1030);
    saver.add_elapsed(&root, 5);
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1035);

    session.finish();
    drop(in_use);
    saver.add_elapsed(&root, 7);
    session.finish();
    assert_eq!(read_elapsed(&root).unwrap(), 1042);
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1042);
}

#[test]
fn time_is_never_counted_twice_or_missed() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    for count in 1..=300 {
        saver.add_elapsed(&root, 1);
        assert_eq!(saver.read_elapsed(&root).unwrap(), count);
    }
}

#[test]
fn time_of_a_missing_folder_is_an_error() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let not_text = place.image_folder("not text");
    let missing = not_text.with_file_name("missing");
    fs::write(conf(&not_text), b"\xa5\x64").unwrap();
    for root in [&not_text, &missing] {
        assert!(saver.read_elapsed(root).is_err(), "{}", root.display());
        saver.add_elapsed(root, 5);
        assert!(saver.read_elapsed(root).is_err(), "{}", root.display());
        session.finish();
        assert!(saver.read_elapsed(root).is_err(), "{}", root.display());
    }
    assert!(!missing.exists());

    let root = place.image_folder("label");
    let upper = PathBuf::from(root.to_str().unwrap().to_uppercase());
    let _in_use = keep_others_from_writing(&write_thousand(&root));
    saver.add_elapsed(&root, 30);
    saver.add_elapsed(&upper, 5);
    for root in [&root, &upper] {
        assert_eq!(saver.read_elapsed(root).unwrap(), 1035);
    }

    drop(session);
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1035);
    saver.add_elapsed(&root, 1);
    assert_eq!(saver.read_elapsed(&root).unwrap(), 1036);
}
