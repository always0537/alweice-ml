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
    queue.end_current();
    assert!(queue.has_position("a"));
    assert_eq!(queue.start_next(), Some(position("a", 2)));
    queue.end_current();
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
    queue.end_current();
    assert!(!queue.should_wait());
    assert_eq!(queue.start_next(), None);
}
