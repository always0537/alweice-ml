use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use ml_files::{Deleted, MoveProblem, delete_image};
use tempfile::tempdir;

/// Creates the files and their folders. The content of each file is its path,
/// so a file that was replaced shows.
fn add(root: &Path, files: &[&str]) {
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
}

/// Every file with its content.
fn files(root: &Path) -> BTreeMap<String, String> {
    fn collect(root: &Path, folder: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(root, &path, found);
            } else {
                let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                found.insert(name.to_string(), fs::read_to_string(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    collect(root, root, &mut found);
    found
}

/// Each entry is where a file is and what is in it.
fn expect_files(root: &Path, expected: &[(&str, &str)]) {
    let expected = expected
        .iter()
        .map(|(file, content)| (file.to_string(), content.to_string()))
        .collect();
    assert_eq!(files(root), expected);
}

/// The file can be read and copied, but not moved, until this is dropped.
fn lock(path: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .unwrap()
}

fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(read_only);
    fs::set_permissions(path, permissions).unwrap();
}

fn delete(root: &Path, image: &str) -> PathBuf {
    delete_image(root, &root.join(image)).unwrap().image
}

fn expect_no_delete(root: &Path, image: &str, problem: MoveProblem) {
    let before = files(root);
    assert_eq!(delete_image(root, &root.join(image)), Err(problem));
    assert_eq!(files(root), before);
}

#[test]
fn an_image_moves_with_its_label() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(
        root,
        &[
            r"sub\deep\a.jpg",
            r"sub\deep\a.txt",
            r"sub\b.PNG",
            "車 1.jpg",
        ],
    );
    set_read_only(&root.join("車 1.jpg"), true);

    for image in [r"sub\deep\a.jpg", r"sub\b.PNG", "車 1.jpg"] {
        assert_eq!(
            delete_image(root, &root.join(image)),
            Ok(Deleted {
                image: root.join(".deleted").join(image)
            })
        );
    }
    set_read_only(&root.join(r".deleted\車 1.jpg"), false);

    expect_files(
        root,
        &[
            (r".deleted\sub\deep\a.jpg", r"sub\deep\a.jpg"),
            (r".deleted\sub\deep\a.txt", r"sub\deep\a.txt"),
            (r".deleted\sub\b.PNG", r"sub\b.PNG"),
            (r".deleted\車 1.jpg", "車 1.jpg"),
        ],
    );
}

#[test]
fn a_taken_name_gets_a_number() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &[r".deleted\a.jpg", r".deleted\a.txt"]);
    for number in [2, 3] {
        add(root, &["A.JPG", "A.txt"]);
        assert_eq!(
            delete(root, "A.JPG"),
            root.join(format!(r".deleted\A.deleted-{number}.JPG"))
        );
    }
    expect_files(
        root,
        &[
            (r".deleted\a.jpg", r".deleted\a.jpg"),
            (r".deleted\a.txt", r".deleted\a.txt"),
            (r".deleted\A.deleted-2.JPG", "A.JPG"),
            (r".deleted\A.deleted-2.txt", "A.txt"),
            (r".deleted\A.deleted-3.JPG", "A.JPG"),
            (r".deleted\A.deleted-3.txt", "A.txt"),
        ],
    );
}

#[test]
fn any_file_with_the_same_stem_takes_the_name() {
    for (in_deleted, moved) in [
        ("a.png", &["a.jpg", "a.txt"][..]),
        ("A.TXT", &["a.jpg"][..]),
    ] {
        let folder = tempdir().unwrap();
        let root = folder.path();
        let in_deleted = format!(r".deleted\{in_deleted}");
        add(root, &[&in_deleted]);
        add(root, moved);
        assert_eq!(
            delete(root, "a.jpg"),
            root.join(r".deleted\a.deleted-2.jpg")
        );

        let mut expected = vec![
            (in_deleted.as_str(), in_deleted.as_str()),
            (r".deleted\a.deleted-2.jpg", "a.jpg"),
        ];
        if moved.contains(&"a.txt") {
            expected.push((r".deleted\a.deleted-2.txt", "a.txt"));
        }
        expect_files(root, &expected);
    }
}

#[test]
fn a_number_in_use_is_passed_over() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(
        root,
        &["a.jpg", r".deleted\A.txt", r".deleted\a.Deleted-2.png"],
    );
    assert_eq!(
        delete(root, "a.jpg"),
        root.join(r".deleted\a.deleted-3.jpg")
    );
}

#[test]
fn other_files_do_not_take_the_name() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.jpg", r".deleted\a.zip", r".deleted\a.b.jpg"]);
    assert_eq!(delete(root, "a.jpg"), root.join(r".deleted\a.jpg"));
}

#[test]
fn a_name_that_looks_renamed_gets_another_layer() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    let not_renamed = [".deleted-2.jpg", "a.deleted-.jpg", "a.deleted-2x.jpg"];
    add(root, &["a.deleted-2.jpg", "a.deleted-2.txt"]);
    add(root, &not_renamed);
    assert_eq!(
        delete(root, "a.deleted-2.jpg"),
        root.join(r".deleted\a.deleted-2.deleted-2.jpg")
    );
    for image in not_renamed {
        assert_eq!(delete(root, image), root.join(".deleted").join(image));
    }
    expect_files(
        root,
        &[
            (r".deleted\a.deleted-2.deleted-2.jpg", "a.deleted-2.jpg"),
            (r".deleted\a.deleted-2.deleted-2.txt", "a.deleted-2.txt"),
            (r".deleted\.deleted-2.jpg", ".deleted-2.jpg"),
            (r".deleted\a.deleted-.jpg", "a.deleted-.jpg"),
            (r".deleted\a.deleted-2x.jpg", "a.deleted-2x.jpg"),
        ],
    );
}

#[test]
fn a_shared_label_is_copied() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.jpg", "A.png", "a.txt"]);

    delete(root, "a.jpg");
    expect_files(
        root,
        &[
            ("A.png", "A.png"),
            ("a.txt", "a.txt"),
            (r".deleted\a.jpg", "a.jpg"),
            (r".deleted\a.txt", "a.txt"),
        ],
    );

    delete(root, "A.png");
    expect_files(
        root,
        &[
            (r".deleted\a.jpg", "a.jpg"),
            (r".deleted\a.txt", "a.txt"),
            (r".deleted\A.deleted-2.png", "A.png"),
            (r".deleted\A.deleted-2.txt", "a.txt"),
        ],
    );
}

#[test]
fn an_image_does_not_share_its_label_with_itself() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.jpg", "a.txt"]);
    delete(root, "A.JPG");
    assert!(!root.join("a.txt").exists());
}

#[test]
fn nothing_moves_when_the_image_is_locked() {
    for others in [&["a.txt"][..], &["a.txt", "a.png"][..]] {
        let folder = tempdir().unwrap();
        let root = folder.path();
        add(root, &["a.jpg"]);
        add(root, others);
        let _lock = lock(&root.join("a.jpg"));
        expect_no_delete(root, "a.jpg", MoveProblem::Failed(root.join("a.jpg")));
    }
}

#[test]
fn nothing_moves_when_the_label_is_locked() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.jpg", "a.txt"]);
    let _lock = lock(&root.join("a.txt"));
    expect_no_delete(root, "a.jpg", MoveProblem::Failed(root.join("a.txt")));
}

#[test]
fn an_image_that_cannot_move_is_reported() {
    let folder = tempdir().unwrap();
    let root = &folder.path().join("root");
    add(root, &["a.jpg", "a.txt", ".deleted", "gone.txt"]);
    add(folder.path(), &["outside.jpg", "outside.txt"]);
    let outside = files(folder.path());

    expect_no_delete(root, "a.jpg", MoveProblem::Failed(root.join("a.jpg")));
    fs::remove_file(root.join(".deleted")).unwrap();
    for image in [
        folder.path().join("outside.jpg"),
        root.join(r"..\outside.jpg"),
        root.join("gone.jpg"),
    ] {
        assert_eq!(
            delete_image(root, &image),
            Err(MoveProblem::Failed(image.clone()))
        );
    }

    let mut expected = outside;
    expected.remove(r"root\.deleted");
    assert_eq!(files(folder.path()), expected);
}
