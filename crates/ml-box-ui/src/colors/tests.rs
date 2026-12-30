use super::*;

#[test]
fn only_the_redaction_is_always_white() {
    assert_eq!(class_color(REDACT), WHITE);
    for class in [0, REDACT - 1, REDACT + 1] {
        assert_eq!(class_color(class), colors::class_color(class), "{class}");
    }
}
