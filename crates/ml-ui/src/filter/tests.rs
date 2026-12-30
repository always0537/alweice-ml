use std::sync::Arc;

use ml_files::ImageFile;
use ml_session::{Format, Parsed, Session};
use tempfile::TempDir;

use super::*;

/// Images without label files, so that each label is empty once it is read.
fn unread(folder: &TempDir, count: usize) -> LabelSet<String> {
    let images = (0..count)
        .map(|index| ImageFile {
            path: folder.path().join(format!("{index}.png")),
            name: format!("{index}.png"),
            bytes: 0,
        })
        .collect();
    let format = Format {
        parse: Arc::new(|text| Parsed {
            content: text.to_string(),
            fits: true,
        }),
        to_text: |text| Some(text.clone()),
    };
    // Only what is saved needs the session.
    let saver = Session::new(Vec::new(), folder.path().join("state.json")).saver();
    LabelSet::new(images, saver, format, false)
}

fn read(set: &mut LabelSet<String>, indices: Vec<usize>) {
    let labels = set.read(indices)();
    set.finish_read(labels);
}

fn says(wanted: &'static str) -> Option<Matches<String>> {
    Some(Box::new(
        move |label| matches!(label, Label::Ready(text) if text == wanted),
    ))
}

#[test]
fn looks_once_when_every_label_is_read() {
    let folder = TempDir::new().unwrap();
    let mut set = unread(&folder, 4);
    let mut filter = Filter::default();
    read(&mut set, vec![0, 1]);
    set.edit(1, "a".to_string());

    assert_eq!(filter.change(says("a"), &set), None);
    assert!(filter.is_waiting());
    assert_eq!(filter.labels_changed(&set), None);
    assert_eq!(filter.change(says(""), &set), None);
    assert!(filter.is_waiting());
    assert_eq!(filter.found(), None);

    // The last label that is missing is the one of a deleted image.
    read(&mut set, vec![2]);
    assert_eq!(filter.labels_changed(&set), None);
    set.remove(3);
    assert_eq!(filter.labels_changed(&set), Some(vec![0, 2]));
    assert!(!filter.is_waiting());
    assert_eq!(filter.found(), Some(2));

    set.edit(0, "a".to_string());
    assert_eq!(filter.labels_changed(&set), None);
    set.put_back(3);
    read(&mut set, vec![3]);
    assert_eq!(filter.labels_changed(&set), None);
    assert_eq!(filter.found(), Some(2));

    // Now it does not have to wait.
    assert_eq!(filter.change(says("a"), &set), Some(Some(vec![0, 1])));
    assert_eq!(filter.change(None, &set), Some(None));
    assert_eq!(filter.found(), None);
}

#[test]
fn without_a_condition_nothing_is_waited_for() {
    let folder = TempDir::new().unwrap();
    let mut set = unread(&folder, 2);
    let mut filter = Filter::default();
    assert_eq!(filter.change(says(""), &set), None);
    assert_eq!(filter.change(None, &set), Some(None));
    assert!(!filter.is_waiting());

    read(&mut set, vec![0, 1]);
    assert_eq!(filter.labels_changed(&set), None);
    assert_eq!(filter.found(), None);
}
