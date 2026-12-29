use super::*;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn class_names_are_trimmed_and_keep_their_order() {
    let text = "\u{feff}truck\r\n  car \r\n\r\n   \r\n\tsports car\nbus";
    assert_eq!(
        parse_class_names(text),
        names(&["truck", "car", "sports car", "bus"])
    );
}

#[test]
fn text_without_names_gives_no_classes() {
    for text in ["", "\u{feff}", "\r\n  \n"] {
        assert_eq!(parse_class_names(text), names(&[]), "{text:?}");
    }
}

#[test]
fn single_character_classes_are_letters_and_digits() {
    for with in [&["car", "A"][..], &["7"], &["z"]] {
        assert!(has_single_character_class(&names(with)), "{with:?}");
    }
    for without in [&["car"][..], &["-"], &["車"], &[]] {
        assert!(!has_single_character_class(&names(without)), "{without:?}");
    }
}

#[test]
fn plates_are_read_in_upper_case() {
    let text =
        "\u{feff}single text GENDER Male Female\r\n\r\nMultiple COLOR top red Dark-blue green\n";
    assert_eq!(
        parse_plates(text),
        Ok(vec![
            Plate {
                name: "GENDER".to_string(),
                multiple: false,
                color: false,
                items: names(&["MALE", "FEMALE"]),
            },
            Plate {
                name: "TOP".to_string(),
                multiple: true,
                color: true,
                items: names(&["RED", "DARK-BLUE", "GREEN"]),
            },
        ])
    );
}

#[test]
fn plate_errors_name_the_line_in_the_file() {
    for (text, line, reason) in [
        (
            "single text GENDER Male\n\nsingle text AGE",
            3,
            "expected at least 4 fields, found 3",
        ),
        (
            "\u{feff}\r\nboth text AGE Old",
            2,
            "expected `single` or `multiple`, found `both`",
        ),
        (
            "single image AGE Old",
            1,
            "expected `text` or `color`, found `image`",
        ),
        ("\n  \n\n", 1, "no plate is defined"),
        ("", 1, "no plate is defined"),
    ] {
        let expected = PlateError {
            line,
            reason: reason.to_string(),
        };
        assert_eq!(parse_plates(text), Err(expected), "{text:?}");
    }
}

#[test]
fn yolo_boxes_are_recognized() {
    for text in [
        "0 0.5 0.5 0.1 0.1",
        "12 0 1 0.25 1.0\n",
        "\u{feff}\r\n  \r\n0 0.5 0.5 0.1 0.1\r\n",
        "0 0.5 0.5 0.1 0.1 2026-01-02 03:04:05",
    ] {
        assert!(is_yolo(text), "{text:?}");
    }
}

#[test]
fn other_text_is_not_a_yolo_box() {
    for text in [
        "0 0.5 0.5 0.1",
        "-1 0.5 0.5 0.1 0.1",
        "1.5 0.5 0.5 0.1 0.1",
        "0 1.2 0.5 0.1 0.1",
        "0 0.5 -0.1 0.1 0.1",
        "0 0.5 NaN 0.1 0.1",
        "0 0.5 0.5 inf 0.1",
        "0 0.5 0.5 0.1 wide",
        "a red car on the road",
        "",
    ] {
        assert!(!is_yolo(text), "{text:?}");
    }
}

#[test]
fn bit_strings_are_only_zeros_and_ones() {
    for text in ["0101", "01 01\r\n", "\u{feff}01"] {
        assert!(is_bit_string(text), "{text:?}");
    }
    for text in ["0 1 1 1 1", "012", "", " \r\n\t"] {
        assert!(!is_bit_string(text), "{text:?}");
    }
}

/// The class list before and after adding `truck`.
const WITH_TRUCK: &[(&str, &str)] = &[
    ("", "truck"),
    ("\u{feff}", "\u{feff}truck"),
    ("car", "car\ntruck"),
    ("car\n", "car\ntruck"),
    ("car\r\nbus", "car\r\nbus\r\ntruck"),
    ("car\r\nbus\r\n", "car\r\nbus\r\ntruck"),
    ("\u{feff} car \n\nbus", "\u{feff} car \n\nbus\ntruck"),
];

#[test]
fn a_new_class_goes_last() {
    for (text, expected) in WITH_TRUCK {
        assert_eq!(append_class_name(text, "truck"), *expected, "{text:?}");
    }
}

#[test]
fn the_other_classes_keep_their_numbers() {
    for (text, _) in WITH_TRUCK {
        let mut expected = parse_class_names(text);
        expected.push("truck".to_string());
        let after = append_class_name(text, "truck");
        assert_eq!(parse_class_names(&after), expected, "{text:?}");
    }
}
