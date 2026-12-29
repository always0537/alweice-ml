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
