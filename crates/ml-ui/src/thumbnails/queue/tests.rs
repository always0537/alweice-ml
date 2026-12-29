use super::*;

/// Of an image that was never forgotten.
fn key(opened: u64, index: usize) -> Key {
    Forgotten::default().key(opened, index)
}

/// Starts reading and returns the indices.
fn start(queue: &mut Queue<usize>) -> Vec<usize> {
    queue.start().into_iter().map(|key| key.index).collect()
}

/// Reads everything that is visible. The value of an image is its index.
fn read_all(queue: &mut Queue<usize>) -> Vec<usize> {
    let mut dropped = Vec::new();
    loop {
        let keys = queue.start();
        if keys.is_empty() {
            return dropped;
        }
        for key in keys {
            dropped.extend(queue.finish(key, Some(key.index)));
        }
    }
}

#[test]
fn reads_three_at_a_time_from_the_top() {
    let mut queue = Queue::new();
    queue.reset(1);
    queue.show((10..15).collect());
    assert_eq!(start(&mut queue), [10, 11, 12]);
    assert!(start(&mut queue).is_empty());

    assert!(queue.finish(key(1, 11), Some(11)).is_empty());
    assert_eq!(start(&mut queue), [13]);
    assert_eq!(queue.get(11), Some(Some(&11)));
    assert_eq!(queue.get(10), None);
}

#[test]
fn reads_the_latest_first() {
    let mut queue = Queue::new();
    queue.show((0..5).collect());
    assert_eq!(start(&mut queue), [0, 1, 2]);
    // 3 and 4 have been waiting for longer than 5 and 6.
    queue.show((2..7).collect());
    for (done, next) in [(0, 5), (1, 6), (2, 3), (5, 4)] {
        queue.finish(key(0, done), Some(done));
        assert_eq!(start(&mut queue), [next]);
    }
}

#[test]
fn what_scrolled_away_is_not_read() {
    let mut queue = Queue::new();
    queue.show((0..8).collect());
    assert_eq!(start(&mut queue), [0, 1, 2]);
    queue.show((100..102).collect());
    for index in 0..3 {
        // Already started, so it is kept.
        assert!(queue.finish(key(0, index), Some(index)).is_empty());
    }
    assert_eq!(start(&mut queue), [100, 101]);
    assert!(start(&mut queue).is_empty());
}

#[test]
fn nothing_is_read_twice() {
    let mut queue = Queue::new();
    queue.show((0..2).collect());
    assert_eq!(start(&mut queue), [0, 1]);
    queue.show((0..2).collect());
    assert!(start(&mut queue).is_empty());

    queue.finish(key(0, 0), None);
    queue.finish(key(0, 1), Some(1));
    assert_eq!(queue.get(0), Some(None));
    queue.show((5..5).collect());
    queue.show((0..2).collect());
    assert!(start(&mut queue).is_empty());
}

#[test]
fn drops_what_was_hidden_the_longest() {
    let mut queue = Queue::new();
    for first in (0..500).step_by(10) {
        queue.show((first..first + 10).collect());
        assert!(read_all(&mut queue).is_empty());
    }
    // Seen again, so 10 to 19 are the oldest now.
    queue.show((0..10).collect());
    queue.show((500..503).collect());
    assert_eq!(read_all(&mut queue), [10, 11, 12]);
    assert_eq!(queue.get(10), None);
    assert_eq!(queue.get(0), Some(Some(&0)));

    // It is read again when it is needed.
    queue.show((10..11).collect());
    assert_eq!(start(&mut queue), [10]);
}

#[test]
fn unreadable_images_do_not_count() {
    let mut queue = Queue::new();
    queue.show((0..1).collect());
    for key in queue.start() {
        queue.finish(key, None);
    }
    for first in (1..501).step_by(10) {
        queue.show((first..first + 10).collect());
        assert!(read_all(&mut queue).is_empty());
    }
    assert_eq!(queue.get(0), Some(None));
}

#[test]
fn what_is_visible_is_never_dropped() {
    let mut queue = Queue::new();
    queue.show((0..510).collect());
    assert!(read_all(&mut queue).is_empty());
    assert!((0..510).all(|index| queue.get(index).is_some()));
}

#[test]
fn another_folder_starts_over() {
    let mut queue = Queue::new();
    queue.reset(1);
    queue.show((0..4).collect());
    assert_eq!(start(&mut queue), [0, 1, 2]);
    queue.finish(key(1, 0), Some(10));

    assert_eq!(queue.reset(2), [10]);
    assert_eq!(queue.get(0), None);
    queue.show((0..4).collect());
    // Two reads of the old folder still run.
    assert_eq!(queue.start(), [key(2, 0)]);
    assert_eq!(queue.finish(key(1, 1), Some(11)), [11]);
    assert_eq!(queue.get(1), None);
    assert_eq!(queue.start(), [key(2, 1)]);
}

#[test]
fn a_forgotten_thumbnail_is_read_again() {
    let mut queue = Queue::new();
    queue.show(vec![0, 1]);
    read_all(&mut queue);

    assert_eq!(queue.forget(0, 1), Some(1));
    assert_eq!(queue.get(1), None);
    assert_eq!(start(&mut queue), [1]);

    // One that is not visible waits until it is.
    queue.show(vec![5]);
    read_all(&mut queue);
    assert_eq!(queue.forget(0, 0), Some(0));
    assert!(start(&mut queue).is_empty());
    queue.show(vec![0]);
    assert_eq!(start(&mut queue), [0]);
}

#[test]
fn a_read_from_before_forgetting_does_not_count() {
    let mut queue = Queue::new();
    queue.reset(1);
    queue.show(vec![0]);
    let old = queue.start()[0];
    assert_eq!(queue.forget(1, 0), None);
    let new = queue.start()[0];
    assert!(queue.finish(new, Some(10)).is_empty());
    assert_eq!(queue.finish(old, Some(11)), [11]);
    assert_eq!(queue.get(0), Some(Some(&10)));
}

#[test]
fn forgetting_lasts_while_another_folder_is_shown() {
    let mut queue = Queue::new();
    queue.reset(1);
    queue.show(vec![0]);
    let old = queue.start()[0];
    queue.forget(1, 0);
    queue.reset(2);
    queue.show(vec![0]);
    read_all(&mut queue);
    // Of the folder that is not shown now.
    queue.forget(1, 0);
    assert_eq!(queue.get(0), Some(Some(&0)));

    queue.reset(1);
    queue.show(vec![0]);
    let new = queue.start()[0];
    assert_eq!(queue.finish(old, Some(11)), [11]);
    assert_eq!(queue.get(0), None);
    queue.finish(new, Some(10));
    assert_eq!(queue.get(0), Some(Some(&10)));
}
