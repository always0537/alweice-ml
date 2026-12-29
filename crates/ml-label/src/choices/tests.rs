use super::*;
use crate::parse_plates;

/// 2, 3 and 2 items.
const PLATES: &str = "single text GENDER Male Female
multiple color TOP 255,0,0 White other
single text AGE Young Old";

fn plates(text: &str) -> Vec<Plate> {
    parse_plates(text).unwrap()
}

fn choices(text: &str, plates: &[Plate]) -> Choices {
    parse_choices(text, plates).unwrap()
}

/// The text after one click after the other.
#[track_caller]
fn assert_clicks(plates: &str, before: &str, clicks: &[((usize, usize), &str)]) {
    let plates = self::plates(plates);
    let mut choices = choices(before, &plates);
    for ((plate, item), expected) in clicks {
        choices = choices.toggled(&plates, *plate, *item);
        assert_eq!(choices.to_text().as_deref(), Some(*expected));
    }
}

#[test]
fn whitespace_and_the_byte_order_mark_are_ignored() {
    for text in ["1001010", " 10 01\r\n010\n", "\u{feff}1001010"] {
        let chosen = [true, false, false, true, false, true, false];
        assert_eq!(
            parse_choices(text, &plates(PLATES)),
            Ok(Choices {
                chosen: chosen.to_vec()
            }),
            "{text:?}"
        );
    }
}

#[test]
fn text_without_digits_is_no_label() {
    for text in ["", " \r\n\t", "\u{feff}"] {
        assert_eq!(
            parse_choices(text, &plates(PLATES)),
            Ok(Choices::default()),
            "{text:?}"
        );
    }
}

#[test]
fn other_formats_are_refused_by_their_length_first() {
    let length = |found| ChoicesError::Length { expected: 7, found };
    for (text, error) in [
        ("100", length(3)),
        ("10010100", length(8)),
        ("100101x", ChoicesError::OtherCharacters),
        ("x", length(1)),
        ("0 0.5 0.5 0.1 0.1", length(13)),
        ("一二三四五六七", ChoicesError::OtherCharacters),
    ] {
        assert_eq!(parse_choices(text, &plates(PLATES)), Err(error), "{text:?}");
    }
}

#[test]
fn only_an_image_without_a_label_has_no_text() {
    let plates = plates(PLATES);
    assert_eq!(Choices::default().to_text(), None);
    let some = choices(" 1001 010\n", &plates);
    assert_eq!(some.to_text().as_deref(), Some("1001010"));
    let none = Choices::default()
        .toggled(&plates, 0, 0)
        .toggled(&plates, 0, 0);
    assert_eq!(none.to_text().as_deref(), Some("0000000"));
}

#[test]
fn a_single_plate_has_one_choice_at_most() {
    assert_clicks(
        PLATES,
        "",
        &[
            ((0, 0), "1000000"),
            ((0, 1), "0100000"),
            ((0, 1), "0000000"),
        ],
    );
}

#[test]
fn a_multiple_plate_changes_one_choice_at_a_time() {
    assert_clicks(
        PLATES,
        "",
        &[
            ((1, 0), "0010000"),
            ((1, 2), "0010100"),
            ((1, 0), "0000100"),
        ],
    );
}

#[test]
fn two_choices_of_a_single_plate_stay_until_it_is_clicked() {
    assert_clicks(PLATES, "1100000", &[((0, 0), "0000000")]);
    assert_clicks(PLATES, "1100000", &[((2, 1), "1100001")]);
    assert_clicks("single text SIZE S M L", "110", &[((0, 2), "001")]);
}

#[test]
fn items_with_the_same_name_are_chosen_together() {
    const TWICE: &str = "multiple text LETTER A B A";
    assert_clicks(TWICE, "", &[((0, 0), "101"), ((0, 2), "000")]);
    assert_clicks(TWICE, "100", &[((0, 1), "111")]);
    assert_clicks("single text LETTER A B A", "010", &[((0, 2), "101")]);

    let plates = plates(TWICE);
    let first = choices("100", &plates);
    let chosen = [0, 1, 2].map(|item| first.is_chosen(&plates, 0, item));
    assert_eq!(chosen, [true, false, true]);
}

#[test]
fn the_same_name_in_another_plate_is_another_item() {
    let plates = "single text TOP Red\nsingle text SHOES Red";
    assert_clicks(plates, "", &[((0, 0), "10"), ((1, 0), "11")]);
}

#[test]
fn items_that_do_not_exist_change_nothing() {
    let plates = plates(PLATES);
    let before = choices("1111111", &plates);
    for (plate, item) in [(0, 2), (3, 0)] {
        assert!(!before.is_chosen(&plates, plate, item));
        assert_eq!(before.toggled(&plates, plate, item), before);
    }
}

#[test]
fn clearing_leaves_an_image_without_a_label_alone() {
    let plates = plates(PLATES);
    for (before, after) in [("1001010", "0000000"), ("", ""), ("0000000", "0000000")] {
        assert_eq!(
            choices(before, &plates).cleared(),
            choices(after, &plates),
            "{before:?}"
        );
    }
}
