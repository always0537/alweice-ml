use super::*;

#[test]
fn folder_key_is_the_same_for_every_spelling() {
    for folder in [r"F:\A\", "f:/a", r"F:\a"] {
        assert_eq!(folder_key(Path::new(folder)), r"f:\a", "{folder}");
    }
}
