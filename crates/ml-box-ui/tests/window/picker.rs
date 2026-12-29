use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use gpui_kit::test::TestEventExt;
use gpui_kit::{ElementId, MouseButton, TestAppContext, point, px};
use ml_label::REDACT;

use crate::common::{Place, Screen, label_files, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];

/// On the tag of `A`, and on nothing.
const TAG: (f64, f64) = (11.0, 11.0);
const NOTHING: (f64, f64) = (45.0, 60.0);

const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");
/// Turns off the last one.
const SETTINGS: (&str, &str) = (".labeler.conf", r#"{"disabledClasses": ["van"]}"#);

fn option(class: u32) -> ElementId {
    ("class-option", class).into()
}

impl Screen<'_> {
    fn open_picker(&mut self, (x, y): (f64, f64)) {
        self.right_click_at(x, y);
        assert!(self.shows("class-picker"));
    }

    /// The class that Enter chooses.
    fn highlighted(&mut self) -> Option<u32> {
        [0, 1, 2, REDACT]
            .into_iter()
            .find(|class| self.shows(option(*class)) && self.is_selected(option(*class)))
    }

    fn has_crosshair(&mut self) -> bool {
        use gpui_kit::test::TestWindowExt;
        self.frame(|window, _| window.find("labels-crosshair").checked()) == Some(true)
    }
}

#[gpui_kit::test]
fn the_label_opens_the_class_picker(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (0, B)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click_at(20.0, 20.0);
    screen.open_picker(TAG);
    let mouse = screen.at(TAG.0, TAG.1);
    let origin = screen.bounds("class-picker").origin;
    assert!((origin.x - mouse.x).abs() <= px(1.0), "{origin:?}");
    assert!((origin.y - mouse.y).abs() <= px(1.0), "{origin:?}");

    screen.click(option(1));
    assert!(!screen.shows("class-picker"));
    screen.assert_saved("0.txt", Some(&text(&[(1, A), (0, B)])));
    screen.press("delete");
    screen.assert_saved("0.txt", Some(&text(&[(0, B)])));
    screen.close();
}

#[gpui_kit::test]
fn the_picker_stays_inside_the_window(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.click("toolbar-right-panel");

    screen.open_picker((99.0, 79.0));
    let bounds = screen.bounds("class-picker");
    // Layout rounds to whole pixels.
    assert!(bounds.right() <= px(1191.0), "{bounds:?}");
    assert!(bounds.bottom() <= px(791.0), "{bounds:?}");
    screen.close();
}

#[gpui_kit::test]
fn the_drawing_class_can_be_chosen(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("labels-class", "car");

    screen.open_picker(NOTHING);
    screen.click(option(1));
    screen.assert_label("labels-class", "bus");
    screen.assert_saved("0.txt", None);
    screen.drag((10.0, 10.0), (30.0, 30.0));
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));

    screen.click("labels-class");
    screen.click(option(REDACT));
    screen.assert_label("labels-class", "REDACT");
    screen.close();
}

#[gpui_kit::test]
fn a_drawing_class_without_a_name_shows_its_number(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("labels-class", "Class 0");
    screen.close();
}

#[gpui_kit::test]
fn the_picker_works_from_the_keyboard(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(1, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES, SETTINGS]);
    let before = label_files(&folder);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_picker(TAG);
    for (key, expected) in [
        ("down", 1),
        ("down", REDACT),
        ("down", 0),
        ("up", REDACT),
        ("up", 1),
    ] {
        screen.press(key);
        assert_eq!(screen.highlighted(), Some(expected), "{key}");
    }
    screen.press("escape");

    type Way = fn(&mut Screen);
    let ways: [(&str, Way); 4] = [
        ("escape", |screen| screen.press("escape")),
        ("button", |screen| screen.click("class-picker-close")),
        ("outside", |screen| screen.press_at(MouseButton::Left)),
        ("right outside", |screen| {
            screen.press_at(MouseButton::Right)
        }),
    ];
    for (name, way) in ways {
        screen.open_picker(TAG);
        screen.press("up");
        way(&mut screen);
        assert!(!screen.shows("class-picker"), "{name}");
        let had_crosshair = screen.has_crosshair();
        screen.press("g");
        assert_ne!(screen.has_crosshair(), had_crosshair, "{name}");
    }

    screen.open_picker(TAG);
    screen.press("enter");
    screen.assert_saved("0.txt", Some(&text(&[(0, A)])));
    screen.press("ctrl-z");
    // Nothing else changed: the next step back would be another edit.
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));
    screen.close();
    assert_eq!(fs::read_to_string(folder.join("0.txt")).unwrap(), labels);
    assert_eq!(label_files(&folder).len(), before.len());
}

impl Screen<'_> {
    /// Far away from the window with the classes, on the canvas.
    fn press_at(&mut self, button: MouseButton) {
        let at = self.at(90.0, 70.0);
        self.frame(|window, cx| {
            window.pointer_down(at, button, cx);
            window.pointer_up(at, button, cx);
        });
        self.cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn only_a_mouse_that_moves_changes_the_highlight(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_picker(NOTHING);
    let at = screen.bounds(option(1)).center();
    screen.frame(|window, cx| window.pointer_move(at, None, cx));
    assert_eq!(screen.highlighted(), Some(1));

    screen.type_text("a");
    assert_eq!(screen.highlighted(), Some(0));
    screen.frame(|window, cx| window.pointer_move(at, None, cx));
    assert_eq!(screen.highlighted(), Some(0));
    let moved = at + point(px(1.0), px(0.0));
    screen.frame(|window, cx| window.pointer_move(moved, None, cx));
    assert_eq!(screen.highlighted(), Some(2));
    screen.close();
}

#[gpui_kit::test]
fn typing_only_searches(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 2, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_picker(NOTHING);
    for letter in ["u", "e", "x"] {
        screen.press(letter);
    }
    screen.assert_label("class-option-add", "新增「uex」");
    screen.assert_saved("0.txt", Some(&labels));
    // These are keys of the main window.
    for key in ["right", "end", "shift-right", "ctrl-f", "tab", "i"] {
        screen.press(key);
    }
    assert!(!screen.shows("goto"));
    screen.assert_label("canvas-picture", "0.bmp");
    screen.assert_label("class-option-add", "新增「uexi」");
    screen.press("escape");

    // It is empty again.
    screen.open_picker(NOTHING);
    assert!(!screen.shows("class-option-add"));
    assert!(screen.shows(option(0)));
    screen.close();
}

#[gpui_kit::test]
fn enter_does_not_choose_a_disabled_class(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[NAMES, SETTINGS]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_picker(NOTHING);
    assert!(!screen.shows(option(2)));
    screen.type_text("Van");
    screen.assert_label("class-picker-message", "這個類別已停用");
    assert_eq!(screen.highlighted(), None);
    screen.press("enter");
    assert!(screen.shows("class-picker"));
    screen.press("down");
    screen.press("enter");
    assert!(!screen.shows("class-picker"));
    screen.assert_label("labels-class", "REDACT");
    screen.close();
}

/// The user can also close the main window while choosing, and then go back.
#[gpui_kit::test]
fn typing_goes_on_after_the_question_about_failed_saves(cx: &mut TestAppContext) {
    const FILE_SHARE_READ: u32 = 1;
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);
    // Nobody else can write the file.
    let held = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(folder.join("0.txt"))
        .unwrap();
    screen.drag((50.0, 10.0), (70.0, 30.0));
    let edited = text(&[(0, A), (0, B)]);

    screen.open_picker(NOTHING);
    assert!(!screen.try_to_close());
    screen.press("escape");
    screen.press("u");
    screen.assert_label("class-option-add", "新增「u」");
    screen.assert_saved("0.txt", Some(&edited));
    drop(held);
}
