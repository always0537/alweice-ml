//! Adding a class from the window for choosing one.

use std::fs;

use gpui_kit::component::WindowExt;
use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{ElementInputHandler, TestAppContext};

use crate::common::{Place, Screen, modified, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

/// On the tag of `A`, and on nothing.
const TAG: (f64, f64) = (11.0, 11.0);
const NOTHING: (f64, f64) = (45.0, 60.0);

/// With an empty line and without a line break at the end.
const NAMES: &str = " car\r\n\r\nbus";

impl Screen<'_> {
    fn add_class(&mut self, (x, y): (f64, f64), name: &str) {
        self.right_click_at(x, y);
        self.type_text(name);
        self.click("class-option-add");
        assert!(!self.shows("class-picker"));
    }

    /// What an input method does with the text field that has the focus.
    fn compose(&mut self, act: impl FnOnce(&mut TestInput, &mut gpui_kit::App)) {
        self.frame(|window, cx| {
            let input = window.focused_input(cx).unwrap();
            let input = input.as_input().unwrap().clone();
            let bounds = window.find("class-picker-input").bounds();
            let handler = ElementInputHandler::new(bounds, input);
            act(&mut TestInput::new(handler, window), cx);
        });
        self.cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn composing_text_does_not_confirm(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("class.name", "car")]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.right_click_at(NOTHING.0, NOTHING.1);
    screen.compose(|input, cx| input.compose_text(None, "ㄎㄚˇ", None, cx));
    screen.press("enter");
    assert!(screen.shows("class-picker"));
    screen.assert_label("labels-class", "car");

    screen.compose(|input, cx| input.commit_text("卡車", cx));
    screen.assert_label("class-option-add", "新增「卡車」");
    screen.press("enter");
    assert!(!screen.shows("class-picker"));
    screen.assert_label("labels-class", "卡車");
    screen.close();
    let names = fs::read_to_string(folder.join("class.name")).unwrap();
    assert_eq!(names, "car\n卡車");
}

#[gpui_kit::test]
fn a_new_class_is_added_at_the_end(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), ("class.name", NAMES)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.add_class(NOTHING, " van ");
    screen.assert_label("labels-class", "van");
    screen.assert_saved("class.name", Some(" car\r\n\r\nbus\r\nvan"));
    screen.assert_saved("0.txt", Some(&labels));

    screen.add_class(TAG, "Truck");
    screen.assert_label("labels-class", "van");
    screen.assert_saved("0.txt", Some(&text(&[(3, A)])));
    screen.close();
    let names = fs::read_to_string(folder.join("class.name")).unwrap();
    assert_eq!(names, " car\r\n\r\nbus\r\nvan\r\nTruck");
}

#[gpui_kit::test]
fn the_first_class_creates_the_file(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.add_class(NOTHING, "car");
    screen.assert_label("labels-class", "car");
    screen.close();
    let names = fs::read_to_string(folder.join("class.name")).unwrap();
    assert_eq!(names, "car");
}

#[gpui_kit::test]
fn class_names_are_checked_before_adding(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), ("class.name", "car\n")]);
    let file = folder.join("class.name");
    let mut screen = Screen::open(&place, &folder, cx);

    fs::write(&file, "car\nbus\n").unwrap();
    screen.add_class(NOTHING, "van");
    screen.assert_label("labels-class", "van");
    screen.assert_saved("class.name", Some("car\nbus\nvan"));
    screen.assert_saved("0.txt", Some(&labels));
    screen.close();
    assert_eq!(fs::read_to_string(&file).unwrap(), "car\nbus\nvan");
}

#[gpui_kit::test]
fn a_class_that_is_there_by_now_is_not_added_again(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), ("class.name", "car\n")]);
    let file = folder.join("class.name");
    let mut screen = Screen::open(&place, &folder, cx);

    fs::write(&file, "car\nbus\nvan\n").unwrap();
    let before = modified(&file);
    screen.add_class(TAG, "Bus");
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));
    screen.close();
    assert_eq!(fs::read_to_string(&file).unwrap(), "car\nbus\nvan\n");
    assert_eq!(modified(&file), before);
}

#[gpui_kit::test]
fn nothing_is_added_when_the_classes_were_changed(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), ("class.name", "car\n")]);
    let file = folder.join("class.name");
    let mut screen = Screen::open(&place, &folder, cx);

    fs::write(&file, "bus\n").unwrap();
    let before = modified(&file);
    screen.add_class(TAG, "van");
    screen.assert_label("notice-classes", "class.name 已經被改過，請重新開啟資料夾");
    screen.assert_saved("0.txt", Some(&labels));
    screen.open_folder(&folder);
    screen.let_animations_end();
    assert!(!screen.shows("notice-classes"));
    screen.assert_label("labels-class", "bus");
    screen.close();
    assert_eq!(fs::read_to_string(&file).unwrap(), "bus\n");
    assert_eq!(modified(&file), before);
}

#[gpui_kit::test]
fn nothing_is_added_to_unreadable_classes(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let file = folder.join("class.name");
    let bytes = [0x63, 0x61, 0x72, 0xff];
    fs::write(&file, bytes).unwrap();
    let before = modified(&file);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.right_click_at(NOTHING.0, NOTHING.1);
    screen.type_text("van");
    assert!(!screen.shows("class-option-add"));
    screen.assert_label(
        "class-picker-message",
        "沒有符合的類別\n無法讀取 class.name，不能新增類別",
    );
    screen.press("enter");
    screen.press("escape");
    screen.close();
    assert_eq!(fs::read(&file).unwrap(), bytes);
    assert_eq!(modified(&file), before);
}

/// It could be read at first.
#[gpui_kit::test]
fn nothing_is_added_when_the_classes_cannot_be_read_any_more(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("class.name", "car\n")]);
    let file = folder.join("class.name");
    let mut screen = Screen::open(&place, &folder, cx);

    fs::write(&file, [0xff]).unwrap();
    screen.add_class(NOTHING, "van");
    screen.assert_label("notice-classes", "無法讀取 class.name，不能新增類別");
    screen.assert_label("labels-class", "car");
    screen.close();
    assert_eq!(fs::read(&file).unwrap(), [0xff]);
}
