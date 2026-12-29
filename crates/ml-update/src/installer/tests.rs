use std::fs;
use std::path::Path;

use tempfile::tempdir;

use super::{Installer, command};
use crate::Problem;

#[test]
fn a_file_with_another_hash_is_not_started() {
    let folder = tempdir().unwrap();
    let path = folder.path().join("setup.exe");
    // Starting this would fail as `Io`, so `Invalid` means it was not tried.
    fs::write(&path, "not a program").unwrap();
    let installer = Installer::hold(path, [0; 32]).unwrap();

    assert_eq!(installer.start(), Err(Problem::Invalid));
}

#[test]
fn the_installer_runs_without_questions() {
    let command = command(Path::new("setup.exe"));

    assert_eq!(command.get_program(), "setup.exe");
    assert!(
        command
            .get_args()
            .eq(["/SILENT", "/SP-", "/NORESTART", "/NOCANCEL", "/RELAUNCH=1"])
    );
}
