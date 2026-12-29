use super::*;

#[test]
fn a_name_without_the_extension_gets_it() {
    for (chosen, expected) in [
        ("a.zip", "a.zip"),
        ("a.ZIP", "a.ZIP"),
        ("a", "a.zip"),
        ("2026.12", "2026.12.zip"),
        ("a.zip.bak", "a.zip.bak.zip"),
        ("車輛", "車輛.zip"),
    ] {
        let folder = Path::new(r"D:\My.zip files");
        assert_eq!(
            with_extension(&folder.join(chosen)),
            folder.join(expected),
            "{chosen}"
        );
    }
}

#[test]
fn the_zip_is_named_after_the_folder() {
    for (root, expected) in [
        (r"D:\Data\plates", "plates.zip"),
        (r"D:\Data\2026.12", "2026.12.zip"),
        (r"D:\", "package.zip"),
    ] {
        assert_eq!(suggested_name(Path::new(root)), expected, "{root}");
    }
}

#[test]
fn only_files_for_the_zip_stop_the_packing() {
    let root = Path::new(r"D:\Data\Plates");
    for (file, expected) in [
        (r"D:\Data\Plates\001.txt", true),
        (r"d:\data\plates\cam1\001.txt", true),
        (r"D:\Data\Plates\cam1\.labeler.conf", true),
        (r"D:\Data\Plates\.labeler.conf", false),
        (r"d:\data\plates\.Labeler.conf", false),
        (r"D:\Data\Plates 2\001.txt", false),
        (r"D:\Data\001.txt", false),
    ] {
        let unsaved = unsaved_in(vec![file.into()], root);
        assert_eq!(!unsaved.is_empty(), expected, "{file}");
    }
}
