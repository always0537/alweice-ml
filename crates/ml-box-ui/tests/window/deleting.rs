//! Deleting an image whose boxes the user works on.

use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];

/// On the tag of `A`.
const TAG: (f64, f64) = (11.0, 11.0);

#[gpui_kit::test]
fn delete_with_a_selection_keeps_the_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (0, B)]);
    let folder = place.image_folder("a", 2, &[("0.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click_at(20.0, 20.0);
    screen.press("delete");
    for _ in 0..3 {
        screen.repeat("delete");
    }
    screen.assert_saved("0.txt", Some(&text(&[(0, B)])));
    screen.assert_label("canvas-picture", "0.bmp");
    assert!(!folder.join(".deleted").exists());
}

#[gpui_kit::test]
fn delete_while_drawing_saves_no_box(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.down(20.0, 10.0);
    screen.drag_to(60.0, 50.0);
    screen.press("delete");
    screen.assert_label("canvas-picture", "1.bmp");
    screen.drag_to(70.0, 60.0);
    screen.up(70.0, 60.0);
    screen.assert_label("labels-count", "0 個物件");
    screen.close();
    assert!(folder.join(".deleted/0.bmp").exists());
    for file in ["0.txt", "1.txt", ".deleted/0.txt"] {
        assert!(!folder.join(file).exists(), "{file}");
    }
}

#[gpui_kit::test]
fn delete_in_a_text_field_keeps_the_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.right_click_at(45.0, 60.0);
    screen.type_text("ab");
    screen.press("backspace");
    screen.press("backspace");
    screen.press("backspace");
    screen.press("delete");
    assert!(screen.shows("class-picker"));
    assert!(!folder.join(".deleted").exists());
}

/// Each image is deleted with another number of steps before the user presses the
/// button that has the focus, while a new class for one of its boxes is on its way.
#[gpui_kit::test]
fn nothing_edits_an_image_on_its_way(cx: &mut TestAppContext) {
    const COUNT: usize = 6;
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let names: Vec<_> = (0..COUNT).map(|index| format!("{index}.txt")).collect();
    let mut files: Vec<_> = names.iter().map(|name| (&**name, &*labels)).collect();
    files.push(("class.name", "car"));
    let folder = place.image_folder("a", COUNT + 1, &files);
    let mut screen = Screen::open(&place, &folder, cx);

    for (steps, name) in names.iter().enumerate() {
        screen.drag((50.0, 10.0), (70.0, 30.0));
        screen.drag((50.0, 50.0), (70.0, 70.0));
        // Now the button has the focus, and there is one more step to undo.
        screen.click("labels-undo");
        let saved = text(&[(0, A), (0, B)]);
        screen.assert_saved(name, Some(&saved));

        screen.right_click_at(TAG.0, TAG.1);
        screen.type_text(&format!("new {steps}"));
        screen.frame(|window, cx| window.click("class-option-add", cx));
        screen.press_without_waiting("delete");
        for _ in 0..steps {
            screen.cx.executor().tick();
        }
        screen.press("enter");
        let deleted = fs::read_to_string(folder.join(".deleted").join(name)).unwrap();
        assert_eq!(deleted, saved, "after {steps} steps");
        assert!(!folder.join(name).exists(), "after {steps} steps");
    }
    screen.close();
    for name in &names {
        assert!(!folder.join(name).exists(), "{name}");
    }
}

/// Each kind of work has to connect the image that comes back by itself, and would
/// write a wrong file otherwise.
#[gpui_kit::test]
fn a_restored_label_can_be_edited(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 2, &[("0.txt", &labels), ("1.txt", "")]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.press("delete");
    screen.assert_label("canvas-picture", "1.bmp");
    screen.assert_label("labels-count", "0 個物件");
    screen.click("toolbar-restore");
    screen.assert_label("canvas-picture", "0.bmp");
    screen.assert_label("labels-count", "1 個物件");
    screen.drag((50.0, 10.0), (70.0, 30.0));
    screen.assert_saved("0.txt", Some(&text(&[(0, A), (0, B)])));
    screen.press("ctrl-z");
    screen.close();
    assert_eq!(fs::read_to_string(folder.join("0.txt")).unwrap(), labels);
    assert_eq!(fs::read_to_string(folder.join("1.txt")).unwrap(), "");
}
