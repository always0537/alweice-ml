use std::fs;

use ml_files::write_last_index;
use ml_session::{Choice, Fit, Next};

use crate::common::{FIRST, FIRST_FILE, Place, SECOND, images, open};

fn choices(first: Fit) -> Vec<Choice> {
    [(FIRST, first), (SECOND, Fit::Fits("always".to_string()))]
        .map(|(id, fit)| Choice {
            id,
            name: id.to_string(),
            description: "a mode for tests".to_string(),
            fit,
        })
        .into()
}

#[test]
fn a_new_folder_asks_and_suggests_the_first_fit() {
    let place = Place::new();
    let root = place.image_folder("a");
    // The mode gets the text as it is, with the byte order mark.
    fs::write(root.join(FIRST_FILE), "\u{feff}car").unwrap();

    let prepared = place.session().prepare(root.clone(), images(&root, 2))();
    assert_eq!(prepared.root, root);
    assert_eq!(prepared.images, images(&root, 2));
    assert_eq!(
        prepared.next,
        Next::Ask {
            choices: choices(Fit::Fits(format!("{FIRST_FILE}: \u{feff}car"))),
            suggested: FIRST,
            lost: None,
        }
    );
}

#[test]
fn a_mode_without_its_file_is_not_suggested() {
    let place = Place::new();
    let missing = place.image_folder("missing");
    let unreadable = place.image_folder("unreadable");
    fs::create_dir(unreadable.join(FIRST_FILE)).unwrap();

    for root in [missing, unreadable] {
        let prepared = place.session().prepare(root.clone(), images(&root, 2))();
        assert_eq!(
            prepared.next,
            Next::Ask {
                choices: choices(Fit::Missing(format!("no {FIRST_FILE}"))),
                suggested: SECOND,
                lost: None,
            },
            "{}",
            root.display()
        );
    }
}

#[test]
fn an_empty_folder_does_not_ask() {
    let place = Place::new();
    let root = place.image_folder("a");
    write_last_index(&root, 3).unwrap();

    let prepared = place.session().prepare(root, Vec::new())();
    assert_eq!(prepared.next, Next::Empty);
    assert_eq!(prepared.last_index, 0);
}

#[test]
fn the_position_stays_in_range() {
    let place = Place::new();
    let session = place.session();
    let root = place.image_folder("a");
    let last_index = || session.prepare(root.clone(), images(&root, 5))().last_index;
    assert_eq!(last_index(), 0, "no position");

    for (saved, expected) in [(7, 4), (5, 4), (4, 4), (2, 2)] {
        write_last_index(&root, saved).unwrap();
        assert_eq!(last_index(), expected, "{saved}");
    }
}

#[test]
fn open_shows_the_folder() {
    let place = Place::new();
    let mut session = place.session();
    assert!(session.folder().is_none());

    let root = place.image_folder("a");
    write_last_index(&root, 1).unwrap();
    let prepared = session.prepare(root.clone(), images(&root, 3))();
    session.open(prepared, Some(SECOND));
    let folder = session.folder().unwrap();
    assert_eq!(folder.root, root);
    assert_eq!(folder.images[..], images(&root, 3));
    assert_eq!(folder.mode, Some(SECOND));
    assert_eq!(folder.index, Some(1));
    assert_eq!(folder.opened, 1);

    let empty = place.image_folder("empty");
    let prepared = session.prepare(empty.clone(), Vec::new())();
    session.open(prepared, None);
    let folder = session.folder().unwrap();
    assert_eq!(folder.root, empty);
    assert!(folder.images.is_empty());
    assert_eq!(folder.mode, None);
    assert_eq!(folder.index, None);
    assert_eq!(folder.opened, 2);

    open(&mut session, &root, 3);
    assert_eq!(session.folder().unwrap().opened, 3);
}

#[test]
fn mode_choices_look_at_the_files_again() {
    let place = Place::new();
    let mut session = place.session();
    assert_eq!(session.mode_choices()(), [], "no folder");

    let root = place.image_folder("a");
    open(&mut session, &root, 1);
    assert_eq!(
        session.mode_choices()(),
        choices(Fit::Missing(format!("no {FIRST_FILE}")))
    );

    fs::write(root.join(FIRST_FILE), "car").unwrap();
    assert_eq!(
        session.mode_choices()(),
        choices(Fit::Fits(format!("{FIRST_FILE}: car")))
    );
}
