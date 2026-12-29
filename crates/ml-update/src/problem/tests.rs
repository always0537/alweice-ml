use std::io;

use super::Problem;

const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_HANDLE_DISK_FULL: i32 = 39;
const ERROR_DISK_FULL: i32 = 112;

#[test]
fn a_full_disk_has_its_own_problem() {
    for code in [ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL] {
        let problem = Problem::file(&io::Error::from_raw_os_error(code));
        assert_eq!(problem, Problem::NoSpace, "code {code}");
    }

    let other = Problem::file(&io::Error::from_raw_os_error(ERROR_ACCESS_DENIED));
    assert!(
        matches!(&other, Problem::Io(reason) if !reason.is_empty()),
        "{other:?}"
    );
}
