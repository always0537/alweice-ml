use std::fs;
use std::path::{Path, PathBuf};

use ml_files::read_last_index;

use crate::common::{Place, images, open};

fn conf(root: &Path) -> PathBuf {
    root.join(".labeler.conf")
}

#[test]
fn the_last_position_is_written() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("a");
    fs::write(conf(&root), r#"{"theme": "dark", "lastIndex": 3}"#).unwrap();

    open(&mut session, &root, 50);
    while session.next() {}
    session.previous();
    session.finish();
    let text = fs::read_to_string(conf(&root)).unwrap();
    let compact: String = text.split_whitespace().collect();
    assert_eq!(compact, r#"{"theme":"dark","lastIndex":48}"#);

    // The session goes on after `finish`, and dropping it saves too.
    session.first();
    drop(session);
    assert_eq!(read_last_index(&root), 0);
}

#[test]
fn opening_does_not_write_the_position() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("a");
    open(&mut session, &root, 3);
    assert!(!session.first(), "does not move");
    session.finish();
    assert!(!conf(&root).exists());
}

#[test]
fn a_deleted_folder_gets_no_position() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder(".deleted");
    for root in [root.clone(), root.with_file_name(".Deleted")] {
        open(&mut session, &root, 3);
        assert!(session.next());
        session.finish();
        assert!(!conf(&root).exists(), "{}", root.display());
    }
}

#[test]
fn prepare_waits_for_the_pending_position() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("a");
    open(&mut session, &root, 20);
    while session.next() {
        let expected = session.folder().unwrap().index.unwrap();
        let prepared = session.prepare(root.clone(), images(&root, 20))();
        assert_eq!(prepared.last_index, expected);
    }
}
