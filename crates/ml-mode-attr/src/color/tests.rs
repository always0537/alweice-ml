use super::*;

const RED: Rgba = [255, 0, 0, 255];

#[test]
fn numbers_and_css_colors_are_known() {
    for (text, color) in [
        ("255,0,0", RED),
        ("300,0,99999999999999999999", [255, 0, 255, 255]),
        ("#FF0000", RED),
        ("#F00", RED),
        ("RED", RED),
        ("DARKBLUE", [0, 0, 139, 255]),
        ("#FF000080", [255, 0, 0, 128]),
        ("TRANSPARENT", [0, 0, 0, 0]),
    ] {
        assert_eq!(parse_color(text), Some(color), "{text}");
    }
}

#[test]
fn other_text_is_no_color() {
    for text in [
        "1,2",
        "1,2,3,4",
        "-1,2,3",
        "1.5,2,3",
        "1,,3",
        "DARK-BLUE",
        "OTHER",
        "UNKNOWN",
        "ADD",
        "FF0000",
        "#12345",
        "車",
    ] {
        assert_eq!(parse_color(text), None, "{text}");
    }
}
