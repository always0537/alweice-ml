//! Clearing, undoing and redoing choices, with the keys and the toolbar.

use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, label_files};

const UNDO: &str = "attributes-undo";
const REDO: &str = "attributes-redo";
const CLEAR: &str = "attributes-clear";

impl Screen<'_> {
    /// Whether undo, redo and clear can be pressed.
    fn steps(&mut self) -> [bool; 3] {
        [UNDO, REDO, CLEAR].map(|id| self.is_enabled(id))
    }
}

#[gpui_kit::test]
fn looking_changes_no_file(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [("0.txt", " 1001 010\n"), ("1.txt", "")];
    let folder = place.image_folder("a", 3, &files);
    let before = label_files(&folder);
    let mut screen = Screen::open(&place, &folder, cx);
    for (chosen, image) in [
        ("1001010", "0.bmp"),
        ("0000000", "1.bmp"),
        ("0000000", "2.bmp"),
    ] {
        screen.assert_label("canvas-picture", image);
        screen.assert_chosen(chosen);
        screen.scroll_down(100.0);
        if !chosen.contains('1') {
            screen.press("u");
        }
        screen.press("ctrl-z");
        screen.press("ctrl-y");
        screen.press("right");
    }
    screen.close();
    assert_eq!(label_files(&folder), before);
}

#[gpui_kit::test]
fn choices_can_be_undone_on_each_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[("1.txt", "0100000")]);
    let before = label_files(&folder);
    let mut screen = Screen::open(&place, &folder, cx);
    assert_eq!(screen.steps(), [false, false, false]);
    screen.choose(0);
    screen.assert_saved("0.txt", Some("1000000"));
    assert_eq!(screen.steps(), [true, false, true]);
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", None);
    assert_eq!(screen.steps(), [false, true, false]);
    screen.press("ctrl-y");
    screen.assert_saved("0.txt", Some("1000000"));

    screen.press("right");
    assert_eq!(screen.steps(), [false, false, true]);
    screen.press("ctrl-z");
    screen.assert_chosen("0100000");
    screen.press("left");
    screen.press("ctrl-z");
    screen.assert_chosen("0000000");
    screen.close();
    // The first image has no file any more.
    assert_eq!(label_files(&folder), before);
}

#[gpui_kit::test]
fn clearing_can_be_undone(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let mut screen = Screen::open(&place, &folder, cx);
    for (id, text) in [
        (UNDO, "復原 (Ctrl+Z)"),
        (REDO, "重做 (Ctrl+Y)"),
        (CLEAR, "清除屬性選擇 (U)"),
    ] {
        screen.assert_label(id, text);
    }
    screen.choose(0);
    screen.choose(3);

    let keys: [fn(&mut Screen); 3] = [
        |screen| screen.press("u"),
        |screen| screen.press("ctrl-z"),
        |screen| screen.press("ctrl-y"),
    ];
    let buttons: [fn(&mut Screen); 3] = [
        |screen| screen.click(CLEAR),
        |screen| screen.click(UNDO),
        |screen| screen.click(REDO),
    ];
    for [clear, undo, redo] in [keys, buttons] {
        clear(&mut screen);
        screen.assert_chosen("0000000");
        screen.assert_saved("0.txt", Some("0000000"));
        undo(&mut screen);
        screen.assert_chosen("1001000");
        screen.assert_saved("0.txt", Some("1001000"));
        redo(&mut screen);
        screen.assert_saved("0.txt", Some("0000000"));
        undo(&mut screen);
    }
    screen.close();
}

#[gpui_kit::test]
fn the_chosen_key_clears(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let settings = r#"{"shortcuts": {"clear": "d"}}"#;
    fs::write(place.path("settings.json"), settings).unwrap();
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label(CLEAR, "清除屬性選擇 (D)");
    screen.choose(0);
    screen.press("u");
    screen.assert_chosen("1000000");
    screen.press("d");
    screen.assert_chosen("0000000");
    screen.close();
}
