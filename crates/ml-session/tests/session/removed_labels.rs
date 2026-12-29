use std::fs;
use std::path::{Path, PathBuf};

use ml_files::ImageFile;
use ml_session::{Label, LabelSet};

use crate::common::{Place, files, images};
use crate::label_set::{
    Lines, Opened, format, label_file, lines, new_set, on_disk, opened, read_all,
};

/// What the label is after everything is read again.
fn read_again(set: &mut LabelSet<Lines>, index: usize) -> Lines {
    let read = set.read(vec![index])();
    set.finish_read(read);
    let Label::Ready(content) = set.get(index) else {
        panic!("{index} is not ready");
    };
    content.clone()
}

/// Moves a label file away like deleting its image does, and says where it is.
fn move_away(root: &Path, index: usize) -> PathBuf {
    let away = root.join(".deleted");
    fs::create_dir_all(&away).unwrap();
    let away = away.join(format!("{index}.txt"));
    fs::rename(label_file(root, index), &away).unwrap();
    away
}

/// Images with a label file each, of which none was read.
fn unread(labels: &[&str]) -> Opened {
    let labels: Vec<_> = labels.iter().map(|text| Some(*text)).collect();
    let mut opened = opened(&labels, false);
    opened.set = new_set(&opened.root, labels.len(), opened.saver.clone(), false);
    opened
}

#[test]
fn a_read_during_a_removal_is_dropped() {
    let mut opened = unread(&["car"]);
    let read = opened.set.read(vec![0]);
    opened.set.remove(0);
    move_away(&opened.root, 0);
    opened.set.finish_read(read());
    assert_eq!(opened.set.get(0), Label::Removed);
}

#[test]
fn an_old_read_does_not_empty_a_restored_label() {
    let mut opened = unread(&["car"]);
    let before = fs::read(label_file(&opened.root, 0)).unwrap();
    let read = opened.set.read(vec![0]);
    opened.set.remove(0);
    let away = move_away(&opened.root, 0);
    // It finds no file.
    let late = read();
    fs::rename(away, label_file(&opened.root, 0)).unwrap();
    opened.set.put_back(0);
    opened.set.finish_read(late);
    assert_eq!(opened.set.get(0), Label::Unread);

    assert_eq!(read_again(&mut opened.set, 0), lines("car"));
    assert!(opened.set.edit(0, lines("car\nbus")));
    assert!(opened.set.undo(0));
    opened.session.finish();
    assert_eq!(fs::read(label_file(&opened.root, 0)).unwrap(), before);
}

#[test]
fn a_failed_removal_keeps_the_label() {
    let mut opened = unread(&["car"]);
    let read = opened.set.read(vec![0]);
    opened.set.remove(0);
    let away = move_away(&opened.root, 0);
    let late = read();
    // The image could not be moved, so the label goes back.
    fs::rename(away, label_file(&opened.root, 0)).unwrap();
    opened.set.put_back(0);
    opened.set.finish_read(late);
    assert_eq!(opened.set.get(0), Label::Unread);
    assert_eq!(read_again(&mut opened.set, 0), lines("car"));
}

#[test]
fn every_removal_counts() {
    let mut opened = unread(&["car"]);
    let late = opened.set.read(vec![0])();
    for _ in 0..2 {
        opened.set.remove(0);
        opened.set.put_back(0);
    }
    opened.set.finish_read(late);
    assert_eq!(opened.set.get(0), Label::Unread);
}

#[test]
fn the_rest_of_a_batch_is_kept() {
    let mut opened = unread(&["a", "b", "c"]);
    let read = opened.set.read(vec![0, 1, 2]);
    opened.set.remove(1);
    opened.set.finish_read(read());
    assert_eq!(opened.set.get(0), Label::Ready(&lines("a")));
    assert_eq!(opened.set.get(1), Label::Removed);
    assert_eq!(opened.set.get(2), Label::Ready(&lines("c")));
}

#[test]
fn a_removed_label_cannot_change() {
    let mut opened = opened(&[Some("0"), Some("foreign")], false);
    for text in ["1", "2"] {
        assert!(opened.set.edit(0, lines(text)));
    }
    assert!(opened.set.undo(0));
    opened.session.finish();
    let before = files(&opened.root);

    let set = &mut opened.set;
    for index in [0, 1] {
        set.remove(index);
        assert!(!set.can_edit(index), "{index}");
        assert!(!set.can_undo(index), "{index}");
        assert!(!set.can_redo(index), "{index}");
        assert!(!set.edit(index, lines("new")), "{index}");
        assert!(!set.undo(index), "{index}");
        assert!(!set.redo(index), "{index}");
        assert!(!set.start_over(index), "{index}");
        let read = set.read(vec![index])();
        set.finish_read(read);
        assert_eq!(set.get(index), Label::Removed, "{index}");
    }
    opened.session.finish();
    assert_eq!(files(&opened.root), before);
}

#[test]
fn a_removed_label_is_not_read() {
    let mut opened = unread(&["a"]);
    opened.set.remove(0);
    let read = opened.set.read(vec![0]);
    opened.set.put_back(0);
    opened.set.finish_read(read());
    assert_eq!(opened.set.get(0), Label::Unread);
}

#[test]
fn a_restored_label_starts_anew() {
    let mut opened = opened(&[Some("a0"), Some("b0")], false);
    for (index, text) in [(0, "a1"), (1, "b1")] {
        assert!(opened.set.edit(index, lines(text)));
    }
    opened.session.finish();
    opened.set.remove(0);
    opened.set.put_back(0);
    assert_eq!(read_again(&mut opened.set, 0), lines("a1"));
    assert!(!opened.set.undo(0));
    assert!(!opened.set.redo(0));

    assert_eq!(opened.set.get(1), Label::Ready(&lines("b1")));
    assert!(opened.set.undo(1));
    assert_eq!(opened.set.get(1), Label::Ready(&lines("b0")));
}

#[test]
fn a_shared_label_file_stays_for_the_other_image() {
    let place = Place::new();
    let root = place.image_folder("a");
    fs::write(root.join("a.txt"), "car").unwrap();
    let session = place.session();
    let images: Vec<_> = ["a.jpg", "a.png"]
        .map(|name| ImageFile {
            path: root.join(name),
            name: name.to_string(),
            bytes: 0,
        })
        .into();
    let mut set = LabelSet::new(images.into(), session.saver(), format(), false);
    read_all(&mut set, 2);
    assert!(set.edit(1, lines("bus")));

    set.remove(0);
    assert_eq!(set.get(1), Label::Ready(&lines("bus")));
    assert!(set.undo(1));
    assert_eq!(set.get(1), Label::Ready(&lines("car")));
}

#[test]
fn more_images_go_last() {
    let mut opened = opened(&[Some("a0"), Some("b"), Some("c")], false);
    let root = opened.root.clone();
    let mut set = new_set(&root, 3, opened.saver.clone(), false);
    let read = set.read(vec![0, 1])();
    set.finish_read(read);
    assert!(set.edit(0, lines("a1")));
    set.remove(1);
    let early = set.read(vec![2]);
    let late = set.read(vec![2])();
    fs::write(label_file(&root, 3), "d").unwrap();
    fs::write(label_file(&root, 4), "e").unwrap();

    set.add(images(&root, 5).into());
    assert_eq!(set.count(), 5);
    assert_eq!(set.get(0), Label::Ready(&lines("a1")));
    assert_eq!(set.get(1), Label::Removed);
    for index in 2..5 {
        assert_eq!(set.get(index), Label::Unread, "{index}");
    }
    set.finish_read(late);
    set.finish_read(early());
    assert_eq!(set.get(2), Label::Ready(&lines("c")));
    assert_eq!(read_again(&mut set, 3), lines("d"));
    assert_eq!(read_again(&mut set, 4), lines("e"));
    assert!(set.undo(0));
    assert!(set.edit(4, lines("new")));
    opened.session.finish();
    assert_eq!(on_disk(&root, 0).as_deref(), Some("a0"));
    assert_eq!(on_disk(&root, 4).as_deref(), Some("new"));

    set.add(images(&root, 2).into());
    assert_eq!(set.count(), 5, "fewer images");
    assert_eq!(set.get(4), Label::Ready(&lines("new")));
}

#[test]
fn removals_need_an_image() {
    let mut opened = unread(&["a"]);
    // It was not removed, so the read is still good.
    let read = opened.set.read(vec![0]);
    opened.set.put_back(0);
    for index in [1, usize::MAX] {
        opened.set.remove(index);
        opened.set.put_back(index);
        assert_eq!(opened.set.get(index), Label::Unread);
    }
    opened.set.finish_read(read());
    assert_eq!(opened.set.get(0), Label::Ready(&lines("a")));
    assert_eq!(opened.set.count(), 1);

    let mut read_only = new_set(&opened.root, 1, opened.saver.clone(), true);
    read_all(&mut read_only, 1);
    read_only.remove(0);
    assert_eq!(read_only.get(0), Label::Removed);
    read_only.put_back(0);
    assert_eq!(read_only.get(0), Label::Unread);
    assert_eq!(read_again(&mut read_only, 0), lines("a"));
}
