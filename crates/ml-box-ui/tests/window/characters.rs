//! Typing a character to choose the class with that name.

use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen, label_files, modified, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const NAMES: (&str, &str) = ("class.name", "car\nA\n7\n");

const BUTTON: &str = "labels-characters";
const CLASS: &str = "labels-class";

impl Screen<'_> {
    #[track_caller]
    fn assert_typing(&mut self, is_on: bool) {
        let state = if is_on { "開啟" } else { "暫停" };
        self.assert_label(BUTTON, &format!("字元快捷鍵 (Ctrl+T)：{state}"));
        let checked = self.frame(|window, _| window.find(BUTTON).checked());
        assert_eq!(checked, Some(is_on));
    }
}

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
        screen.assert_label(CLASS, "car");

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
    screen.assert_label(CLASS, "car");
    screen.close();
    assert_eq!(fs::read_to_string(&second).unwrap(), typed_before);
    assert_eq!(modified(&second), second_modified);
}

#[gpui_kit::test]
fn typing_can_be_paused(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[NAMES]);
    let mut screen = Screen::open_typing(&place, &folder, cx);
    screen.assert_typing(true);

    type Way = fn(&mut Screen);
    let ways: [(Way, &str, &str); 2] = [
        (|screen| screen.press("ctrl-t"), "a", "A"),
        (|screen| screen.click(BUTTON), "7", "7"),
    ];
    let mut before = "car";
    for (way, key, class) in ways {
        way(&mut screen);
        screen.assert_typing(false);
        screen.press(key);
        screen.assert_label(CLASS, before);
        way(&mut screen);
        screen.assert_typing(true);
        screen.press(key);
        screen.assert_label(CLASS, class);
        before = class;
    }

    screen.press("ctrl-t");
    screen.press("right");
    screen.assert_label("canvas-picture", "1.bmp");
    screen.assert_typing(false);
    screen.open_folder(&folder);
    screen.assert_typing(true);
    screen.close();
}

#[gpui_kit::test]
fn typing_in_dialogs_is_only_text(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 2, &[NAMES, ("0.txt", &labels)]);
    let mut screen = Screen::open_typing(&place, &folder, cx);

    // A leak would change the drawing class at first, and then the selected box.
    for is_selected in [false, true] {
        if is_selected {
            screen.click_at(20.0, 20.0);
        }
        for (button, dialog) in [
            (CLASS, "class-picker"),
            ("labels-class-settings", "class-settings"),
            ("toolbar-goto", "goto"),
        ] {
            screen.click(button);
            assert!(screen.shows(dialog), "{dialog}");
            screen.press("a");
            screen.press("7");
            if dialog == "class-picker" {
                screen.assert_label("class-option-add", "新增「a7」");
            }
            screen.press("escape");
            assert!(!screen.shows(dialog), "{dialog}");
            screen.assert_label(CLASS, "car");
            screen.assert_saved("0.txt", Some(&labels));
        }
    }
    // The box was selected all the time.
    screen.press("a");
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));
    assert!(!screen.is_enabled("labels-undo"));
    screen.close();
}

#[gpui_kit::test]
fn characters_need_a_picture_to_label(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let files = [NAMES, ("0.txt", &*labels)];
    let folder = place.image_folder("a", 1, &files);
    fs::write(folder.join("0.bmp"), "not an image").unwrap();
    let deleted = place.image_folder(".deleted", 1, &files);
    let before = (label_files(&folder), label_files(&deleted));
    let mut screen = Screen::open_typing(&place, &folder, cx);

    screen.press("a");
    screen.assert_label(CLASS, "car");

    screen.open_folder(&deleted);
    screen.click("mode-confirm");
    screen.assert_label("canvas-picture", "0.bmp");
    assert!(!screen.shows(BUTTON));
    screen.click_at(20.0, 20.0);
    screen.press("a");
    screen.close();
    assert_eq!((label_files(&folder), label_files(&deleted)), before);
}
