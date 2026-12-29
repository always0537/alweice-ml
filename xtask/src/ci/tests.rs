use std::cell::RefCell;

use super::{Step, run};

#[test]
fn ci_stops_at_the_first_failure() {
    let ran = RefCell::new(Vec::new());
    let steps = [
        Step::new("first", || {
            ran.borrow_mut().push("first");
            Ok(())
        }),
        Step::new("second", || {
            ran.borrow_mut().push("second");
            Err("broken".to_string())
        }),
        Step::new("third", || {
            ran.borrow_mut().push("third");
            Ok(())
        }),
    ];

    let result = run(&steps);

    assert_eq!(result, Err("second failed: broken".to_string()));
    assert_eq!(*ran.borrow(), ["first", "second"]);
}
