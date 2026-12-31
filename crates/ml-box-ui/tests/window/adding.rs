use std::fs;

use gpui_kit::component::WindowExt;
use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{ElementInputHandler, TestAppContext};

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const TAG: (f64, f64) = (11.0, 11.0);
const NOTHING: (f64, f64) = (45.0, 60.0);

const NAMES: &str = " car\r\n\r\nbus";

impl Screen<'_> {
    fn add_class(&mut self, (x, y): (f64, f64), name: &str) {
        self.right_click_at(x, y);
        self.type_text(name);
        self.click("class-option-add");
        assert!(!self.shows("class-picker"));
    }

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
fn class_names_are_checked_before_adding(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), ("class.name", "car\n")]);
    let file = folder.join("class.name");
    let mut screen = Screen::open(&place, &folder, cx);

    fs::write(&file, "car\nbus\n").unwrap();
    screen.add_class(TAG, "Bus");
    let changed = text(&[(1, A)]);
    screen.assert_saved("0.txt", Some(&changed));
    screen.assert_saved("class.name", Some("car\nbus\n"));

    fs::write(&file, "car\nbus\nvan\n").unwrap();
    screen.add_class(NOTHING, "truck");
    screen.assert_label("labels-class", "truck");
    screen.assert_saved("class.name", Some("car\nbus\nvan\ntruck"));
    screen.assert_saved("0.txt", Some(&changed));
    screen.close();
    let names = fs::read_to_string(&file).unwrap();
    assert_eq!(names, "car\nbus\nvan\ntruck");
}

#[gpui_kit::test]
fn nothing_is_added_when_the_classes_cannot_be_read(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("class.name", "car\n")]);
    let file = folder.join("class.name");
    let mut screen = Screen::open(&place, &folder, cx);

    fs::write(&file, [0xff]).unwrap();
    screen.add_class(NOTHING, "van");
    screen.assert_label("notice-classes", "無法讀取 class.name，不能新增類別");
    screen.assert_label("labels-class", "car");

    screen.open_folder(&folder);
    screen.right_click_at(NOTHING.0, NOTHING.1);
    screen.type_text("van");
    assert!(!screen.shows("class-option-add"));
    screen.press("enter");
    screen.press("escape");
    screen.close();
    assert_eq!(fs::read(&file).unwrap(), [0xff]);
}
