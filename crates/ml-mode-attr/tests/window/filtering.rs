//! The panel that filters the images by their attributes.

use std::fs;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{InputEvent, KeyDownEvent, Keystroke, TestAppContext, px};

use crate::common::{Place, Screen};

const PANEL: &str = "attributes-filter";
const TOGGLE: &str = "attributes-filter-toggle";
const RESULT: &str = "attributes-filter-result";
const COUNT: &str = "attributes-filter-count";
const CLEAR: &str = "attributes-filter-clear";
const ANY_STATUS: &str = "attributes-status-any";
const LABELED: &str = "attributes-status-labeled";
const UNLABELED: &str = "attributes-status-unlabeled";

/// More labels than are read at once.
const MANY: usize = 100;

impl Screen<'_> {
    /// Like a key that is held down: the system repeats it.
    fn repeat(&mut self, key: &'static str) {
        let event = KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        }
        .to_platform_input();
        self.frame(|window, cx| window.dispatch_event(event, cx));
        self.cx.run_until_parked();
    }

    fn is_on(&mut self, id: (&'static str, usize)) -> bool {
        self.frame(|window, _| window.find(id).checked()) == Some(true)
    }

    /// The numbers of the images in the list of thumbnails.
    fn listed(&mut self) -> Vec<usize> {
        self.frame(|window, _| {
            (0..MANY)
                .filter(|index| window.try_find(("thumbnail", *index)).is_some())
                .collect()
        })
    }

    fn tick_until(&mut self, is_done: impl Fn(&mut Self) -> bool) {
        while !is_done(self) {
            assert!(self.cx.executor().tick(), "nothing is left to do");
        }
    }
}

#[gpui_kit::test]
fn the_filter_panel_opens_and_closes(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 3, &[("0.txt", "1000000")]);
    fs::write(folder.join("1.bmp"), "not an image").unwrap();
    let mut screen = Screen::open(&place, &folder, cx);
    assert!(!screen.shows(PANEL));
    screen.assert_label(TOGGLE, "開啟屬性篩選面板 (F)");
    let wide = screen.bounds("canvas").size.width;

    screen.press("f");
    assert!(screen.shows(PANEL));
    screen.assert_label(TOGGLE, "關閉屬性篩選面板 (F)");
    assert_eq!(wide - screen.bounds("canvas").size.width, px(288.0));
    screen.repeat("f");
    screen.repeat("f");
    assert!(screen.shows(PANEL));
    screen.press("shift-f");
    assert!(!screen.shows(PANEL));
    assert_eq!(screen.bounds("canvas").size.width, wide);

    // The condition stays when the panel is closed.
    screen.click(TOGGLE);
    screen.click(LABELED);
    screen.click(TOGGLE);
    assert!(!screen.shows(PANEL));
    assert_eq!(screen.listed(), [0]);
    screen.assert_label(RESULT, "1");
    screen.click("toolbar-trash");
    screen.press("f");
    assert!(!screen.shows(PANEL));
    assert!(!screen.shows(TOGGLE));
    screen.click("toolbar-trash");
    screen.assert_label(RESULT, "1");
    assert_eq!(screen.listed(), [0]);
    screen.click(TOGGLE);
    screen.click(CLEAR);
    screen.click(TOGGLE);

    screen.press("right");
    assert!(!screen.shows("canvas-picture"));
    screen.press("f");
    assert!(!screen.shows(PANEL));
    screen.click(TOGGLE);
    assert!(screen.shows(PANEL));
    screen.press("f");
    assert!(screen.shows(PANEL));
    screen.click(TOGGLE);
    assert!(!screen.shows(PANEL));
    screen.close();
}

#[gpui_kit::test]
fn images_are_filtered_by_attributes(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [
        ("0.txt", "1000000"),
        ("1.txt", "1001000"),
        ("3.txt", "0100000"),
        ("4.txt", "1000010"),
        // Too short.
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

    // Nothing matches, and the panel is still there to change that.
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

#[gpui_kit::test]
fn the_panel_tells_how_many_labels_are_read(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", MANY, &[("99.txt", "1000000")]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_without_waiting(&folder);
    screen.tick_until(|screen| screen.shows("scan"));
    screen.tick_until(|screen| !screen.shows("scan"));
    screen.click_without_waiting(TOGGLE);
    screen.tick_until(|screen| screen.shows("attributes-filter-list"));
    screen.click_without_waiting(LABELED);
    screen.tick_until(|screen| screen.label(COUNT).unwrap() == "正在讀取標註 64 / 100");
    screen.assert_label(RESULT, "…");
    assert!(screen.listed().len() > 1);

    screen.cx.run_until_parked();
    screen.assert_label(COUNT, "命中 1");
    assert_eq!(screen.listed(), [99]);
    screen.close();
}
