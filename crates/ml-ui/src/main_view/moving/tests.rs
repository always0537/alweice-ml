use super::*;

#[test]
fn only_numbers_of_images_count() {
    for (text, expected) in [
        ("1", Some(0)),
        (" 3 ", Some(2)),
        ("0", None),
        ("4", None),
        ("+", None),
        ("-1", None),
        ("1.5", None),
        ("99999999999999999999999", None),
        ("", None),
        (" ", None),
        ("abc", None),
    ] {
        assert_eq!(image_index(text, 3), expected, "{text:?}");
    }
}
