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
