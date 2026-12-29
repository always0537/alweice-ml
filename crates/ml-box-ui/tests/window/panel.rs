use std::fs;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext, px};
use ml_label::REDACT;

use crate::common::{Place, Screen, label_files, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];
const C: [f64; 4] = [10.0, 40.0, 30.0, 60.0];

const NAMES: (&str, &str) = ("class.name", "car\nbus\n");

fn row(index: usize) -> ElementId {
    ("label-row", index).into()
}

fn stat(class: u32) -> ElementId {
    ("label-stat", class).into()
}

impl Screen<'_> {
    /// The rows of the first boxes, and which one is selected.
    fn rows(&mut self) -> (Vec<String>, Option<usize>) {
        self.frame(|window, _| {
            let rows: Vec<_> = (0..9)
                .map_while(|index| window.try_find(row(index)))
                .collect();
            let names = rows.iter().map(|row| row.label().unwrap().to_string());
            let selected = rows.iter().position(|row| row.selected() == Some(true));
            (names.collect(), selected)
        })
    }

    #[track_caller]
    fn assert_rows(&mut self, names: &[&str], selected: Option<usize>) {
        let (actual, actual_selected) = self.rows();
        assert_eq!(actual, names);
        assert_eq!(actual_selected, selected);
    }
}

#[gpui_kit::test]
fn the_panel_lists_the_boxes(cx: &mut TestAppContext) {
    let place = Place::new();
    let almost_a = [10.0, 10.0, 30.0, 29.0];
    let labels = text(&[(7, A), (REDACT, B), (0, C), (7, almost_a)]);
    let folder = place.image_folder("a", 2, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.assert_rows(&["#7", "REDACT", "car", "#7"], None);
    screen.assert_label("labels-count", "3 個物件");
    screen.assert_label(stat(0), "car 1");
    screen.assert_label(stat(7), "#7 2");
    assert!(screen.bounds(stat(0)).top() < screen.bounds(stat(7)).top());
    assert!(!screen.shows(stat(REDACT)));
    let overlaps = [0_usize, 1, 2, 3].map(|index| screen.shows(("label-overlap", index)));
    assert_eq!(overlaps, [true, false, false, true]);

    screen.press("right");
    screen.assert_rows(&[], None);
    assert!(!screen.shows(stat(0)));
    screen.close();
}

#[gpui_kit::test]
fn a_click_on_a_row_selects_the_box(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (1, B), (0, C)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click(row(1));
    screen.assert_rows(&["car", "bus", "car"], Some(1));
    screen.press("delete");
    screen.assert_saved("0.txt", Some(&text(&[(0, A), (0, C)])));
    screen.assert_rows(&["car", "car"], None);

    screen.click_at(20.0, 50.0);
    screen.assert_rows(&["car", "car"], Some(1));
    screen.close();
}

#[gpui_kit::test]
fn the_row_and_the_box_under_the_mouse_are_marked(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (1, B)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);
    let marked =
        |screen: &mut Screen| (0..2_usize).find(|index| screen.shows(("label-hover", *index)));

    for index in [0, 1] {
        screen.hover(row(index));
        assert_eq!(marked(&mut screen), Some(index));
    }
    screen.hover("labels-count");
    assert_eq!(marked(&mut screen), None);
    screen.move_to(60.0, 20.0);
    assert_eq!(marked(&mut screen), Some(1));
    screen.hover(row(0));
    assert_eq!(marked(&mut screen), Some(0));
    screen.close();
}

#[gpui_kit::test]
fn the_row_menu_changes_and_deletes(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (0, B)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.right_click(row(1));
    screen.assert_rows(&["car", "car"], Some(1));
    screen.assert_label("label-menu-class", "更換類別");
    screen.assert_label("label-menu-delete", "刪除");
    screen.click("label-menu-class");
    // It has the focus, and not the list.
    screen.type_text("bu");
    screen.press("enter");
    screen.assert_rows(&["car", "bus"], Some(1));
    screen.assert_saved("0.txt", Some(&text(&[(0, A), (1, B)])));

    // The focus went back to where it was before the menu.
    screen.press("escape");
    screen.assert_rows(&["car", "bus"], None);
    screen.right_click(row(0));
    screen.click("label-menu-delete");
    screen.assert_rows(&["bus"], None);
    screen.press("ctrl-z");
    screen.assert_rows(&["car", "bus"], None);
    screen.close();
}

#[gpui_kit::test]
fn the_list_scrolls_to_the_selected_box(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A); 60]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);
    let is_visible = |screen: &mut Screen, index| {
        screen.frame(|window, _| window.try_find(row(index)).is_some_and(|row| row.visible()))
    };
    assert!(!is_visible(&mut screen, 59));

    screen.press("up");
    assert!(is_visible(&mut screen, 59));
    assert!(!is_visible(&mut screen, 0));
    screen.press("down");
    assert!(is_visible(&mut screen, 0));

    let top = screen.bounds(row(0)).top();
    for _ in 0..40 {
        screen.press("down");
    }
    assert!(is_visible(&mut screen, 40));
    // Only as far as it has to.
    assert!(screen.bounds(row(40)).top() > top + px(100.0));
    screen.close();
}

#[gpui_kit::test]
fn clearing_asks_first(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (REDACT, B)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.assert_label("labels-clear", "清除全部標註 (U)");
    screen.click("labels-clear");
    screen.assert_label(
        "clear",
        "確定要刪除此圖片的所有標註框嗎？可以用復原 (Ctrl+Z) 救回。",
    );
    screen.click("clear-cancel");
    assert!(!screen.shows("clear"));
    screen.assert_saved("0.txt", Some(&labels));

    screen.click("labels-clear");
    screen.click("clear-confirm");
    screen.assert_saved("0.txt", None);
    assert!(!screen.is_enabled("labels-clear"));
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));
    screen.press("ctrl-y");
    screen.close();
    assert!(!folder.join("0.txt").exists());
}

#[gpui_kit::test]
fn the_panel_says_when_there_is_no_list(cx: &mut TestAppContext) {
    let place = Place::new();
    let first = place.image_folder("a", 1, &[]);
    let second = place.image_folder("b", 1, &[("0.txt", &text(&[(0, A)]))]);
    let mut screen = Screen::open(&place, &first, cx);
    screen.assert_label("labels-message", "此圖片尚無標註");
    assert!(!screen.is_enabled("labels-clear"));

    screen.open_folder(&second);
    screen.frame(|window, cx| window.click("mode-confirm", cx));
    // The work of the first folder is still there at first.
    let mut seen = Vec::new();
    loop {
        let label = screen.frame(|window, _| {
            let message = window.try_find("labels-message")?;
            Some(message.label()?.to_string())
        });
        if seen.last() != Some(&label) {
            seen.push(label);
        }
        if !screen.cx.executor().tick() {
            break;
        }
    }
    assert_eq!(seen.last(), Some(&None));
    assert!(seen.contains(&Some("讀取中…".to_string())), "{seen:?}");
    screen.assert_rows(&["#0"], None);
    screen.close();
}

/// The list is there, but neither the menu nor the button that clears.
#[gpui_kit::test]
fn locked_boxes_can_only_be_looked_at(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (1, B)]);
    let broken = place.image_folder("a", 1, &[("0.txt", &labels)]);
    fs::write(broken.join("0.bmp"), "not an image").unwrap();
    let deleted = place.image_folder(".deleted", 1, &[("0.txt", &labels)]);
    let before = (label_files(&broken), label_files(&deleted));

    let check = |screen: &mut Screen| {
        screen.assert_label("labels-count", "2 個物件");
        assert!(!screen.shows("labels-message"));
        assert!(!screen.is_enabled("labels-clear"));
        screen.right_click(row(1));
        assert!(!screen.shows("label-menu-class"));
        assert!(!screen.shows("label-menu-delete"));
        screen.assert_rows(&["#0", "#1"], Some(1));
        screen.press("delete");
    };
    let mut screen = Screen::open(&place, &broken, cx);
    check(&mut screen);
    assert!(!screen.shows("labels-read-only"));
    screen.open_folder(&deleted);
    screen.click("mode-confirm");
    check(&mut screen);
    screen.assert_label(
        "labels-read-only",
        "這是已刪除圖片的資料夾，只能看，不能編輯。",
    );
    screen.close();
    assert_eq!((label_files(&broken), label_files(&deleted)), before);
}
