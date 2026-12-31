use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const NAMES: (&str, &str) = ("class.name", "car\nA\n7\n");

const CLASS: &str = "labels-class";

#[gpui_kit::test]
fn typing_in_dialogs_is_only_text(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 2, &[NAMES, ("0.txt", &labels)]);
    let mut screen = Screen::open_typing(&place, &folder, cx);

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
                for key in ["u", "e", "right", "end", "shift-right", "ctrl-f", "tab"] {
                    screen.press(key);
                }
                screen.assert_label("class-option-add", "新增「a7ue」");
                for _ in 0.."a7ue".len() + 1 {
                    screen.press("backspace");
                }
                screen.press("delete");
                assert!(!screen.shows("goto"));
                assert!(screen.shows(dialog));
            }
            screen.press("escape");
            assert!(!screen.shows(dialog), "{dialog}");
            screen.assert_label(CLASS, "car");
            screen.assert_saved("0.txt", Some(&labels));
            screen.assert_label("canvas-picture", "0.bmp");
            assert!(!folder.join(".deleted").exists());
        }
    }
    screen.press("a");
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));
    assert!(!screen.is_enabled("labels-undo"));
    screen.close();
}
