use std::path::Path;

use ml_files::{ImageFile, folder_key, read_last_index};
use ml_session::Session;

use crate::common::{Place, images, open};
use crate::listing::{index, list_all, list_only, open_at, shown};

/// Checks that opening the folder again would show the image that is the current
/// one now.
pub fn assert_position_is_saved(session: &mut Session) {
    session.finish();
    let folder = session.folder().unwrap();
    let mut scanned: Vec<&ImageFile> = folder
        .images
        .iter()
        .enumerate()
        .filter(|(index, _)| !session.is_removed(*index))
        .map(|(_, image)| image)
        .collect();
    scanned.sort_by_key(|image| image.path.to_string_lossy());
    let saved = scanned[read_last_index(&folder.root)];
    let current = &folder.images[folder.index.unwrap()];
    assert_eq!(folder_key(&saved.path), folder_key(&current.path));
}

/// Checks that each index still means the image it meant at first.
fn assert_images_are(session: &Session, root: &Path, count: usize) {
    assert_eq!(session.folder().unwrap().images[..], images(root, count));
}

#[test]
fn removing_goes_to_the_next_image() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 4, 1);

    session.remove(1);
    assert_eq!(index(&session), Some(2));
    assert_eq!(shown(&session), [0, 2, 3]);
    assert_eq!(session.place(), Some((2, 3)));
    assert!(session.is_removed(1));
    assert!(!session.is_removed(2));
    assert_position_is_saved(&mut session);

    session.last();
    session.remove(3);
    assert_eq!(index(&session), Some(2), "the one before");
    assert_position_is_saved(&mut session);

    session.remove(2);
    assert_eq!(index(&session), Some(0));
    assert_eq!(shown(&session), [0]);
    assert_position_is_saved(&mut session);

    session.remove(0);
    assert_eq!(index(&session), None);
    assert_eq!(session.place(), None);
    assert!(shown(&session).is_empty());
    assert_images_are(&session, &root, 4);
}

#[test]
fn removing_another_image_stays() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 4, 2);

    session.remove(0);
    assert_eq!(index(&session), Some(2));
    assert_position_is_saved(&mut session);
    assert_eq!(read_last_index(&root), 1);

    session.remove(3);
    assert_eq!(index(&session), Some(2));
    assert_eq!(shown(&session), [1, 2]);
    assert_position_is_saved(&mut session);
    assert_images_are(&session, &root, 4);
}

#[test]
fn removing_keeps_the_filter() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 6, 3);
    list_only(&mut session, &[1, 3, 5]);

    session.remove(3);
    assert_eq!(shown(&session), [1, 5]);
    assert_eq!(index(&session), Some(5));
    assert_position_is_saved(&mut session);
    session.remove(5);
    assert_eq!(shown(&session), [1]);
    assert_eq!(index(&session), Some(1));
    assert_position_is_saved(&mut session);
    session.remove(1);
    assert!(shown(&session).is_empty());
    assert_eq!(index(&session), None);

    list_all(&mut session);
    assert_eq!(shown(&session), [0, 2, 4]);
    assert_eq!(index(&session), Some(2));
    assert_position_is_saved(&mut session);

    // Removed images are not listed, even when they match.
    list_only(&mut session, &[1, 4]);
    assert_eq!(shown(&session), [4]);
}

#[test]
fn a_restored_image_is_shown() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 4, 1);
    session.remove(1);
    session.remove(2);
    assert_eq!(index(&session), Some(3));

    session.put_back(2);
    assert_eq!(index(&session), Some(2));
    assert_eq!(shown(&session), [0, 2, 3]);
    assert!(!session.is_removed(2));
    assert_position_is_saved(&mut session);
    session.put_back(1);
    assert_eq!(index(&session), Some(1));
    assert_eq!(shown(&session), [0, 1, 2, 3]);
    assert_position_is_saved(&mut session);

    session.remove(1);
    list_only(&mut session, &[0]);
    session.put_back(1);
    assert_eq!(shown(&session), [0, 1], "also without a match");
    assert_eq!(index(&session), Some(1));
    assert_position_is_saved(&mut session);
    list_only(&mut session, &[0]);
    assert_eq!(shown(&session), [0], "until the next filter");

    list_all(&mut session);
    for index in 0..4 {
        session.remove(index);
    }
    assert_eq!(index(&session), None);
    session.put_back(2);
    assert_eq!(shown(&session), [2]);
    assert_eq!(index(&session), Some(2));
    assert_position_is_saved(&mut session);
    assert_images_are(&session, &root, 4);
}

#[test]
fn removals_that_make_no_sense_do_nothing() {
    let place = Place::new();
    let mut session = place.session();
    session.remove(0);
    session.put_back(0);
    assert!(!session.is_removed(0));
    assert!(session.folder().is_none(), "no folder");

    let root = place.image_folder("a");
    open(&mut session, &root, 3);
    session.next();
    session.remove(1);
    let expected = session.folder().unwrap().clone();
    session.remove(1);
    session.put_back(0);
    for index in [3, usize::MAX] {
        session.remove(index);
        session.put_back(index);
        assert!(!session.is_removed(index));
    }
    assert_eq!(session.folder(), Some(&expected));

    open(&mut session, &place.image_folder("empty"), 0);
    session.remove(0);
    session.put_back(0);
    assert!(shown(&session).is_empty());
}
