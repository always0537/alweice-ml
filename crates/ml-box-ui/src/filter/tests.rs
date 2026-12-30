use ml_session::ReadProblem;

use super::*;

const CAR: Pick = Pick::Class(1);

#[test]
fn an_image_matches_by_its_boxes() {
    let labels = |text| BoxLabels::parse(text);
    let car = labels("0 0.5 0.5 0.1 0.1\n1 0.5 0.5 0.1 0.1");
    let other = labels("0 0.5 0.5 0.1 0.1");
    let redaction = labels("9999 0.5 0.5 0.1 0.1");
    let empty = labels("");
    let only_kept = labels("not a box");
    for (label, is_car, is_unlabeled) in [
        (Label::Ready(&car), true, false),
        (Label::Ready(&other), false, false),
        (Label::Ready(&redaction), false, false),
        (Label::Ready(&empty), false, true),
        (Label::Ready(&only_kept), false, true),
        (Label::Foreign(&only_kept), false, false),
        (Label::Unreadable(ReadProblem::Other), false, false),
    ] {
        assert_eq!(matches(&[CAR], label.clone()), is_car, "{label:?}");
        let unlabeled = matches(&[Pick::Unlabeled], label.clone());
        assert_eq!(unlabeled, is_unlabeled, "{label:?}");
        let either = matches(&[CAR, Pick::Unlabeled], label.clone());
        assert_eq!(either, is_car || is_unlabeled, "{label:?}");
    }
}

#[test]
fn all_images_are_never_chosen_with_something_else() {
    let mut picks = vec![Pick::All];
    for (clicked, expected) in [
        (CAR, vec![CAR]),
        (Pick::Unlabeled, vec![CAR, Pick::Unlabeled]),
        (Pick::All, vec![Pick::All]),
        (Pick::All, vec![Pick::All]),
        (CAR, vec![CAR]),
        (CAR, vec![Pick::All]),
    ] {
        picks = picks_after(&picks, clicked);
        assert_eq!(picks, expected);
    }
}
