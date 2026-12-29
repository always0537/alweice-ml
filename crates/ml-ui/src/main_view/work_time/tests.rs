use super::*;

/// The user moves the mouse all the time.
fn work(time: &mut WorkTime, now: &mut u64, seconds: u64) {
    for _ in 0..seconds {
        time.touch(Duration::from_secs(*now));
        *now += 1;
        time.tick(Duration::from_secs(*now), true);
    }
}

/// The first tick only starts the clock.
fn started() -> (WorkTime, u64) {
    let mut time = WorkTime::default();
    time.tick(Duration::ZERO, true);
    (time, 0)
}

#[test]
fn the_time_goes_on_from_the_file() {
    let (mut time, mut now) = started();
    work(&mut time, &mut now, 3);
    assert_eq!(time.total(), Duration::from_secs(3));
    time.set_read(100_000);
    assert_eq!(time.total(), Duration::from_secs(103));

    time.start_over();
    assert_eq!(time.total(), Duration::ZERO);
}

#[test]
fn nothing_counts_twice_when_the_file_is_read_late() {
    // The trash opens, or a long time passes.
    let (mut time, mut now) = started();
    work(&mut time, &mut now, 40);
    assert_eq!(time.take_read(), 0);
    assert_eq!(time.take_due(), 0);
    time.set_read(100_000);
    assert_eq!(time.total(), Duration::from_secs(140));
    assert_eq!(time.take_due(), 40_000);
    assert_eq!(time.take_all(), 0);
    assert_eq!(time.total(), Duration::from_secs(140));

    // The window should close, but stays. The file is read after the save.
    let (mut time, mut now) = started();
    work(&mut time, &mut now, 3);
    assert_eq!(time.take_all(), 3_000);
    work(&mut time, &mut now, 1);
    time.set_read(103_000);
    assert_eq!(time.total(), Duration::from_secs(104));
    assert_eq!(time.take_all(), 1_000);
}

#[test]
fn only_whole_milliseconds_are_saved() {
    let mut time = WorkTime::default();
    time.set_read(0);
    time.touch(Duration::ZERO);
    time.tick(Duration::ZERO, true);
    time.tick(Duration::from_micros(1_600), true);
    assert_eq!(time.take_all(), 1);
    time.tick(Duration::from_micros(3_200), true);
    assert_eq!(time.take_all(), 2);
    assert_eq!(time.total(), Duration::from_micros(3_200));
}

#[test]
fn the_time_is_due_after_half_a_minute() {
    let (mut time, mut now) = started();
    time.set_read(0);
    work(&mut time, &mut now, 29);
    assert_eq!(time.take_due(), 0);
    work(&mut time, &mut now, 1);
    assert_eq!(time.take_due(), 30_000);
    assert_eq!(time.take_due(), 0);
}

#[test]
fn a_time_that_does_not_count_is_not_made_up_for() {
    let (mut time, mut now) = started();
    time.touch(Duration::ZERO);
    time.tick(Duration::from_secs(1), false);
    time.tick(Duration::from_secs(2), false);
    now += 2;
    work(&mut time, &mut now, 1);
    assert_eq!(time.total(), Duration::from_secs(1));
}
