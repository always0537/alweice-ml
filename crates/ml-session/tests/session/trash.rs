use std::fs;
use std::path::{Path, PathBuf};

use ml_files::{ImageFile, load_state, read_last_index, write_last_index};
use ml_session::{Back, Session};

use crate::common::{FIRST, FIRST_FILE, Place, SECOND, images, open, open_images};
use crate::listing::{index, list_only, open_at, shown};
use crate::removing::assert_position_is_saved;

fn image(root: &Path, name: &str) -> ImageFile {
    let path = root.join(name);
    ImageFile {
        name: path.file_name().unwrap().to_str().unwrap().to_string(),
        path,
        bytes: 0,
    }
}

fn enter_trash(session: &mut Session, count: usize) {
    let trash = session.folder().unwrap().root.join(".deleted");
    session.enter_trash(images(&trash, count));
}

fn opened(session: &Session) -> u64 {
    session.folder().unwrap().opened
}

/// What `leave_trash` returns when nothing came back to a folder of `count`
/// images.
fn nothing(count: usize) -> Back {
    Back {
        returned: Vec::new(),
        added: count..count,
        reopen: false,
    }
}

#[test]
fn leaving_the_trash_brings_everything_back() {
    let place = Place::new();
    let root = place.image_folder("a");
    let trash = root.join(".deleted");
    fs::create_dir(&trash).unwrap();
    let mut session = open_at(&place, &root, 6, 1);
    session.remove(1);
    list_only(&mut session, &[1, 3, 5]);
    assert_eq!(index(&session), Some(3));
    session.finish();
    let before = session.folder().unwrap().clone();
    let files_before = files_without_folders(&root);

    session.enter_trash(images(&trash, 3));
    let folder = session.folder().unwrap();
    assert_eq!(folder.root, trash);
    assert_eq!(folder.images[..], images(&trash, 3));
    assert_eq!(folder.mode, before.mode);
    assert_eq!(folder.shown[..], [0, 1, 2]);
    assert_eq!(folder.index, Some(0));
    assert!(session.is_trash());
    assert!(!session.is_removed(1), "another image");
    assert!(session.next());
    assert!(session.last());

    assert_eq!(session.leave_trash(Vec::new()), nothing(6));
    assert_eq!(session.folder(), Some(&before));
    assert!(session.is_removed(1));
    assert!(!session.is_trash());

    session.finish();
    assert_eq!(fs::read_dir(&trash).unwrap().count(), 0);
    assert_eq!(files_without_folders(&root), files_before);
    assert_eq!(session.folder_to_reopen(), Some(root.clone()));
    let state = load_state(&place.state_file()).unwrap();
    assert_eq!(state.last_folder, Some(root));
    assert_eq!(state.modes.len(), 1);
}

fn files_without_folders(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    files.sort();
    files
}

#[test]
fn numbers_are_never_used_again() {
    let place = Place::new();
    let mut session = place.session();
    open(&mut session, &place.image_folder("a"), 3);
    let mut numbers = vec![opened(&session)];
    for _ in 0..2 {
        enter_trash(&mut session, 1);
        numbers.push(opened(&session));
        session.leave_trash(Vec::new());
        numbers.push(opened(&session));
    }
    open(&mut session, &place.image_folder("b"), 3);
    numbers.push(opened(&session));
    assert_eq!(numbers, [1, 2, 1, 3, 1, 4]);
}

#[test]
fn a_filter_can_finish_during_the_trash() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 6, 2);
    let outside = opened(&session);

    enter_trash(&mut session, 3);
    session.list_only(outside, Some(vec![1, 2]));
    assert_eq!(shown(&session), [0, 1, 2]);
    session.leave_trash(Vec::new());
    assert_eq!(shown(&session), [1, 2]);
    assert_eq!(index(&session), Some(2), "it matches");

    enter_trash(&mut session, 3);
    session.list_only(outside, Some(vec![4, 5]));
    assert_eq!(shown(&session), [0, 1, 2]);
    assert_eq!(index(&session), Some(0));
    session.finish();
    assert_eq!(read_last_index(&root), 4, "saved in the folder it is for");
    assert!(!root.join(".deleted").exists());
    session.leave_trash(Vec::new());
    assert_eq!(shown(&session), [4, 5]);
    assert_eq!(index(&session), Some(4), "it does not match");

    enter_trash(&mut session, 3);
    session.list_only(outside, Some(Vec::new()));
    session.leave_trash(Vec::new());
    assert_eq!(index(&session), None);
    session.list_only(outside, None);
    assert_eq!(index(&session), Some(4), "it was remembered");

    enter_trash(&mut session, 3);
    list_only(&mut session, &[1]);
    assert_eq!(shown(&session), [1]);
    assert_eq!(index(&session), Some(1));
    session.leave_trash(Vec::new());
    assert_eq!(shown(&session), [0, 1, 2, 3, 4, 5]);
    assert_eq!(index(&session), Some(4));
}

#[test]
fn an_image_removed_now_gets_its_index_back() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 4, 3);
    let upper = PathBuf::from(root.to_str().unwrap().to_uppercase());
    for path in [root.join("1.jpg"), upper.join("1.JPG")] {
        session.remove(1);
        list_only(&mut session, &[2, 3]);
        enter_trash(&mut session, 1);
        let restored = ImageFile {
            path,
            name: "1.jpg".to_string(),
            // An image deleted before can have had the same name.
            bytes: 7,
        };
        let back = session.leave_trash(vec![restored.clone()]);
        assert_eq!(
            back,
            Back {
                returned: vec![1],
                ..nothing(4)
            }
        );
        assert_eq!(shown(&session), [1, 2, 3], "also without a match");
        assert_eq!(index(&session), Some(3));
        assert!(!session.is_removed(1));
        let mut expected = images(&root, 4);
        expected[1] = restored;
        assert_eq!(session.folder().unwrap().images[..], expected);
        assert_position_is_saved(&mut session);
        assert_eq!(read_last_index(&root), 3);
    }
}

#[test]
fn images_removed_before_go_last_but_are_listed_in_order() {
    let place = Place::new();
    let root = place.image_folder("root");
    let old: Vec<_> = [r"a-b\1.jpg", r"a\1.jpg", r"c\1.jpg", r"d\1.jpg"]
        .map(|name| image(&root, name))
        .into();
    let mut session = place.session();
    open_images(&mut session, &root, old.clone());
    session.go_to(1);

    // Before all, between `a-b` and `a`, and in the middle.
    let new = [r"a-a\1.jpg", r"a-c\1.jpg", r"b\1.jpg"].map(|name| image(&root, name));
    session.enter_trash(Vec::new());
    let back = session.leave_trash(new.to_vec());
    assert_eq!(
        back,
        Back {
            added: 4..7,
            ..nothing(4)
        }
    );
    let folder = session.folder().unwrap();
    assert_eq!(folder.images[..4], old);
    assert_eq!(folder.images[4..], new);
    assert_eq!(shown(&session), [4, 0, 5, 1, 6, 2, 3]);
    assert_eq!(index(&session), Some(1));
    assert_position_is_saved(&mut session);
    assert_eq!(read_last_index(&root), 3);

    // All kinds at once.
    session.remove(2);
    session.remove(1);
    let [first, second] = ["e.jpg", "0.jpg"].map(|name| image(&root, name));
    session.enter_trash(Vec::new());
    let back = session.leave_trash(vec![
        first.clone(),
        first.clone(),
        old[2].clone(),
        old[0].clone(),
        second.clone(),
        old[1].clone(),
    ]);
    assert_eq!(
        back,
        Back {
            returned: vec![2, 1],
            added: 7..9,
            reopen: false,
        }
    );
    assert_eq!(session.folder().unwrap().images[7..], [first, second]);
    assert_eq!(shown(&session), [8, 4, 0, 5, 1, 6, 2, 3, 7]);
    assert_eq!(index(&session), Some(6), "where the removals left it");
    assert_position_is_saved(&mut session);
}

#[test]
fn restoring_fills_an_empty_list() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = open_at(&place, &root, 3, 1);
    for index in 0..3 {
        session.remove(index);
    }
    enter_trash(&mut session, 3);
    session.leave_trash(vec![image(&root, "2.jpg")]);
    assert_eq!(shown(&session), [2]);
    assert_eq!(index(&session), Some(2));
    assert_position_is_saved(&mut session);

    list_only(&mut session, &[]);
    enter_trash(&mut session, 2);
    session.leave_trash(vec![image(&root, "1.jpg")]);
    assert_eq!(shown(&session), [1]);
    assert_eq!(index(&session), Some(1));
    assert_position_is_saved(&mut session);
}

#[test]
fn a_folder_without_a_mode_is_opened_again() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = place.session();
    open(&mut session, &root, 0);
    let before = session.folder().unwrap().clone();

    enter_trash(&mut session, 2);
    assert_eq!(session.folder().unwrap().mode, None);
    assert_eq!(index(&session), Some(0));
    assert_eq!(session.leave_trash(Vec::new()), nothing(0));
    assert_eq!(session.folder(), Some(&before));

    enter_trash(&mut session, 2);
    let back = session.leave_trash(images(&root, 1));
    assert_eq!(
        back,
        Back {
            reopen: true,
            ..nothing(0)
        }
    );
    assert_eq!(session.folder(), Some(&before));
}

#[test]
fn a_restored_image_leaves_the_trash() {
    let place = Place::new();
    let root = place.image_folder("a");
    let trash = root.join(".deleted");
    fs::create_dir(&trash).unwrap();
    let mut session = open_at(&place, &root, 3, 1);
    let before = session.folder().unwrap().clone();

    session.enter_trash(images(&trash, 3));
    session.next();
    session.remove(1);
    assert_eq!(shown(&session), [0, 2]);
    assert_eq!(index(&session), Some(2));
    session.finish();
    assert_eq!(fs::read_dir(&trash).unwrap().count(), 0);
    assert_eq!(read_last_index(&root), 1);

    session.leave_trash(Vec::new());
    assert_eq!(session.folder(), Some(&before));
    assert!(!session.is_removed(1));
}

#[test]
fn the_trash_is_only_entered_once() {
    let place = Place::new();
    let root = place.image_folder("a");
    fs::write(root.join(FIRST_FILE), "car").unwrap();
    let mut session = place.session();
    session.enter_trash(images(&root, 1));
    assert!(session.folder().is_none(), "no folder");
    assert!(!session.is_trash());
    assert_eq!(session.leave_trash(images(&root, 1)), nothing(0));

    write_last_index(&root, 1).unwrap();
    open(&mut session, &root, 3);
    assert!(!session.is_trash());
    let before = session.folder().unwrap().clone();
    assert_eq!(before.mode, Some(FIRST));
    let new = image(&root, "new.jpg");
    assert_eq!(
        session.leave_trash(vec![new]),
        nothing(3),
        "not in the trash"
    );
    assert_eq!(session.folder(), Some(&before));

    enter_trash(&mut session, 2);
    let inside = session.folder().unwrap().clone();
    session.enter_trash(images(&root, 1));
    session.switch_mode(SECOND);
    assert_eq!(session.folder(), Some(&inside));
    session.leave_trash(Vec::new());
    assert_eq!(session.folder(), Some(&before));

    session.enter_trash(Vec::new());
    assert!(session.is_trash());
    assert_eq!(index(&session), None);

    // Opening another folder forgets the one that was kept.
    let deleted = place.image_folder(".deleted");
    open(&mut session, &deleted, 3);
    let direct = session.folder().unwrap().clone();
    assert!(session.is_trash());
    session.enter_trash(images(&root, 1));
    assert_eq!(session.leave_trash(images(&root, 1)), nothing(3));
    assert_eq!(session.folder(), Some(&direct));
}
