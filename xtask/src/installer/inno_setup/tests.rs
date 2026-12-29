use super::*;

/// The SHA-256 of `right`.
const RIGHT: &str = "27042f4e6eca7d0b2a7ee4026df2ecfa51d3339e6d122aa099118ecd8563bad9";

fn write(content: &'static str) -> impl Fn(&Path) -> Result<(), String> {
    move |file| fs::write(file, content).map_err(|error| error.to_string())
}

fn no_download(_: &Path) -> Result<(), String> {
    panic!("nothing to download");
}

#[test]
fn a_download_with_another_hash_is_deleted_and_not_unpacked() {
    let folder = tempfile::tempdir().unwrap();
    let error = prepare(folder.path(), RIGHT, write("wrong")).unwrap_err();
    assert!(error.contains(RIGHT), "{error}");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_checked_download_is_used_again() {
    let folder = tempfile::tempdir().unwrap();
    let archive = checked_archive(folder.path(), RIGHT, write("right")).unwrap();
    assert_eq!(
        checked_archive(folder.path(), RIGHT, no_download),
        Ok(archive)
    );
}

#[test]
fn a_changed_download_is_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let archive = checked_archive(folder.path(), RIGHT, write("right")).unwrap();
    fs::write(&archive, "wrong").unwrap();

    checked_archive(folder.path(), RIGHT, write("right")).unwrap();
    assert_eq!(fs::read_to_string(&archive).unwrap(), "right");
}
