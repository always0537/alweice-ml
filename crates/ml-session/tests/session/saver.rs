use std::fs;
use std::path::{Path, PathBuf};

use crate::common::{Place, keep_others_from_reading, keep_others_from_writing, open};
use crate::common::{set_read_only, text};

#[test]
fn text_is_written_and_deleted() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    fs::write(root.join("old.txt"), "a longer old text").unwrap();
    fs::write(root.join("deleted.txt"), "old").unwrap();

    saver.save(&root.join("new.txt"), text("new"));
    saver.save(&root.join("old.txt"), text("車"));
    saver.save(&root.join("deleted.txt"), None);
    saver.save(&root.join("missing.txt"), None);
    session.finish();

    assert_eq!(fs::read_to_string(root.join("new.txt")).unwrap(), "new");
    assert_eq!(fs::read_to_string(root.join("old.txt")).unwrap(), "車");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    assert!(saver.failures().is_empty());
}

#[test]
fn a_read_only_file_is_not_touched() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("0.txt");
    fs::write(&file, "old").unwrap();
    set_read_only(&file, true);

    for new in [text("new"), None] {
        saver.save(&file, new);
        session.finish();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(saver.failures(), [file.as_path()]);
    }
}

#[test]
fn a_file_in_use_counts_as_failed() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("0.txt");
    fs::write(&file, "old").unwrap();
    let _open = keep_others_from_writing(&file);

    for new in [text("new"), None] {
        saver.save(&file, new);
        session.finish();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(saver.failures(), [file.as_path()]);
    }
}

#[test]
fn failures_keep_the_order_of_the_first_failure() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let [a, b] = ["a.txt", "b.txt"].map(|name| root.join(name));
    for file in [&a, &b] {
        fs::write(file, "old").unwrap();
        set_read_only(file, true);
        saver.save(file, text("new"));
        session.finish();
    }
    assert_eq!(saver.failures(), [a.clone(), b.clone()]);

    saver.save(&a, text("newer"));
    session.finish();
    assert_eq!(saver.failures(), [a.clone(), b.clone()]);

    set_read_only(&a, false);
    saver.save(&a, text("newest"));
    session.finish();
    assert_eq!(saver.failures(), [b]);
    assert_eq!(fs::read_to_string(a).unwrap(), "newest");
}

#[test]
fn reading_prefers_what_is_not_on_disk_yet() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let read = |file: &Path| saver.read(file).unwrap();

    // Some are read while they wait, some while they are written.
    let file = root.join("0.txt");
    for count in 0..50 {
        let new = (count % 5 != 0).then(|| count.to_string());
        saver.save(&file, new.clone());
        assert_eq!(read(&file), new);
    }

    let locked = root.join("locked.txt");
    fs::write(&locked, "old").unwrap();
    set_read_only(&locked, true);
    for new in [text("first"), text("second"), None] {
        saver.save(&locked, new.clone());
        assert_eq!(read(&locked), new);
        session.finish();
        assert_eq!(saver.failures(), [locked.as_path()]);
        assert_eq!(read(&locked), new);
    }
}

#[test]
fn reading_falls_back_to_the_disk() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("0.txt");
    assert_eq!(saver.read(&file).unwrap(), None);

    fs::write(&file, "text").unwrap();
    assert_eq!(saver.read(&file).unwrap(), text("text"));

    let _open = keep_others_from_reading(&file);
    assert!(saver.read(&file).is_err());
}

#[test]
fn paths_ignore_upper_and_lower_case() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("label.txt");
    let upper = PathBuf::from(file.to_str().unwrap().to_uppercase());
    fs::write(&file, "old").unwrap();
    set_read_only(&file, true);

    saver.save(&file, text("first"));
    session.finish();
    assert_eq!(saver.failures(), [file.as_path()]);
    saver.save(&upper, text("second"));
    session.finish();
    assert_eq!(
        saver.failures(),
        [upper.as_path()],
        "the last way to write it"
    );
    assert_eq!(saver.read(&file).unwrap(), text("second"));
    assert_eq!(saver.read(&upper).unwrap(), text("second"));

    set_read_only(&file, false);
    saver.save(&file, text("third"));
    session.finish();
    assert!(saver.failures().is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "third");
}

#[test]
fn finish_returns_after_a_failure() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let locked = root.join("locked.txt");
    fs::write(&locked, "old").unwrap();
    set_read_only(&locked, true);

    saver.save(&locked, text("new"));
    session.finish();
    assert_eq!(saver.failures(), [locked.as_path()]);

    let other = root.join("other.txt");
    saver.save(&other, text("new"));
    session.finish();
    assert_eq!(fs::read_to_string(other).unwrap(), "new");
    assert_eq!(saver.failures(), [locked]);
}

#[test]
fn dropping_the_session_writes_what_is_left() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let files: Vec<_> = (0..20)
        .map(|index| root.join(format!("{index}.txt")))
        .collect();
    for file in &files {
        saver.save(file, text("new"));
    }
    drop(session);
    for file in &files {
        assert_eq!(fs::read_to_string(file).unwrap(), "new");
    }

    // Too late to be written, but not a crash.
    saver.save(&files[0], text("newer"));
}

#[test]
fn a_position_that_fails_is_not_reported() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let conf = root.join(".labeler.conf");
    fs::write(&conf, "{}").unwrap();
    set_read_only(&conf, true);

    open(&mut session, &root, 3);
    assert!(session.next());
    session.finish();
    assert_eq!(fs::read_to_string(&conf).unwrap(), "{}");
    assert!(saver.failures().is_empty());
}
