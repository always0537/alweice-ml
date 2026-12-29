use std::fs;
use std::path::Path;

use ml_files::{read_last_index, write_last_index};
use ml_session::Session;

use crate::common::{FIRST, FIRST_FILE, Place, files, open};

pub fn index(session: &Session) -> Option<usize> {
    session.folder().unwrap().index
}

pub fn shown(session: &Session) -> &[usize] {
    &session.folder().unwrap().shown
}

/// Lists only `matches` in the folder that is open.
pub fn list_only(session: &mut Session, matches: &[usize]) {
    let opened = session.folder().unwrap().opened;
    session.list_only(opened, Some(matches.to_vec()));
}

pub fn list_all(session: &mut Session) {
    let opened = session.folder().unwrap().opened;
    session.list_only(opened, None);
}

/// A session with a folder of images open at the image with this index.
pub fn open_at(place: &Place, root: &Path, count: usize, index: usize) -> Session {
    write_last_index(root, index).unwrap();
    let mut session = place.session();
    open(&mut session, root, count);
    session
}

#[test]
fn all_images_are_listed_at_first() {
    let place = Place::new();
    let mut session = place.session();
    assert_eq!(session.place(), None, "no folder");
    drop(session);

    session = open_at(&place, &place.image_folder("a"), 3, 1);
    assert_eq!(shown(&session), [0, 1, 2]);
    assert_eq!(session.place(), Some((2, 3)));

    open(&mut session, &place.image_folder("empty"), 0);
    assert!(shown(&session).is_empty());
    assert_eq!(session.place(), None);
}

#[test]
fn a_filter_lists_only_the_matches() {
    let place = Place::new();
    let mut session = open_at(&place, &place.image_folder("a"), 6, 2);
    list_only(&mut session, &[1, 2, 5]);
    assert_eq!(shown(&session), [1, 2, 5]);
    assert_eq!(index(&session), Some(2));

    list_only(&mut session, &[1, 5]);
    assert_eq!(shown(&session), [1, 5]);
    assert_eq!(index(&session), Some(1));

    list_only(&mut session, &[5, 1, 1, 99]);
    assert_eq!(shown(&session), [1, 5]);
    assert_eq!(index(&session), Some(1));

    list_all(&mut session);
    assert_eq!(shown(&session), [0, 1, 2, 3, 4, 5]);
    assert_eq!(index(&session), Some(1));
}

#[test]
fn moving_stays_in_the_matches() {
    let place = Place::new();
    let mut session = open_at(&place, &place.image_folder("a"), 6, 1);
    list_only(&mut session, &[1, 3, 5]);
    assert_eq!(session.place(), Some((1, 3)));

    type Move = fn(&mut Session) -> bool;
    let moves: [(&str, Move, usize, usize); 9] = [
        ("next", Session::next, 3, 2),
        ("last", Session::last, 5, 3),
        ("next at the end", Session::next, 5, 3),
        ("previous", Session::previous, 3, 2),
        ("first", Session::first, 1, 1),
        ("an image that is not listed", |s| s.go_to(2), 1, 1),
        ("place 2", |s| s.go_to_place(2), 3, 2),
        ("place 0", |s| s.go_to_place(0), 3, 2),
        ("place 4", |s| s.go_to_place(4), 3, 2),
    ];
    for (name, go, expected, expected_place) in moves {
        let before = index(&session);
        let moved = go(&mut session);
        assert_eq!(index(&session), Some(expected), "{name}");
        assert_eq!(session.place(), Some((expected_place, 3)), "{name}");
        assert_eq!(moved, before != Some(expected), "{name}");
    }
    assert!(session.go_to(5), "a listed image");
    assert_eq!(index(&session), Some(5));
}

#[test]
fn a_filter_does_not_change_the_saved_position() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 6, 1);
    list_only(&mut session, &[1, 3, 5]);
    session.last();
    session.finish();
    assert_eq!(read_last_index(&root), 5);

    open(&mut session, &root, 6);
    assert_eq!(index(&session), Some(5));

    // A filter that moves to another image saves it too.
    list_only(&mut session, &[2, 3]);
    session.finish();
    assert_eq!(read_last_index(&root), 2);
}

#[test]
fn an_empty_result_remembers_the_image() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 6, 2);
    let before = files(&root);

    list_only(&mut session, &[]);
    assert_eq!(index(&session), None);
    assert_eq!(session.place(), None);
    assert!(shown(&session).is_empty());
    assert!(!session.first());
    assert!(!session.previous());
    assert!(!session.next());
    assert!(!session.last());
    assert!(!session.go_to(2));
    assert!(!session.go_to_place(1));
    assert_eq!(index(&session), None);
    session.finish();
    assert_eq!(files(&root), before);

    list_all(&mut session);
    assert_eq!(index(&session), Some(2));

    list_only(&mut session, &[]);
    // Another empty result does not forget it.
    list_only(&mut session, &[]);
    list_only(&mut session, &[1, 2]);
    assert_eq!(index(&session), Some(2));

    list_only(&mut session, &[]);
    list_only(&mut session, &[4]);
    assert_eq!(index(&session), Some(4));
}

#[test]
fn a_late_filter_is_ignored() {
    let place = Place::new();
    let mut session = place.session();
    session.list_only(1, Some(vec![0]));
    let root = place.image_folder("a");
    for name in ["other", "again"] {
        open(&mut session, &place.image_folder(name), 3);
    }
    open(&mut session, &root, 3);
    let opened = session.folder().unwrap().opened;
    for late in [opened - 1, opened + 1, 0] {
        session.list_only(late, Some(vec![1]));
        assert_eq!(shown(&session), [0, 1, 2], "{late}");
        assert_eq!(index(&session), Some(0), "{late}");
    }

    open(&mut session, &root, 3);
    session.list_only(opened, Some(vec![1]));
    assert_eq!(shown(&session), [0, 1, 2]);
    assert_eq!(index(&session), Some(0));
}

#[test]
fn another_mode_lists_everything() {
    let place = Place::new();
    let root = place.image_folder("a");
    fs::write(root.join(FIRST_FILE), "car").unwrap();
    let mut session = open_at(&place, &root, 4, 2);

    list_only(&mut session, &[2, 3]);
    session.next();
    session.switch_mode(FIRST);
    assert_eq!(shown(&session), [0, 1, 2, 3]);
    assert_eq!(index(&session), Some(3));

    list_only(&mut session, &[1, 3]);
    session.first();
    open(&mut session, &root, 4);
    assert_eq!(shown(&session), [0, 1, 2, 3]);
    assert_eq!(index(&session), Some(1));

    list_only(&mut session, &[]);
    session.switch_mode(FIRST);
    assert_eq!(shown(&session), [0, 1, 2, 3]);
    assert_eq!(index(&session), Some(1));
}
