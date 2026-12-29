use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use ml_files::{Deleted, MoveProblem, Restored, delete_image, restore_image};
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

fn restore(root: &Path, image: &str) -> Result<Restored, MoveProblem> {
    let deleted_root = root.join(".deleted");
    restore_image(&deleted_root, &deleted_root.join(image))
}

fn restored(image: PathBuf, kept_label: bool) -> Result<Restored, MoveProblem> {
    Ok(Restored { image, kept_label })
}

fn expect_no_restore(root: &Path, image: &str, problem: MoveProblem) {
    let before = files(root);
    assert_eq!(restore(root, image), Err(problem));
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

#[test]
fn restoring_undoes_deleting() {
    // Each entry is what is in `.deleted` before, and what is deleted.
    for (in_deleted, deleted) in [
        (&[][..], &[r"sub\deep\a.jpg", r"sub\deep\a.txt"][..]),
        (&[], &[r"sub\b.PNG"]),
        (&[r".deleted\a.jpg", r".deleted\a.txt"], &["A.JPG", "A.txt"]),
        (
            &[r".deleted\a.jpg", r".deleted\a.deleted-2.txt"],
            &["A.JPG", "A.txt"],
        ),
        (&[], &["a.deleted-2.jpg", "a.deleted-2.txt"]),
        (&[], &[".deleted-2.jpg", ".deleted-2.txt"]),
    ] {
        let folder = tempdir().unwrap();
        let root = folder.path();
        add(root, in_deleted);
        add(root, deleted);
        let before = files(root);
        let image = root.join(deleted[0]);

        let moved = delete_image(root, &image).unwrap().image;
        assert_eq!(files(root).len(), before.len());
        assert!(!image.exists());
        assert_eq!(
            restore_image(&root.join(".deleted"), &moved),
            restored(image, false)
        );
        assert_eq!(files(root), before);
    }
}

#[test]
fn a_read_only_image_is_restored() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.jpg"]);
    set_read_only(&root.join("a.jpg"), true);
    delete(root, "a.jpg");
    let result = restore(root, "a.jpg");
    set_read_only(&root.join("a.jpg"), false);
    assert_eq!(result, restored(root.join("a.jpg"), false));
}

#[test]
fn a_renamed_image_can_come_back_after_the_name_is_free() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.jpg", "a.txt"]);
    delete(root, "a.jpg");
    add(root, &["a.jpg", "a.txt"]);
    delete(root, "a.jpg");
    assert_eq!(restore(root, "a.jpg"), restored(root.join("a.jpg"), false));
    expect_no_restore(
        root,
        "a.deleted-2.jpg",
        MoveProblem::Exists(root.join("a.jpg")),
    );

    for file in ["a.jpg", "a.txt"] {
        fs::rename(root.join(file), root.join(format!("moved {file}"))).unwrap();
    }
    assert_eq!(
        restore(root, "a.deleted-2.jpg"),
        restored(root.join("a.jpg"), false)
    );
    expect_files(
        root,
        &[
            ("a.jpg", "a.jpg"),
            ("a.txt", "a.txt"),
            ("moved a.jpg", "a.jpg"),
            ("moved a.txt", "a.txt"),
        ],
    );
}

#[test]
fn the_folder_is_created_again() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &[r"sub\deep\a.jpg", r"sub\deep\a.txt"]);
    let before = files(root);
    delete(root, r"sub\deep\a.jpg");
    fs::remove_dir_all(root.join("sub")).unwrap();

    assert_eq!(
        restore(root, r"sub\deep\a.jpg"),
        restored(root.join(r"sub\deep\a.jpg"), false)
    );
    assert_eq!(files(root), before);
}

#[test]
fn an_existing_image_is_not_replaced() {
    for existing in ["a.jpg", "A.JPG"] {
        let folder = tempdir().unwrap();
        let root = folder.path();
        add(root, &[existing, r".deleted\a.jpg", r".deleted\a.txt"]);
        expect_no_restore(root, "a.jpg", MoveProblem::Exists(root.join("a.jpg")));
    }
}

#[test]
fn a_label_in_use_is_kept() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["A.png", "a.txt"]);
    add(
        root,
        &[r".deleted\a.deleted-2.jpg", r".deleted\a.deleted-2.txt"],
    );
    assert_eq!(
        restore(root, "a.deleted-2.jpg"),
        restored(root.join("a.jpg"), true)
    );
    expect_files(
        root,
        &[
            ("A.png", "A.png"),
            ("a.txt", "a.txt"),
            ("a.jpg", r".deleted\a.deleted-2.jpg"),
            (r".deleted\a.deleted-2.txt", r".deleted\a.deleted-2.txt"),
        ],
    );
}

#[test]
fn a_label_without_an_image_is_not_replaced() {
    for in_deleted in [
        &[r".deleted\a.jpg", r".deleted\a.txt"][..],
        &[r".deleted\a.jpg"][..],
    ] {
        let folder = tempdir().unwrap();
        let root = folder.path();
        add(root, &["a.txt"]);
        add(root, in_deleted);
        expect_no_restore(root, "a.jpg", MoveProblem::Exists(root.join("a.txt")));
    }
}

#[test]
fn a_label_is_not_given_to_another_image() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(root, &["a.png", r".deleted\a.jpg", r".deleted\a.txt"]);
    expect_no_restore(root, "a.jpg", MoveProblem::Exists(root.join("a.png")));

    fs::remove_file(root.join(r".deleted\a.txt")).unwrap();
    assert_eq!(restore(root, "a.jpg"), restored(root.join("a.jpg"), false));
    expect_files(root, &[("a.png", "a.png"), ("a.jpg", r".deleted\a.jpg")]);
}

#[test]
fn a_shared_label_in_deleted_is_copied() {
    let folder = tempdir().unwrap();
    let root = folder.path();
    add(
        root,
        &[r".deleted\a.jpg", r".deleted\a.png", r".deleted\a.txt"],
    );

    assert_eq!(restore(root, "a.jpg"), restored(root.join("a.jpg"), false));
    let mut expected = vec![
        ("a.jpg", r".deleted\a.jpg"),
        ("a.txt", r".deleted\a.txt"),
        (r".deleted\a.txt", r".deleted\a.txt"),
        (r".deleted\a.png", r".deleted\a.png"),
    ];
    expect_files(root, &expected);

    assert_eq!(restore(root, "a.png"), restored(root.join("a.png"), true));
    expected[3].0 = "a.png";
    expect_files(root, &expected);
}

#[test]
fn nothing_is_restored_when_a_file_is_locked() {
    for others in [
        &[r".deleted\a.txt"][..],
        &[r".deleted\a.txt", r".deleted\a.png"][..],
    ] {
        let folder = tempdir().unwrap();
        let root = folder.path();
        let deleted_root = root.join(".deleted");
        add(root, &[r".deleted\a.jpg"]);
        add(root, others);
        let _lock = lock(&deleted_root.join("a.jpg"));
        expect_no_restore(
            root,
            "a.jpg",
            MoveProblem::Failed(deleted_root.join("a.jpg")),
        );
    }

    let folder = tempdir().unwrap();
    let root = folder.path();
    let deleted_root = root.join(".deleted");
    add(root, &["outside.jpg", r".deleted\a.jpg", r".deleted\a.txt"]);
    let _lock = lock(&deleted_root.join("a.txt"));
    expect_no_restore(
        root,
        "a.jpg",
        MoveProblem::Failed(deleted_root.join("a.txt")),
    );

    for image in ["gone.jpg", r"..\outside.jpg"] {
        expect_no_restore(root, image, MoveProblem::Failed(deleted_root.join(image)));
    }
}
