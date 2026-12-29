use std::env;
use std::fs;

use super::*;

#[track_caller]
fn assert_fails_early(exe: &Path, version: &str, reason: &str) {
    let target = tempfile::tempdir().unwrap();
    let root = workspace_root().unwrap();
    let error = build(&root, target.path(), exe, version, None).unwrap_err();
    assert!(error.contains(reason), "{error}");
    assert_eq!(fs::read_dir(target.path()).unwrap().count(), 0);
}

#[test]
fn a_wrong_version_fails_before_the_download() {
    let exe = env::current_exe().unwrap();
    for version in ["1.2", "1.2.3-beta", "v1.2.3"] {
        assert_fails_early(&exe, version, "X.Y.Z");
    }
}

#[test]
fn a_missing_program_fails_before_the_download() {
    let folder = tempfile::tempdir().unwrap();
    assert_fails_early(&folder.path().join("none.exe"), "1.2.3", "none.exe");
}
