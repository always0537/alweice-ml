use super::*;

#[test]
fn label_path_replaces_only_the_last_extension() {
    assert_eq!(label_path(Path::new(r"a\b.c.JPG")), Path::new(r"a\b.c.txt"));
}
