use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen};

const TOGGLE: &str = "attributes-filter-toggle";
const RESULT: &str = "attributes-filter-result";
const COUNT: &str = "attributes-filter-count";
const CLEAR: &str = "attributes-filter-clear";
const ANY_STATUS: &str = "attributes-status-any";
const LABELED: &str = "attributes-status-labeled";
const UNLABELED: &str = "attributes-status-unlabeled";

const MANY: usize = 100;

impl Screen<'_> {
    fn is_on(&mut self, id: (&'static str, usize)) -> bool {
        self.frame(|window, _| window.find(id).checked()) == Some(true)
    }

    fn listed(&mut self) -> Vec<usize> {
        self.frame(|window, _| {
            (0..MANY)
                .filter(|index| window.try_find(("thumbnail", *index)).is_some())
                .collect()
        })
    }
}

#[gpui_kit::test]
fn images_are_filtered_by_attributes(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [
        ("0.txt", "1000000"),
        ("1.txt", "1001000"),
        ("3.txt", "0100000"),
        ("4.txt", "1000010"),
        ("5.txt", "10"),
    ];
    let folder = place.image_folder("a", 6, &files);
    let mut screen = Screen::open(&place, &folder, cx);
    let (has_male, not_white) = (("attributes-has", 0_usize), ("attributes-not", 3_usize));
    screen.click(TOGGLE);
    screen.assert_label(("attributes-filter-color", 2_usize), "255,0,0");
    assert!(!screen.shows(COUNT));
    assert!(!screen.shows(RESULT));

    screen.click(LABELED);
    assert_eq!(screen.listed(), [0, 1, 3, 4, 5]);
    screen.click(has_male);
    assert_eq!(screen.listed(), [0, 1, 4]);
    screen.click(not_white);
    assert_eq!(screen.listed(), [0, 4]);
    screen.assert_label(COUNT, "命中 2");
    screen.assert_label(RESULT, "2");

    screen.click(UNLABELED);
    assert_eq!(screen.listed(), [2]);
    assert!(!screen.is_enabled(has_male));
    screen.click(("attributes-any", 0_usize));
    assert!(screen.is_on(has_male));
    assert_eq!(screen.listed(), [2]);
    screen.click(ANY_STATUS);
    assert!(screen.is_enabled(has_male));
    assert_eq!(screen.listed(), [0, 4]);

    screen.click(("attributes-has", 1_usize));
    screen.assert_label("main-message", "篩選結果為空");
    screen.click(("attributes-any", 1_usize));
    assert_eq!(screen.listed(), [0, 4]);

    screen.press("end");
    screen.assert_label("canvas-picture", "4.bmp");
    screen.click(CLEAR);
    assert_eq!(screen.listed(), [0, 1, 2, 3, 4, 5]);
    screen.assert_label("canvas-picture", "4.bmp");
    assert!(!screen.is_on(has_male));
    assert!(!screen.shows(COUNT));
    assert!(!screen.shows(RESULT));
    screen.close();
}
