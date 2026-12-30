use std::fs;
use std::path::{MAIN_SEPARATOR, Path};

use ml_files::{AppState, folder_key, load_state, save_state};
use ml_session::{Next, Session};

use crate::common::{FIRST, FIRST_FILE, Place, SECOND, images, open};

fn next(session: &Session, root: &Path) -> Next {
    session.prepare(root.to_path_buf(), images(root, 3))().next
}

/// Opens the folder in the second mode, which `prepare` never suggests while
/// the first one fits.
fn open_in_second(session: &mut Session, root: &Path) {
    fs::write(root.join(FIRST_FILE), "car").unwrap();
    let prepared = session.prepare(root.to_path_buf(), images(root, 3))();
    session.open(prepared, Some(SECOND));
}

#[test]
fn a_known_folder_is_ready() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("Photos");
    open_in_second(&mut session, &root);

    let text = root.to_str().unwrap();
    for same in [
        text.to_string(),
        text.to_uppercase(),
        format!("{text}{MAIN_SEPARATOR}"),
    ] {
        assert_eq!(
            next(&session, Path::new(&same)),
            Next::Ready(SECOND),
            "{same}"
        );
    }
}

#[test]
fn a_lost_mode_asks_again_with_the_reason() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("a");
    fs::write(root.join(FIRST_FILE), "car").unwrap();
    open(&mut session, &root, 3);
    assert_eq!(next(&session, &root), Next::Ready(FIRST));

    fs::remove_file(root.join(FIRST_FILE)).unwrap();
    let Next::Ask {
        suggested, lost, ..
    } = next(&session, &root)
    else {
        panic!("the lost mode was not noticed");
    };
    assert_eq!(suggested, SECOND);
    assert_eq!(lost, Some(format!("no {FIRST_FILE}")));
}

#[test]
fn an_unknown_mode_counts_as_none() {
    let place = Place::new();
    let root = place.image_folder("a");
    let state = AppState {
        last_folder: None,
        modes: [(folder_key(&root), "retired".to_string())].into(),
    };
    save_state(&place.state_file(), &state).unwrap();

    let Next::Ask { lost, .. } = next(&place.session(), &root) else {
        panic!("an unknown mode was used");
    };
    assert_eq!(lost, None);
}

#[test]
fn dropping_a_prepared_folder_changes_nothing() {
    let place = Place::new();
    let mut session = place.session();
    let open_root = place.image_folder("a");
    let other = place.image_folder("b");
    open(&mut session, &open_root, 3);
    session.next();
    session.finish();
    let folder = session.folder().cloned();
    let state = fs::read(place.state_file()).unwrap();
    let position = fs::read(open_root.join(".labeler.conf")).unwrap();

    drop(session.prepare(other.clone(), images(&other, 3))());
    session.finish();

    assert_eq!(session.folder().cloned(), folder);
    assert_eq!(session.folder_to_reopen(), Some(open_root.clone()));
    assert_eq!(fs::read(place.state_file()).unwrap(), state);
    assert_eq!(fs::read(open_root.join(".labeler.conf")).unwrap(), position);
    assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
}

#[test]
fn the_folder_and_mode_survive_a_restart() {
    let place = Place::new();
    let mut session = place.session();
    assert_eq!(session.folder_to_reopen(), None);
    let root = place.image_folder("a");
    open_in_second(&mut session, &root);
    session.finish();

    let restarted = place.session();
    assert_eq!(restarted.folder_to_reopen(), Some(root.clone()));
    assert_eq!(next(&restarted, &root), Next::Ready(SECOND));
}

#[test]
fn an_empty_folder_is_remembered_without_a_mode() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("empty");
    open(&mut session, &root, 0);
    // There is no mode to switch.
    session.switch_mode(SECOND);
    assert_eq!(session.folder().unwrap().mode, None);
    session.finish();

    let state = load_state(&place.state_file()).unwrap();
    assert_eq!(state.last_folder, Some(root));
    assert!(state.modes.is_empty());
}

#[test]
fn switching_keeps_the_image_and_is_remembered() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("a");
    fs::write(root.join(FIRST_FILE), "car").unwrap();
    open(&mut session, &root, 3);
    session.next();
    let mut expected = session.folder().unwrap().clone();
    assert_eq!(expected.mode, Some(FIRST));

    session.switch_mode(SECOND);
    expected.mode = Some(SECOND);
    assert_eq!(session.folder(), Some(&expected));
    session.finish();

    let restarted = place.session();
    assert_eq!(restarted.folder_to_reopen(), Some(root.clone()));
    assert_eq!(next(&restarted, &root), Next::Ready(SECOND));
}

#[test]
fn two_folders_in_a_row_are_both_remembered() {
    let place = Place::new();
    let mut session = place.session();
    let (a, b) = (place.image_folder("a"), place.image_folder("b"));
    open_in_second(&mut session, &a);
    open(&mut session, &b, 3);
    session.finish();

    let expected = AppState {
        modes: [&a, &b]
            .map(|root| (folder_key(root), SECOND.to_string()))
            .into(),
        last_folder: Some(b),
    };
    assert_eq!(load_state(&place.state_file()).unwrap(), expected);
}

#[test]
fn state_of_another_program_is_kept() {
    let place = Place::new();
    let mut session = place.session();
    let root = place.image_folder("a");
    open(&mut session, &root, 3);
    session.finish();

    let mut state = load_state(&place.state_file()).unwrap();
    state.modes.insert("other".to_string(), FIRST.to_string());
    save_state(&place.state_file(), &state).unwrap();

    open(&mut session, &place.image_folder("b"), 3);
    session.finish();
    let modes = load_state(&place.state_file()).unwrap().modes;
    assert_eq!(modes.get("other").map(String::as_str), Some(FIRST));
    assert_eq!(modes.len(), 3);
}

#[test]
fn the_folder_can_be_remembered_again() {
    let place = Place::new();
    let mut session = place.session();
    session.remember_folder();
    session.finish();
    assert!(!place.state_file().exists());

    let root = place.image_folder("a");
    open(&mut session, &root, 3);
    session.finish();
    for in_trash in [false, true] {
        if in_trash {
            session.enter_trash(Vec::new());
        }
        let mut state = load_state(&place.state_file()).unwrap();
        state.last_folder = Some("other".into());
        state.modes.insert("other".to_string(), FIRST.to_string());
        save_state(&place.state_file(), &state).unwrap();

        session.remember_folder();
        session.finish();
        state.last_folder = Some(root.clone());
        assert_eq!(load_state(&place.state_file()).unwrap(), state);
    }
}

#[test]
fn an_unreadable_state_file_is_left_alone() {
    let place = Place::new();
    let inside = place.state_file().join("inside.txt");
    fs::create_dir(place.state_file()).unwrap();
    fs::write(&inside, "keep").unwrap();

    let mut session = place.session();
    assert_eq!(session.folder_to_reopen(), None);
    let root = place.image_folder("a");
    open_in_second(&mut session, &root);
    session.finish();
    assert_eq!(next(&session, &root), Next::Ready(SECOND));

    assert_eq!(fs::read_to_string(inside).unwrap(), "keep");
    assert_eq!(fs::read_dir(place.state_file()).unwrap().count(), 1);
}
