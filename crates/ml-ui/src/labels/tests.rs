use std::cell::Cell;
use std::fs;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{Entity, TestAppContext};
use ml_files::ImageFile;
use ml_session::{Format, Parsed, Session};
use tempfile::TempDir;

use super::*;

#[test]
fn a_batch_starts_with_what_the_user_sees() {
    let batch = next_batch(200, 150, &[148, 149, 150, 151, 152], |_| true);
    assert_eq!(batch.len(), 64);
    assert_eq!(batch[..7], [150, 148, 149, 151, 152, 0, 1]);

    // Nothing is read twice, and nothing outside the folder.
    let batch = next_batch(5, 4, &[3, 4, 5, 6, 7, 8], |index| index != 3);
    assert_eq!(batch, [4, 0, 1, 2]);
    assert!(next_batch(5, 4, &[3, 4, 5, 6, 7, 8], |_| false).is_empty());
}

/// Images that all have a label file with their index in it.
fn images_in(folder: &TempDir, count: usize) -> Arc<[ImageFile]> {
    (0..count)
        .map(|index| {
            fs::write(
                folder.path().join(format!("{index}.txt")),
                index.to_string(),
            )
            .unwrap();
            let name = format!("{index}.png");
            ImageFile {
                path: folder.path().join(&name),
                name,
                bytes: 0,
            }
        })
        .collect()
}

fn labels(folder: &TempDir, count: usize, cx: &mut TestAppContext) -> Entity<Labels<String>> {
    let images = images_in(folder, count);
    let format = Format {
        parse: Arc::new(|text| Parsed {
            content: text.to_string(),
            fits: true,
        }),
        to_text: |text| Some(text.clone()),
    };
    // Only what is saved needs the session.
    let saver = Session::new(Vec::new(), folder.path().join("state.json")).saver();
    cx.new(|cx| Labels::new(LabelSet::new(images, saver, format, false), cx))
}

fn read(labels: &Entity<Labels<String>>, cx: &mut TestAppContext) -> Vec<usize> {
    labels.read_with(cx, |labels, _| {
        (0..labels.set().count())
            .filter(|index| labels.set().get(*index) == Label::Ready(&index.to_string()))
            .collect()
    })
}

#[gpui_kit::test]
fn the_next_batch_follows_the_user(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let labels = labels(&folder, 200, cx);
    // Starts the first batch.
    cx.executor().tick();
    labels.update(cx, |labels, _| labels.first(190, (188..192).collect()));

    let mut batches = vec![Vec::new()];
    loop {
        let now = read(&labels, cx);
        if now != *batches.last().unwrap() {
            batches.push(now);
        }
        if !cx.executor().tick() {
            break;
        }
    }
    let first: Vec<usize> = (0..64).collect();
    let second: Vec<usize> = (0..124).chain(188..192).collect();
    assert_eq!(batches[1], first);
    assert_eq!(batches[2], second);
}

#[gpui_kit::test]
fn observers_hear_of_every_change(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let labels = labels(&folder, 100, cx);
    let heard = Rc::new(Cell::new(0));
    let count = heard.clone();
    cx.update(|cx| cx.observe(&labels, move |_, _| count.set(count.get() + 1)))
        .detach();

    cx.run_until_parked();
    assert_eq!(heard.take(), 2);

    let changed = labels.update(cx, |labels, cx| {
        labels.change(cx, |set| set.edit(0, "new".to_string()))
    });
    assert!(changed);
    cx.run_until_parked();
    assert_eq!(heard.take(), 1);
}

#[gpui_kit::test]
fn labels_that_become_unread_are_read(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let labels = labels(&folder, 3, cx);
    cx.run_until_parked();
    assert_eq!(read(&labels, cx), [0, 1, 2]);

    labels.update(cx, |labels, cx| labels.change(cx, |set| set.remove(1)));
    cx.run_until_parked();
    assert_eq!(read(&labels, cx), [0, 2]);

    let more = images_in(&folder, 5);
    let heard = Rc::new(Cell::new(0));
    let count = heard.clone();
    cx.update(|cx| cx.observe(&labels, move |_, _| count.set(count.get() + 1)))
        .detach();
    labels.update(cx, |labels, cx| labels.change(cx, |set| set.put_back(1)));
    // Starts the batch with that label.
    cx.executor().tick();
    labels.update(cx, |labels, cx| labels.change(cx, |set| set.add(more)));
    cx.run_until_parked();
    assert_eq!(read(&labels, cx), [0, 1, 2, 3, 4]);
    // Two changes and two batches. Reading twice at once would make it more.
    assert_eq!(heard.take(), 4);
}

#[gpui_kit::test]
fn progress_leaves_out_deleted_images(cx: &mut TestAppContext) {
    let folder = TempDir::new().unwrap();
    let labels = labels(&folder, 102, cx);
    let progress = |cx: &mut TestAppContext| labels.read_with(cx, |labels, _| labels.progress());
    cx.executor().tick();
    labels.update(cx, |labels, cx| {
        labels.change(cx, |set| {
            // One of the first batch, and one of the second.
            set.remove(0);
            set.remove(101);
        });
    });
    assert_eq!(progress(cx), (0, 100));
    while progress(cx).0 == 0 {
        assert!(cx.executor().tick(), "nothing was read");
    }
    assert_eq!(progress(cx), (63, 100));

    cx.run_until_parked();
    assert_eq!(progress(cx), (100, 100));
    labels.update(cx, |labels, cx| labels.change(cx, |set| set.put_back(0)));
    assert_eq!(progress(cx), (100, 101));
}
