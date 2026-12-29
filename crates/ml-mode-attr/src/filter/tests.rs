use ml_label::{parse_choices, parse_plates};
use ml_session::ReadProblem;

use super::*;

/// The last plate has the same item twice.
const PLATES: &str = "multiple text TOP Red Blue\nmultiple text HAT Yes No Yes";

fn attributes(text: &str, plates: &[Plate]) -> Attributes {
    parse_choices(text, plates).unwrap().into()
}

fn wanting(plates: &[Plate], (plate, item): (usize, usize), want: Want) -> Conditions {
    let mut conditions = Conditions::default();
    conditions.set_want(plates, plate, item, want);
    conditions
}

#[test]
fn an_image_matches_by_its_label() {
    let plates = parse_plates(PLATES).unwrap();
    let status = |status| Conditions {
        status,
        ..Conditions::default()
    };
    let conditions = [
        status(Status::Labeled),
        status(Status::Unlabeled),
        wanting(&plates, (0, 0), Want::Has),
        wanting(&plates, (0, 0), Want::Not),
    ];
    let unlabeled = attributes("", &plates);
    let nothing = attributes("00000", &plates);
    let red = attributes("10000", &plates);
    let blue = attributes("01000", &plates);
    let foreign = Attributes::default();
    for (label, expected) in [
        (Label::Ready(&unlabeled), [false, true, false, true]),
        (Label::Ready(&nothing), [true, false, false, true]),
        (Label::Ready(&red), [true, false, true, false]),
        (Label::Ready(&blue), [true, false, false, true]),
        (Label::Foreign(&foreign), [true, false, false, false]),
        (
            Label::Unreadable(ReadProblem::Other),
            [true, false, false, false],
        ),
    ] {
        let found = conditions
            .each_ref()
            .map(|condition| condition.matches(&plates, &label));
        assert_eq!(found, expected, "{label:?}");
    }
}

#[test]
fn every_condition_has_to_match() {
    let plates = parse_plates(PLATES).unwrap();
    let mut conditions = wanting(&plates, (0, 0), Want::Has);
    conditions.set_want(&plates, 0, 1, Want::Not);
    conditions.status = Status::Labeled;
    for (text, expected) in [("10000", true), ("11000", false), ("00000", false)] {
        let label = attributes(text, &plates);
        let found = conditions.matches(&plates, &Label::Ready(&label));
        assert_eq!(found, expected, "{text}");
    }
}

#[test]
fn items_with_the_same_name_are_one_condition() {
    let plates = parse_plates(PLATES).unwrap();
    let mut conditions = wanting(&plates, (1, 2), Want::Has);
    for (item, want) in [(0, Want::Has), (1, Want::Any), (2, Want::Has)] {
        assert_eq!(conditions.want(&plates, 1, item), want);
    }
    for text in ["00100", "00001"] {
        let label = attributes(text, &plates);
        assert!(conditions.matches(&plates, &Label::Ready(&label)), "{text}");
    }
    conditions.set_want(&plates, 1, 0, Want::Any);
    assert!(conditions.is_empty());
}

#[test]
fn items_do_not_count_for_images_without_a_label() {
    let plates = parse_plates(PLATES).unwrap();
    let unlabeled = attributes("", &plates);
    let red = attributes("10000", &plates);
    let mut conditions = wanting(&plates, (0, 0), Want::Has);
    let matches = |conditions: &Conditions| {
        [&unlabeled, &red].map(|label| conditions.matches(&plates, &Label::Ready(label)))
    };
    assert!(conditions.use_items());
    assert_eq!(matches(&conditions), [false, true]);

    conditions.status = Status::Unlabeled;
    assert!(!conditions.use_items());
    assert_eq!(matches(&conditions), [true, false]);
    assert_eq!(conditions.want(&plates, 0, 0), Want::Has);

    conditions.status = Status::Any;
    assert_eq!(matches(&conditions), [false, true]);
}
