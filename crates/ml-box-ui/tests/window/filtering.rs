use gpui_kit::test::{ElementSnapshot, TestEventExt, TestQueryExt, TestWindowExt};
use gpui_kit::{ElementId, MouseButton, TestAppContext, Window};

use crate::common::{Place, Screen, text};

const FILTER: &str = "labels-filter";
const READING: &str = "labels-filter-reading";

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const NOTHING: (f64, f64) = (45.0, 60.0);

const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");
pub const MANY: usize = 100;

impl Screen<'_> {
    pub fn pick(&mut self, title: &str) {
        self.pick_without_waiting(title);
        self.cx.run_until_parked();
    }

    fn pick_without_waiting(&mut self, title: &str) {
        self.frame(|window, cx| {
            let at = item(window, title).unwrap().bounds();
            window.pointer_move(at.center(), None, cx);
            window.pointer_down(at.center(), MouseButton::Left, cx);
            window.pointer_up(at.center(), MouseButton::Left, cx);
        });
    }

    pub fn has_item(&mut self, title: &str) -> bool {
        self.frame(|window, _| item(window, title).is_some())
    }

    fn listed(&mut self) -> Vec<usize> {
        self.frame(|window, _| {
            (0..MANY)
                .filter(|index| window.try_find(("thumbnail", *index)).is_some())
                .collect()
        })
    }
}

fn item(window: &Window, title: &str) -> Option<ElementSnapshot> {
    let is_popup =
        |id: &ElementId| matches!(id, ElementId::NamedInteger(name, _) if name == "combobox-popup");
    window
        .find_all_by_label(title)
        .into_iter()
        .find(|element| element.path().iter().any(is_popup))
}

#[gpui_kit::test]
fn images_are_filtered_by_class(cx: &mut TestAppContext) {
    let place = Place::new();
    let (car, bus) = (text(&[(0, A)]), text(&[(1, A)]));
    let files = [("0.txt", &*car), ("1.txt", &bus), ("3.txt", &car), NAMES];
    let folder = place.image_folder("a", 4, &files);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label(FILTER, "全部");
    assert!(!screen.is_on(FILTER));

    screen.click(FILTER);
    screen.pick("car");
    screen.assert_label(FILTER, "car");
    assert!(screen.is_on(FILTER));
    assert_eq!(screen.listed(), [0, 3]);
    screen.pick("無標註");
    screen.assert_label(FILTER, "已選 2 項");
    assert_eq!(screen.listed(), [0, 2, 3]);
    assert!(!screen.shows(READING));

    screen.press("delete");
    assert!(!folder.join(".deleted").exists());
    assert!(screen.has_item("bus"), "the list is closed");

    let leave: [fn(&mut Screen); 2] = [
        |screen| screen.press("escape"),
        |screen| screen.click_at(NOTHING.0, NOTHING.1),
    ];
    for leave in leave {
        leave(&mut screen);
        assert!(!screen.has_item("bus"), "the list is open");
        screen.assert_label("canvas-picture", "0.bmp");
        screen.press("right");
        screen.assert_label("canvas-picture", "2.bmp");
        let before = screen.is_on("labels-crosshair");
        screen.press("g");
        assert_eq!(screen.is_on("labels-crosshair"), !before);
        let canvas = screen.bounds("canvas");
        screen.press("f");
        assert_eq!(screen.bounds("canvas"), canvas);
        screen.press("left");
        screen.click(FILTER);
    }

    screen.pick("全部");
    screen.assert_label(FILTER, "全部");
    assert!(!screen.is_on(FILTER));
    assert_eq!(screen.listed(), [0, 1, 2, 3]);
    screen.close();
}
