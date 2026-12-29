use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use ml_files::{ClassSettings, read_class_settings, read_last_index, write_class_settings};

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

#[test]
fn retry_writes_the_failed_files_again() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    saver.retry();
    session.finish();

    let root = place.image_folder("a");
    let [a, b] = ["a.txt", "b.txt"].map(|name| root.join(name));
    for file in [&a, &b] {
        fs::write(file, "old").unwrap();
        set_read_only(file, true);
        saver.save(file, text("new"));
    }
    session.finish();

    set_read_only(&a, false);
    saver.retry();
    session.finish();
    assert_eq!(fs::read_to_string(&a).unwrap(), "new");
    assert_eq!(fs::read_to_string(&b).unwrap(), "old");
    assert_eq!(saver.failures(), [b.as_path()]);

    set_read_only(&b, false);
    saver.retry();
    session.finish();
    assert_eq!(fs::read_to_string(&b).unwrap(), "new");
    assert!(saver.failures().is_empty());

    // Nothing is left to write again.
    fs::write(&a, "changed by another program").unwrap();
    saver.retry();
    session.finish();
    assert_eq!(
        fs::read_to_string(&a).unwrap(),
        "changed by another program"
    );
}

#[test]
fn retry_does_not_bring_back_older_text() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("0.txt");
    fs::write(&file, "old").unwrap();
    set_read_only(&file, true);
    saver.save(&file, text("first"));
    session.finish();

    saver.save(&file, text("second"));
    set_read_only(&file, false);
    saver.retry();
    session.finish();
    assert_eq!(fs::read_to_string(&file).unwrap(), "second");
    assert!(saver.failures().is_empty());
}

#[test]
fn changes_of_the_failures_are_announced() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let file = place.image_folder("a").join("0.txt");
    fs::write(&file, "old").unwrap();

    let (sender, seen) = mpsc::channel();
    saver.on_change({
        let saver = saver.clone();
        move || sender.send(saver.failures()).unwrap()
    });
    let (sender, seen_too) = mpsc::channel();
    saver.on_change(move || sender.send(()).unwrap());

    set_read_only(&file, true);
    saver.save(&file, text("first"));
    assert_eq!(seen.recv().unwrap(), [file.as_path()]);
    saver.save(&file, text("second"));
    session.finish();
    set_read_only(&file, false);
    saver.save(&file, text("third"));
    assert!(seen.recv().unwrap().is_empty());

    saver.save(&file, text("fourth"));
    drop(session);
    assert_eq!(seen.try_iter().count(), 0);
    assert_eq!(seen_too.try_iter().count(), 2);
}

fn class_settings(disabled: &str) -> ClassSettings {
    ClassSettings {
        disabled: vec![disabled.to_string()],
        shortcuts: [(0, 'a')].into(),
    }
}

#[test]
fn class_settings_and_position_do_not_overwrite_each_other() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let conf = root.join(".labeler.conf");
    fs::write(&conf, r#"{"theme": "dark"}"#).unwrap();
    open(&mut session, &root, 5);

    session.next();
    saver.save_class_settings(&root, class_settings("car"));
    session.next();
    saver.save_class_settings(&root, class_settings("bus"));
    session.next();
    session.finish();
    assert_eq!(read_class_settings(&root).unwrap(), class_settings("bus"));
    assert_eq!(read_last_index(&root), 3);
    assert!(
        fs::read_to_string(&conf)
            .unwrap()
            .contains(r#""theme": "dark""#)
    );
}

#[test]
fn class_settings_are_saved_like_labels() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let conf = root.join(".labeler.conf");
    let read = || saver.read_class_settings(&root).unwrap();
    assert_eq!(read(), ClassSettings::default());
    saver.save_class_settings(&root, class_settings("car"));
    assert_eq!(read(), class_settings("car"));
    session.finish();
    assert_eq!(read(), class_settings("car"));

    set_read_only(&conf, true);
    saver.save_class_settings(&root, class_settings("bus"));
    assert_eq!(read(), class_settings("bus"));
    session.finish();
    assert_eq!(read(), class_settings("bus"));
    assert_eq!(read_class_settings(&root).unwrap(), class_settings("car"));
    assert_eq!(saver.failures(), [conf.as_path()]);

    set_read_only(&conf, false);
    saver.retry();
    session.finish();
    assert_eq!(read_class_settings(&root).unwrap(), class_settings("bus"));
    assert!(saver.failures().is_empty());
}

#[test]
fn nothing_can_be_read_while_the_folder_is_gone() {
    let place = Place::new();
    let session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let file = root.join("0.txt");
    fs::write(&file, "old").unwrap();
    write_class_settings(&root, &class_settings("car")).unwrap();

    let away = root.with_file_name("away");
    fs::rename(&root, &away).unwrap();
    assert!(saver.read(&file).is_err());
    assert!(saver.read_class_settings(&root).is_err());

    fs::rename(&away, &root).unwrap();
    assert_eq!(saver.read(&file).unwrap(), text("old"));
    assert_eq!(
        saver.read_class_settings(&root).unwrap(),
        class_settings("car")
    );
}

#[test]
fn deleting_fails_while_the_folder_is_gone() {
    let place = Place::new();
    let mut session = place.session();
    let saver = session.saver();
    let root = place.image_folder("a");
    let file = root.join("0.txt");
    fs::write(&file, "old").unwrap();

    let away = root.with_file_name("away");
    fs::rename(&root, &away).unwrap();
    saver.save(&file, None);
    session.finish();
    assert_eq!(saver.failures(), [file.as_path()]);

    fs::rename(&away, &root).unwrap();
    saver.retry();
    session.finish();
    assert!(!file.exists());
    assert!(saver.failures().is_empty());
}
