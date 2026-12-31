use ml_session::ReadProblem;

use super::*;

#[test]
fn a_mark_starts_at_the_corner_of_the_box() {
    let labels = BoxLabels::parse("9999 0.5 0.5 1 1\n30 0.5 0.75 0.25 0.5");
    let expected = MarkBox {
        left: 0.375,
        top: 0.5,
        width: 0.25,
        height: 0.5,
        color: to_hsla([0x30, 0xc3, 0xf2]),
    };
    assert_eq!(mark(Label::Ready(&labels)).boxes, [expected]);
}

#[test]
fn only_a_readable_label_has_a_badge() {
    let labels = BoxLabels::parse("0 0.5 0.5 1 1\n9999 0.5 0.5 1 1\n40 0.5 0.5 1 1");
    let redacted = BoxLabels::parse("9999 0.5 0.5 1 1");
    let nothing = BoxLabels::default();
    for (label, boxes, badge) in [
        (Label::Ready(&labels), 2, Badge::Count(2)),
        (Label::Ready(&redacted), 0, Badge::Empty),
        (Label::Ready(&nothing), 0, Badge::Empty),
        (Label::Foreign(&labels), 0, Badge::None),
        (Label::Unreadable(ReadProblem::NotText), 0, Badge::None),
        (Label::Unread, 0, Badge::None),
        (Label::Removed, 0, Badge::None),
    ] {
        let mark = mark(label);
        assert_eq!(mark.boxes.len(), boxes);
        assert_eq!(mark.badge, badge);
    }
}
