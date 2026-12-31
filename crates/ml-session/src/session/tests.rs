use super::*;

#[test]
fn the_name_of_the_folder_tells_that_its_images_are_deleted() {
    for (root, expected) in [
        (r"D:\a\.deleted", true),
        (r"D:\a\.Deleted", true),
        (r"D:\a\deleted", false),
        (r"D:\.deleted\a", false),
    ] {
        assert_eq!(is_deleted_folder(Path::new(root)), expected, "{root}");
    }
}
