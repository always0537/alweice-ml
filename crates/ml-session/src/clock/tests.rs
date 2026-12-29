use super::*;

fn seconds(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

enum Call {
    Touch(f64),
    /// The time, and what it returns.
    Tick(f64, f64),
}

use Call::{Tick, Touch};

fn check(name: &str, clock: &mut Clock, calls: &[Call]) {
    for call in calls {
        match call {
            Touch(now) => clock.touch(seconds(*now)),
            Tick(now, expected) => {
                assert_eq!(
                    clock.tick(seconds(*now)),
                    seconds(*expected),
                    "{name}: {now}"
                );
            }
        }
    }
}

#[test]
fn only_time_after_a_touch_counts() {
    for (name, calls) in [
        ("no touch", &[Tick(1.0, 0.0), Tick(2.0, 0.0)][..]),
        (
            "a touch between two ticks",
            &[Tick(1.0, 0.0), Touch(1.5), Tick(2.0, 1.0), Tick(3.0, 1.0)],
        ),
        (
            "a pause is not made up for",
            &[Touch(1.0), Tick(1.0, 0.0), Touch(100.0), Tick(100.0, 2.0)],
        ),
        (
            "the time goes back",
            &[Touch(5.0), Tick(5.0, 0.0), Tick(4.0, 0.0), Tick(5.0, 1.0)],
        ),
    ] {
        check(name, &mut Clock::new(), calls);
    }
}

#[test]
fn counting_stops_ten_seconds_after_the_last_touch() {
    let mut clock = Clock::new();
    check("start", &mut clock, &[Touch(1.0), Tick(1.0, 0.0)]);
    for now in 2..=10 {
        check("working", &mut clock, &[Tick(f64::from(now), 1.0)]);
    }
    check("pause", &mut clock, &[Tick(11.0, 0.0), Tick(12.0, 0.0)]);
    check(
        "working again",
        &mut clock,
        &[Touch(20.0), Tick(20.5, 2.0), Tick(21.0, 0.5)],
    );
}
