use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

const IN_FILE: u64 = 1000;

fn elapsed(milliseconds: u64) -> Write {
    Write::Elapsed {
        key: "a".to_string(),
        root: PathBuf::from("a"),
        milliseconds,
    }
}

/// What the writing thread does. No such thread runs in these tests, so they say
/// when each part happens.
struct Fake {
    shared: Shared,
    file: AtomicU64,
}

impl Fake {
    /// 5 ms wait to be written.
    fn new() -> Self {
        let shared = Shared::default();
        shared.push(elapsed(5));
        Self {
            shared,
            file: AtomicU64::new(IN_FILE),
        }
    }

    fn start(&self) -> u64 {
        match self.shared.lock().start_next() {
            Some(Write::Elapsed { milliseconds, .. }) => milliseconds,
            other => panic!("{other:?}"),
        }
    }

    fn end(&self, milliseconds: u64, written: bool) {
        if written {
            self.file.fetch_add(milliseconds, Ordering::SeqCst);
        }
        self.shared.lock().end_current(written);
        self.shared.changed.notify_all();
    }

    /// Reads the time, and calls `meanwhile` just after the file was read for the
    /// first time. Returns how often the file was read too.
    fn read(&self, meanwhile: impl Fn()) -> (u64, usize) {
        let reads = Cell::new(0);
        let total = self.shared.read_elapsed("a", || {
            let in_file = self.file.load(Ordering::SeqCst);
            reads.set(reads.get() + 1);
            if reads.get() == 1 {
                meanwhile();
            }
            Ok(in_file)
        });
        (total.unwrap(), reads.get())
    }
}

#[test]
fn time_that_waits_is_added_to_the_file() {
    assert_eq!(Fake::new().read(|| ()), (IN_FILE + 5, 1));
}

#[test]
fn time_written_during_the_read_is_read_again() {
    let fake = Fake::new();
    let result = fake.read(|| {
        let milliseconds = fake.start();
        fake.end(milliseconds, true);
    });
    assert_eq!(result, (IN_FILE + 5, 2));
}

#[test]
fn a_write_that_began_during_the_read_is_waited_for() {
    let fake = Fake::new();
    thread::scope(|scope| {
        let result = fake.read(|| {
            let milliseconds = fake.start();
            scope.spawn({
                let fake = &fake;
                move || fake.end(milliseconds, true)
            });
        });
        assert_eq!(result, (IN_FILE + 5, 2));
    });
}

#[test]
fn time_that_failed_during_the_read_counts() {
    let fake = Fake::new();
    let result = fake.read(|| {
        let milliseconds = fake.start();
        fake.end(milliseconds, false);
    });
    assert_eq!(result, (IN_FILE + 5, 2));
}

#[test]
fn time_added_during_the_read_counts() {
    let fake = Fake::new();
    let result = fake.read(|| fake.shared.push(elapsed(7)));
    assert_eq!(result, (IN_FILE + 12, 1));

    let fake = Fake::new();
    let result = fake.read(|| {
        let milliseconds = fake.start();
        fake.shared.push(elapsed(7));
        fake.end(milliseconds, true);
    });
    assert_eq!(result, (IN_FILE + 12, 2));
}

#[test]
fn an_error_counts_only_when_nothing_was_written_meanwhile() {
    let fake = Fake::new();
    let reads = Cell::new(0);
    let total = fake.shared.read_elapsed("a", || {
        reads.set(reads.get() + 1);
        if reads.get() == 1 {
            let milliseconds = fake.start();
            fake.end(milliseconds, true);
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(fake.file.load(Ordering::SeqCst))
    });
    assert_eq!(total.unwrap(), IN_FILE + 5);

    let failed = || Err(io::ErrorKind::PermissionDenied.into());
    assert!(fake.shared.read_elapsed("a", failed).is_err());
}
