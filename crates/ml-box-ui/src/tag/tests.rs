use super::*;

fn label(class: u32) -> LabelBox {
    LabelBox {
        class,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        extra: None,
    }
}

#[test]
fn a_tag_shows_the_name_or_the_number() {
    let names = ["car".to_string(), "bus".to_string()];
    for (class, expected) in [
        (0, Some("car")),
        (1, Some("bus")),
        (7, Some("7")),
        (u32::MAX, Some("4294967295")),
        (REDACT, None),
    ] {
        assert_eq!(tag_text(&label(class), &names).as_deref(), expected);
    }
}

#[test]
fn a_tag_is_as_wide_as_its_text() {
    let rect = Rect {
        left: 100.0,
        top: 50.0,
        right: 300.0,
        bottom: 200.0,
    };
    for (text, width) in [
        ("7", 28.0),
        ("car", 28.0),
        ("truck", 40.5),
        ("機車", 28.0),
        // Two UTF-16 units each.
        ("😀😀😀", 47.0),
    ] {
        let expected = Rect {
            left: 101.0,
            top: 51.0,
            right: 101.0 + width,
            bottom: 67.0,
        };
        assert_eq!(tag_area(rect, text), expected, "{text}");
    }
}
