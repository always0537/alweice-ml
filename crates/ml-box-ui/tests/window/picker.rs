use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;

use gpui_kit::{ElementId, TestAppContext, px};

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];

const TAG: (f64, f64) = (11.0, 11.0);
const NOTHING: (f64, f64) = (45.0, 60.0);

const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");

fn option(class: u32) -> ElementId {
    ("class-option", class).into()
}

impl Screen<'_> {
    fn open_picker(&mut self, (x, y): (f64, f64)) {
        self.right_click_at(x, y);
        assert!(self.shows("class-picker"));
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
fn typing_goes_on_after_the_question_about_failed_saves(cx: &mut TestAppContext) {
    const FILE_SHARE_READ: u32 = 1;
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);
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
