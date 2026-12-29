use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ml_files::ImageFile;
use ml_session::{Format, Label, LabelSet, Parsed, ReadProblem, Saver, Session};

use crate::common::{Place, files, images, keep_others_from_reading, set_read_only};

/// One text per line.
pub type Lines = Vec<String>;

/// Content whose first line is `foreign` does not fit.
pub fn format() -> Format<Lines> {
    Format {
        parse: Arc::new(|text| {
            let content: Lines = text.lines().map(str::to_string).collect();
            Parsed {
                fits: content.first().is_none_or(|line| line != "foreign"),
                content,
            }
        }),
        to_text: |lines| (!lines.is_empty()).then(|| lines.join("\n")),
    }
}

pub fn lines(text: &str) -> Lines {
    text.lines().map(str::to_string).collect()
}

pub fn label_file(root: &Path, index: usize) -> PathBuf {
    root.join(format!("{index}.txt"))
}

pub fn on_disk(root: &Path, index: usize) -> Option<String> {
    fs::read_to_string(label_file(root, index)).ok()
}

pub fn new_set(root: &Path, count: usize, saver: Saver, read_only: bool) -> LabelSet<Lines> {
    LabelSet::new(images(root, count).into(), saver, format(), read_only)
}

pub fn read_all(set: &mut LabelSet<Lines>, count: usize) {
    let read = set.read((0..count).collect())();
    set.finish_read(read);
}

/// A folder of images whose labels were read, and the session that saves them.
pub struct Opened {
    pub session: Session,
    pub saver: Saver,
    pub root: PathBuf,
    pub set: LabelSet<Lines>,
    _place: Place,
}

/// An image for each of `labels`; `None` is an image without a label file.
pub fn opened(labels: &[Option<&str>], read_only: bool) -> Opened {
    let place = Place::new();
    let root = place.image_folder("a");
    for (index, label) in labels.iter().enumerate() {
        if let Some(text) = label {
            fs::write(label_file(&root, index), text).unwrap();
        }
    }
    let session = place.session();
    let saver = session.saver();
    let mut set = new_set(&root, labels.len(), saver.clone(), read_only);
    read_all(&mut set, labels.len());
    Opened {
        session,
        saver,
        root,
        set,
        _place: place,
    }
}

#[test]
fn each_image_gets_its_label() {
    let place = Place::new();
    let root = place.image_folder("a");
    for (index, text) in [(0, "car\nbus"), (2, ""), (3, "foreign\ncar")] {
        fs::write(label_file(&root, index), text).unwrap();
    }
    fs::write(label_file(&root, 4), b"\xa5\x64").unwrap();
    fs::write(label_file(&root, 5), "car").unwrap();
    let _open = keep_others_from_reading(&label_file(&root, 5));

    let session = place.session();
    let mut set = new_set(&root, 7, session.saver(), false);
    assert_eq!(set.get(0), Label::Unread);
    // There is no image 7.
    let read = set.read(vec![0, 1, 2, 3, 4, 5, 7])();
    assert_eq!(set.get(0), Label::Unread);
    set.finish_read(read);

    let empty = Lines::new();
    assert_eq!(set.get(0), Label::Ready(&lines("car\nbus")));
    assert_eq!(set.get(1), Label::Ready(&empty));
    assert_eq!(set.get(2), Label::Ready(&empty));
    assert_eq!(set.get(3), Label::Foreign(&lines("foreign\ncar")));
    assert_eq!(set.get(4), Label::Unreadable(ReadProblem::NotText));
    assert_eq!(set.get(5), Label::Unreadable(ReadProblem::Other));
    assert_eq!(set.get(6), Label::Unread);
    assert_eq!(set.get(7), Label::Unread);
}

#[test]
fn a_late_read_does_not_replace_an_edit() {
    let place = Place::new();
    let root = place.image_folder("a");
    fs::write(label_file(&root, 0), "old").unwrap();
    let session = place.session();
    let mut set = new_set(&root, 1, session.saver(), false);

    let late = set.read(vec![0])();
    read_all(&mut set, 1);
    assert!(set.edit(0, lines("new")));
    set.finish_read(late);
    assert_eq!(set.get(0), Label::Ready(&lines("new")));
}

#[test]
fn only_real_changes_of_editable_labels_are_saved() {
    let place = Place::new();
    let root = place.image_folder("a");
    let not_utf8 = b"\xa5\x64";
    for (index, text) in [
        (0, &b"car"[..]),
        (1, b"car"),
        (2, not_utf8),
        (3, b"foreign"),
    ] {
        fs::write(label_file(&root, index), text).unwrap();
    }
    let before = files(&root);
    let mut session = place.session();

    let mut set = new_set(&root, 4, session.saver(), false);
    let read = set.read(vec![0, 2, 3])();
    set.finish_read(read);
    assert!(set.can_edit(0));
    assert!(!set.edit(0, lines("car")), "no change");
    for index in 1..5 {
        assert!(!set.can_edit(index), "{index}");
        assert!(!set.edit(index, lines("new")), "{index}");
    }

    let mut read_only = new_set(&root, 4, session.saver(), true);
    read_all(&mut read_only, 4);
    assert!(!read_only.can_edit(0));
    assert!(!read_only.edit(0, lines("new")));
    assert_eq!(read_only.get(0), Label::Ready(&lines("car")));
    session.finish();
    assert_eq!(files(&root), before);

    assert!(set.edit(0, lines("new")));
    session.finish();
    assert_eq!(set.get(0), Label::Ready(&lines("new")));
    assert_eq!(on_disk(&root, 0).as_deref(), Some("new"));
    assert_eq!(files(&root)[1..], before[1..]);
}

#[test]
fn an_empty_label_deletes_the_file() {
    let mut opened = opened(&[Some("car")], false);
    assert!(opened.set.edit(0, Lines::new()));
    opened.session.finish();
    assert!(!label_file(&opened.root, 0).exists());
}

#[test]
fn an_edit_stays_when_saving_fails() {
    let mut opened = opened(&[Some("old")], false);
    let file = label_file(&opened.root, 0);
    set_read_only(&file, true);
    assert!(opened.set.edit(0, lines("new")));
    opened.session.finish();
    assert_eq!(opened.set.get(0), Label::Ready(&lines("new")));
    assert_eq!(opened.saver.failures(), [file.as_path()]);

    set_read_only(&file, false);
    assert!(opened.set.edit(0, lines("newer")));
    opened.session.finish();
    assert_eq!(on_disk(&opened.root, 0).as_deref(), Some("newer"));
    assert!(opened.saver.failures().is_empty());
}

#[test]
fn a_new_set_sees_the_last_edit() {
    let mut opened = opened(&[Some("old")], false);
    for count in 0..20 {
        let new = lines(&format!("new {count}"));
        assert!(opened.set.edit(0, new.clone()));
        let mut other = new_set(&opened.root, 1, opened.saver.clone(), false);
        read_all(&mut other, 1);
        assert_eq!(other.get(0), Label::Ready(&new));
    }
}

#[test]
fn reading_never_writes() {
    let place = Place::new();
    let root = place.image_folder("a");
    for (index, text) in [(0, "car\r\n\r\n"), (1, ""), (2, "foreign")] {
        fs::write(label_file(&root, index), text).unwrap();
    }
    let before = files(&root);
    let mut session = place.session();
    let mut set = new_set(&root, 4, session.saver(), false);
    read_all(&mut set, 4);
    for index in 0..4 {
        set.get(index);
        set.can_edit(index);
    }
    session.finish();
    assert_eq!(files(&root), before);
}

impl Opened {
    /// The label in memory, after checking that the file says the same.
    fn saved(&mut self, index: usize) -> String {
        self.session.finish();
        let Label::Ready(content) = self.set.get(index) else {
            panic!("{index} is not ready");
        };
        let content = content.join("\n");
        assert_eq!(
            on_disk(&self.root, index).unwrap_or_default(),
            content,
            "{index}"
        );
        content
    }
}

#[test]
fn undo_and_redo_save_each_step() {
    let mut opened = opened(&[Some("0")], false);
    assert!(!opened.set.undo(0));
    assert!(!opened.set.redo(0));
    for text in ["1", "2", "3"] {
        assert!(opened.set.edit(0, lines(text)));
    }
    for expected in ["2", "1", "0"] {
        assert!(opened.set.undo(0));
        assert_eq!(opened.saved(0), expected);
    }
    assert!(!opened.set.undo(0));
    assert_eq!(opened.saved(0), "0");
    for expected in ["1", "2", "3"] {
        assert!(opened.set.redo(0));
        assert_eq!(opened.saved(0), expected);
    }
    assert!(!opened.set.redo(0));
    assert_eq!(opened.saved(0), "3");

    assert!(opened.set.undo(0));
    assert!(!opened.set.edit(0, lines("2")), "no change");
    assert!(opened.set.redo(0), "still there");
    assert!(opened.set.undo(0));
    assert!(opened.set.edit(0, lines("4")));
    assert!(!opened.set.redo(0));
    assert_eq!(opened.saved(0), "4");
    assert!(opened.set.undo(0));
    assert_eq!(opened.saved(0), "2");
}

#[test]
fn the_last_fifty_steps_can_be_undone() {
    let mut opened = opened(&[Some("0")], false);
    for count in 1..=51 {
        assert!(opened.set.edit(0, lines(&count.to_string())));
    }
    let mut undone = 0;
    while opened.set.undo(0) {
        undone += 1;
    }
    assert_eq!(undone, 50);
    assert_eq!(opened.saved(0), "1");
}

#[test]
fn each_image_has_its_own_steps() {
    let mut opened = opened(&[Some("a0"), Some("b0")], false);
    for (index, text) in [(0, "a1"), (1, "b1"), (0, "a2"), (1, "b2")] {
        assert!(opened.set.edit(index, lines(text)));
    }
    assert!(opened.set.undo(0));
    assert!(opened.set.undo(0));
    assert!(!opened.set.undo(0));
    assert_eq!(opened.saved(0), "a0");
    assert_eq!(opened.saved(1), "b2");
}

#[test]
fn undo_deletes_and_restores_the_file() {
    let mut opened = opened(&[None, Some("car")], false);
    assert!(opened.set.edit(0, lines("new")));
    assert!(opened.set.edit(1, Lines::new()));
    opened.session.finish();
    assert_eq!(on_disk(&opened.root, 0).as_deref(), Some("new"));
    assert!(!label_file(&opened.root, 1).exists());

    assert!(opened.set.undo(0));
    assert!(opened.set.undo(1));
    opened.session.finish();
    assert!(!label_file(&opened.root, 0).exists());
    assert_eq!(on_disk(&opened.root, 1).as_deref(), Some("car"));
}

#[test]
fn the_format_is_judged_only_when_reading() {
    let mut opened = opened(&[Some("car")], false);
    assert!(opened.set.edit(0, lines("foreign")));
    assert!(opened.set.can_edit(0));
    assert_eq!(opened.saved(0), "foreign");
    assert!(opened.set.edit(0, lines("foreign\ncar")));
    assert!(opened.set.undo(0));
    assert_eq!(opened.saved(0), "foreign");
    assert!(opened.set.undo(0));
    assert_eq!(opened.saved(0), "car");
}

#[test]
fn starting_over_waits_for_the_first_edit() {
    let mut opened = opened(&[Some("foreign")], false);
    let before = files(&opened.root);
    opened.set.start_over(0);
    opened.session.finish();
    assert_eq!(opened.set.get(0), Label::Ready(&Lines::new()));
    assert!(opened.set.can_edit(0));
    assert!(!opened.set.undo(0));
    opened.session.finish();
    assert_eq!(files(&opened.root), before);

    assert!(opened.set.edit(0, lines("new")));
    assert_eq!(opened.saved(0), "new");
    assert!(opened.set.undo(0));
    assert!(!opened.set.undo(0));
    opened.session.finish();
    assert_eq!(opened.set.get(0), Label::Ready(&Lines::new()));
    assert!(!label_file(&opened.root, 0).exists());
}

#[test]
fn starting_over_needs_a_foreign_label() {
    let place = Place::new();
    let root = place.image_folder("a");
    fs::write(label_file(&root, 0), "car").unwrap();
    fs::write(label_file(&root, 1), b"\xa5\x64").unwrap();
    fs::write(label_file(&root, 3), "foreign").unwrap();
    let mut session = place.session();

    let mut set = new_set(&root, 4, session.saver(), false);
    let read = set.read(vec![0, 1])();
    set.finish_read(read);
    for index in [0, 1, 2, 4] {
        set.start_over(index);
    }
    assert_eq!(set.get(0), Label::Ready(&lines("car")));
    assert_eq!(set.get(1), Label::Unreadable(ReadProblem::NotText));
    assert_eq!(set.get(2), Label::Unread);
    assert_eq!(set.get(4), Label::Unread);

    let mut read_only = new_set(&root, 4, session.saver(), true);
    read_all(&mut read_only, 4);
    read_only.start_over(3);
    assert_eq!(read_only.get(3), Label::Foreign(&lines("foreign")));
    assert!(!read_only.can_edit(3));
    assert!(!read_only.edit(3, lines("new")));
    session.finish();
    assert_eq!(on_disk(&root, 3).as_deref(), Some("foreign"));
}

#[test]
fn images_with_the_same_label_file_keep_their_own_label() {
    let place = Place::new();
    let root = place.image_folder("a");
    let mut session = place.session();
    let images: Vec<_> = ["a.jpg", "a.png"]
        .map(|name| ImageFile {
            path: root.join(name),
            name: name.to_string(),
            bytes: 0,
        })
        .into();
    let mut set = LabelSet::new(images.into(), session.saver(), format(), false);
    read_all(&mut set, 2);
    assert!(set.edit(0, lines("first")));
    assert!(set.edit(1, lines("second")));
    session.finish();
    assert_eq!(set.get(0), Label::Ready(&lines("first")));
    assert_eq!(set.get(1), Label::Ready(&lines("second")));
    assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "second");
}

#[test]
fn a_label_read_while_the_folder_is_gone_cannot_be_edited() {
    let place = Place::new();
    let root = place.image_folder("a");
    fs::write(label_file(&root, 0), "old").unwrap();
    let mut session = place.session();
    let mut set = new_set(&root, 1, session.saver(), false);

    let away = root.with_file_name("away");
    fs::rename(&root, &away).unwrap();
    read_all(&mut set, 1);
    fs::rename(&away, &root).unwrap();
    assert_eq!(set.get(0), Label::Unreadable(ReadProblem::Other));
    assert!(!set.edit(0, lines("new")));
    session.finish();
    assert_eq!(on_disk(&root, 0).as_deref(), Some("old"));
}

#[test]
fn tells_whether_there_are_steps_to_undo_and_redo() {
    let mut opened = opened(&[Some("0"), Some("0")], false);
    let set = &mut opened.set;
    let steps = |set: &LabelSet<Lines>| (set.can_undo(0), set.can_redo(0));
    assert_eq!(steps(set), (false, false));
    set.edit(0, lines("1"));
    assert_eq!(steps(set), (true, false));
    set.edit(0, lines("2"));
    set.undo(0);
    assert_eq!(steps(set), (true, true));
    set.undo(0);
    assert_eq!(steps(set), (false, true));
    set.edit(0, lines("3"));
    assert_eq!(steps(set), (true, false));
    // The other image, and one that does not exist.
    for index in [1, 2] {
        assert!(!set.can_undo(index) && !set.can_redo(index), "{index}");
    }
}
