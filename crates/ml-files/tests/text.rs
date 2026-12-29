use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use ml_files::{read_text, write_atomic};
use tempfile::tempdir;

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn read_text_tells_missing_from_unreadable() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("class.name");
    fs::write(&file, "car\n卡車\n").unwrap();
    let not_utf8 = folder.path().join("big5.name");
    fs::write(&not_utf8, [0xa5, 0x64, 0xa8, 0xae]).unwrap();

    assert_eq!(read_text(&file).unwrap(), Some("car\n卡車\n".to_string()));
    assert_eq!(read_text(&folder.path().join("missing")).unwrap(), None);
    assert!(read_text(folder.path()).is_err());
    assert_eq!(
        read_text(&not_utf8).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
}

#[test]
fn write_atomic_replaces_the_file() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("1.txt");
    for text in ["a longer first text", "第二次"] {
        write_atomic(&file, text).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
        assert_eq!(names_in(folder.path()), ["1.txt"]);
    }
}

#[test]
fn write_atomic_cleans_up_after_a_failure() {
    let folder = tempdir().unwrap();
    let occupied = folder.path().join("occupied");
    fs::create_dir(&occupied).unwrap();
    fs::write(occupied.join("inside.txt"), "keep").unwrap();

    assert!(write_atomic(&occupied, "new").is_err());
    assert!(write_atomic(&folder.path().join("missing").join("1.txt"), "new").is_err());

    assert_eq!(names_in(folder.path()), ["occupied"]);
    assert_eq!(names_in(&occupied), ["inside.txt"]);
    assert_eq!(
        fs::read_to_string(occupied.join("inside.txt")).unwrap(),
        "keep"
    );
}
