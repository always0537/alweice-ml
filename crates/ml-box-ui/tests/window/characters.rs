//! Typing a character to choose the class with that name.

use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, modified, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const NAMES: (&str, &str) = ("class.name", "car\nA\n7\n");

#[gpui_kit::test]
fn a_disabled_class_can_be_typed(cx: &mut TestAppContext) {
    let place = Place::new();
    let conf = (".labeler.conf", r#"{"disabledClasses": ["A"]}"#);
    let folder = place.image_folder("a", 1, &[NAMES, conf]);
    let mut screen = Screen::open_typing(&place, &folder, cx);

    screen.press("a");
    screen.drag((10.0, 10.0), (30.0, 30.0));
    screen.close();
    let saved = fs::read_to_string(folder.join("0.txt")).unwrap();
    assert_eq!(saved, text(&[(1, A)]));
}

#[gpui_kit::test]
fn typing_during_a_drag_keeps_both_changes(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    // Any save would leave out the last column.
    let typed_before = format!("{} 0.9", text(&[(2, A)]));
    let files = [NAMES, ("0.txt", &*labels), ("1.txt", &typed_before)];
    let folder = place.image_folder("a", 2, &files);
    let second = folder.join("1.txt");
    let second_modified = modified(&second);
    let mut screen = Screen::open_typing(&place, &folder, cx);

    for (name, from, to, expected) in [
        ("move", (20.0, 20.0), (40.0, 30.0), [30.0, 20.0, 50.0, 40.0]),
        (
            "resize",
            (30.0, 30.0),
            (50.0, 40.0),
            [10.0, 10.0, 50.0, 40.0],
        ),
    ] {
        screen.click_at(20.0, 20.0);
        screen.down(from.0, from.1);
        screen.drag_to(from.0 + 5.0, from.1 + 5.0);
        screen.press("7");
        screen.drag_to(to.0, to.1);
        screen.up(to.0, to.1);
        screen.assert_saved("0.txt", Some(&text(&[(2, expected)])));
        screen.assert_label("labels-class", "car");

        screen.press("ctrl-z");
        screen.assert_saved("0.txt", Some(&text(&[(2, A)])));
        screen.press("ctrl-z");
        screen.assert_saved("0.txt", Some(&labels));
        assert!(!screen.is_enabled("labels-undo"), "{name}");
    }

    screen.press("right");
    screen.click_at(20.0, 20.0);
    screen.press("7");
    assert!(!screen.is_enabled("labels-undo"));
    // It was the box that was asked for its class.
    screen.assert_label("labels-class", "car");
    screen.close();
    assert_eq!(fs::read_to_string(&second).unwrap(), typed_before);
    assert_eq!(modified(&second), second_modified);
}
