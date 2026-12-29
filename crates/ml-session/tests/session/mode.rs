use std::thread;

use ml_session::Fit;

use crate::common::{FIRST, FIRST_FILE, SECOND, modes};

#[test]
fn modes_can_be_used_on_another_thread() {
    let modes = modes();
    let seen = thread::spawn(move || {
        modes
            .iter()
            .map(|mode| (mode.id(), mode.fit(&|_| None), mode.label_fits("second 1")))
            .collect::<Vec<_>>()
    })
    .join()
    .unwrap();
    assert_eq!(
        seen,
        [
            (FIRST, Fit::Missing(format!("no {FIRST_FILE}")), false),
            (SECOND, Fit::Fits("always".to_string()), true),
        ]
    );
}
