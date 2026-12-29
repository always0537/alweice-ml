use std::fs;
use std::path::PathBuf;

use crate::common::{Place, keep_others_from_writing, set_read_only, text};

#[test]
fn settling_waits_for_the_file() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let file = root.join("label.txt");
    let upper = PathBuf::from(file.to_str().unwrap().to_uppercase());
    assert!(saver.settle(&file), "never saved");

    for count in 0..20 {
        let new = count.to_string();
        for other in 0..5 {
            saver.save(&root.join(format!("{other}.txt")), text(&new));
        }
        saver.save(&file, text(&new));
        let way = if count % 2 == 0 { &file } else { &upper };
        assert!(saver.settle(way));
        assert_eq!(fs::read_to_string(&file).unwrap(), new);
    }

    saver.save(&file, None);
    assert!(saver.settle(&file));
    assert!(!file.exists());
}

#[test]
fn settling_tries_a_failed_file_again() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("0.txt");
    fs::write(&file, "old").unwrap();
    let open = keep_others_from_writing(&file);
    saver.save(&file, text("new"));
    assert!(!saver.settle(&file));
    assert_eq!(saver.failures(), [file.as_path()]);
    assert!(!saver.settle(&file), "still in use");
    assert_eq!(saver.failures(), [file.as_path()]);

    drop(open);
    assert!(saver.settle(&file));
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    assert!(saver.failures().is_empty());
}

#[test]
fn settling_is_about_one_file() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let [file, other] = ["0.txt", "other.txt"].map(|name| root.join(name));
    fs::write(&other, "old").unwrap();
    set_read_only(&other, true);
    saver.save(&other, text("new"));
    session.finish();

    // It could be written now, but nobody asked for it.
    set_read_only(&other, false);
    saver.save(&file, text("new"));
    assert!(saver.settle(&file));
    session.finish();
    assert_eq!(saver.failures(), [other.as_path()]);
    assert_eq!(fs::read_to_string(&other).unwrap(), "old");
}

#[test]
fn settling_all_tries_everything_once() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let [new, fixed, locked] = ["new.txt", "fixed.txt", "locked.txt"].map(|name| root.join(name));
    for file in [&fixed, &locked] {
        fs::write(file, "old").unwrap();
        set_read_only(file, true);
        saver.save(file, text("new"));
    }
    session.finish();
    assert_eq!(saver.failures(), [fixed.clone(), locked.clone()]);

    set_read_only(&fixed, false);
    saver.save(&new, text("new"));
    saver.settle_all();
    assert_eq!(fs::read_to_string(&new).unwrap(), "new");
    assert_eq!(fs::read_to_string(&fixed).unwrap(), "new");
    assert_eq!(fs::read_to_string(&locked).unwrap(), "old");
    assert_eq!(saver.failures(), [locked]);
}

#[test]
fn settling_ends_without_the_session() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let [written, locked] = ["0.txt", "locked.txt"].map(|name| root.join(name));
    fs::write(&locked, "old").unwrap();
    set_read_only(&locked, true);
    saver.save(&written, text("new"));
    saver.save(&locked, text("new"));
    drop(session);

    assert!(saver.settle(&written));
    assert!(!saver.settle(&locked));
    saver.settle_all();
    assert_eq!(saver.failures(), [locked.as_path()]);

    saver.save(&written, text("too late"));
    assert!(!saver.settle(&written));
    saver.settle_all();
    assert_eq!(fs::read_to_string(&written).unwrap(), "new");
}
