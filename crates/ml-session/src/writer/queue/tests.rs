use super::*;

fn position(key: &str, index: usize) -> Write {
    Write::Position {
        key: key.to_string(),
        root: PathBuf::from(key),
        index,
    }
}

fn state(last_folder: Option<&str>, modes: &[(&str, &str)]) -> Write {
    Write::State(AppState {
        last_folder: last_folder.map(PathBuf::from),
        modes: modes
            .iter()
            .map(|(key, mode)| (key.to_string(), mode.to_string()))
            .collect(),
    })
}

fn text(key: &str, text: Option<&str>) -> Write {
    Write::Text {
        key: key.to_string(),
        file: PathBuf::from(key),
        text: text.map(str::to_string),
    }
}

#[test]
fn only_the_newest_position_of_a_folder_waits() {
    let mut queue = Queue::default();
    for write in [position("a", 1), position("b", 5), position("a", 2)] {
        queue.push(write);
    }
    assert_eq!(queue.waiting, [position("a", 2), position("b", 5)]);
}

#[test]
fn waiting_state_changes_are_put_together() {
    let mut queue = Queue::default();
    queue.push(state(Some("a"), &[("a", "first")]));
    queue.push(position("a", 1));
    queue.push(state(Some("b"), &[("b", "first")]));
    // Switching the mode does not name a last folder.
    queue.push(state(None, &[("b", "second")]));
    assert_eq!(
        queue.waiting,
        [
            state(Some("b"), &[("a", "first"), ("b", "second")]),
            position("a", 1),
        ]
    );
}

#[test]
fn a_write_counts_until_it_has_ended() {
    let mut queue = Queue::default();
    assert!(queue.is_done());
    queue.push(position("a", 1));
    assert!(queue.has_position("a"));
    assert!(!queue.has_position("b"));

    assert_eq!(queue.start_next(), Some(position("a", 1)));
    assert!(queue.has_position("a"));
    assert!(!queue.is_done());

    // The write being done is not changed any more.
    queue.push(position("a", 2));
    queue.end_current(true);
    assert!(queue.has_position("a"));
    assert_eq!(queue.start_next(), Some(position("a", 2)));
    queue.end_current(true);
    assert!(!queue.has_position("a"));
    assert!(queue.is_done());
}

#[test]
fn a_closed_queue_still_gives_out_what_waits() {
    let mut queue = Queue::default();
    assert!(queue.should_wait());
    queue.push(position("a", 1));
    queue.close();
    assert_eq!(queue.start_next(), Some(position("a", 1)));
    queue.end_current(true);
    assert!(!queue.should_wait());
    assert_eq!(queue.start_next(), None);
}

#[test]
fn only_the_newest_text_of_a_file_waits() {
    let mut queue = Queue::default();
    for write in [
        text("a", Some("1")),
        position("a", 1),
        text("b", Some("1")),
        state(None, &[("a", "first")]),
        text("a", Some("2")),
        text("b", None),
    ] {
        queue.push(write);
    }
    assert_eq!(
        queue.waiting,
        [
            text("a", Some("2")),
            position("a", 1),
            text("b", None),
            state(None, &[("a", "first")]),
        ]
    );
}

#[test]
fn text_can_be_read_until_it_is_written() {
    let mut queue = Queue::default();
    let newest = |queue: &Queue| queue.unwritten_text("a").cloned();
    queue.push(text("a", Some("1")));
    assert_eq!(newest(&queue), Some(Some("1".to_string())));
    queue.start_next();
    assert_eq!(newest(&queue), Some(Some("1".to_string())));
    queue.push(text("a", None));
    assert_eq!(newest(&queue), Some(None));
    queue.end_current(true);
    queue.start_next();
    queue.end_current(false);
    assert_eq!(newest(&queue), Some(None));
    queue.push(text("a", Some("3")));
    assert_eq!(newest(&queue), Some(Some("3".to_string())));
    queue.start_next();
    queue.end_current(true);
    assert_eq!(newest(&queue), None);
}

#[test]
fn a_newer_text_decides_whether_a_file_failed() {
    let mut queue = Queue::default();
    let a = [PathBuf::from("a")];
    queue.push(text("a", Some("1")));
    queue.start_next();
    queue.push(text("a", Some("2")));
    queue.end_current(false);
    assert!(queue.failures().is_empty());

    queue.start_next();
    queue.end_current(false);
    assert_eq!(queue.failures(), a);

    // It stays until the new text is written.
    queue.push(text("a", Some("3")));
    assert_eq!(queue.failures(), a);
    queue.start_next();
    assert_eq!(queue.failures(), a);
    queue.end_current(true);
    assert!(queue.failures().is_empty());
}

#[test]
fn positions_and_states_never_fail() {
    let mut queue = Queue::default();
    queue.push(position("a", 1));
    queue.push(state(Some("a"), &[]));
    while queue.start_next().is_some() {
        queue.end_current(false);
    }
    assert!(queue.failures().is_empty());
}

#[test]
fn class_settings_and_position_wait_side_by_side() {
    let class_settings = |name: &str| Write::ClassSettings {
        key: "a".to_string(),
        root: PathBuf::from("a"),
        settings: ClassSettings {
            disabled: vec![name.to_string()],
            ..Default::default()
        },
    };
    let mut queue = Queue::default();
    for write in [
        position("a", 1),
        class_settings("car"),
        position("a", 2),
        class_settings("bus"),
    ] {
        queue.push(write);
    }
    assert_eq!(queue.waiting, [position("a", 2), class_settings("bus")]);
}

#[test]
fn retry_uses_the_newest_text() {
    let mut queue = Queue::default();
    for write in [text("a", Some("1")), text("b", Some("1"))] {
        queue.push(write);
    }
    while queue.start_next().is_some() {
        queue.end_current(false);
    }
    queue.push(text("b", Some("2")));
    queue.retry();
    assert_eq!(queue.waiting, [text("b", Some("2")), text("a", Some("1"))]);

    // One that is being written may be about to fail, so it is tried again.
    queue.start_next();
    queue.retry();
    assert_eq!(queue.waiting, [text("a", Some("1")), text("b", Some("2"))]);
}

#[test]
fn one_text_can_be_tried_again() {
    let mut queue = Queue::default();
    for write in [text("a", Some("1")), text("b", Some("1"))] {
        queue.push(write);
    }
    while queue.start_next().is_some() {
        queue.end_current(false);
    }
    assert!(!queue.has_text("a"));
    queue.retry_text("a");
    queue.retry_text("c");
    assert_eq!(queue.waiting, [text("a", Some("1"))]);
    assert!(queue.has_text("a"));

    // The newer one is a retry already.
    queue.push(text("a", Some("2")));
    queue.retry_text("a");
    assert_eq!(queue.waiting, [text("a", Some("2"))]);
    queue.start_next();
    assert!(queue.has_text("a"));
}

fn elapsed(key: &str, milliseconds: u64) -> Write {
    Write::Elapsed {
        key: key.to_string(),
        root: PathBuf::from(key),
        milliseconds,
    }
}

#[test]
fn time_waits_next_to_the_rest_of_the_file_and_adds_up() {
    let class_settings = Write::ClassSettings {
        key: "a".to_string(),
        root: PathBuf::from("a"),
        settings: ClassSettings::default(),
    };
    let mut queue = Queue::default();
    for write in [
        elapsed("a", 1),
        position("a", 1),
        class_settings.clone(),
        elapsed("b", 10),
        elapsed("a", 2),
    ] {
        queue.push(write);
    }
    assert_eq!(
        queue.waiting,
        [
            elapsed("a", 3),
            position("a", 1),
            class_settings,
            elapsed("b", 10),
        ]
    );
    assert_eq!(queue.unwritten_elapsed("a"), 3);

    // The write being done is not changed any more.
    assert_eq!(queue.start_next(), Some(elapsed("a", 3)));
    assert!(queue.is_writing_elapsed("a"));
    assert!(!queue.is_writing_elapsed("b"));
    queue.push(elapsed("a", 4));
    assert_eq!(queue.unwritten_elapsed("a"), 4);
    queue.end_current(true);
    assert_eq!(queue.unwritten_elapsed("a"), 4);
    assert_eq!(queue.waiting.back(), Some(&elapsed("a", 4)));

    queue.push(elapsed("a", u64::MAX));
    assert_eq!(queue.unwritten_elapsed("a"), u64::MAX);
}

#[test]
fn time_that_failed_goes_with_the_next() {
    let mut queue = Queue::default();
    queue.push(elapsed("a", 30));
    queue.start_next();
    queue.push(elapsed("a", 5));
    assert!(!queue.end_current(false));
    assert_eq!(queue.unwritten_elapsed("a"), 35);

    assert_eq!(queue.start_next(), Some(elapsed("a", 35)));
    queue.end_current(false);
    assert_eq!(queue.unwritten_elapsed("a"), 35);
    assert!(queue.failures().is_empty());
    assert!(queue.is_done(), "it is not tried again by itself");
    queue.retry();
    assert!(queue.is_done());

    queue.push(elapsed("b", 1));
    assert_eq!(queue.start_next(), Some(elapsed("b", 1)), "another folder");
    queue.end_current(true);
    queue.push(elapsed("a", 7));
    assert_eq!(queue.start_next(), Some(elapsed("a", 42)));
    queue.end_current(true);
    assert_eq!(queue.unwritten_elapsed("a"), 0);
}
