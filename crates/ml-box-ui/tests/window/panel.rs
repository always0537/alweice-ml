use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext};
use ml_label::REDACT;

use crate::common::{Place, Screen, text};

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
    let tops = [0, 3, 1, 2].map(|index| screen.bounds(row(index)).top());
    assert!(tops.is_sorted_by(|above, below| above < below), "{tops:?}");

    screen.press("right");
    screen.assert_rows(&[], None);
    assert!(!screen.shows(stat(0)));
    screen.close();
}

#[gpui_kit::test]
fn a_row_selects_changes_and_deletes_its_box(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (0, B)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click(row(1));
    screen.assert_rows(&["car", "car"], Some(1));
    screen.press("delete");
    screen.assert_saved("0.txt", Some(&text(&[(0, A)])));
    screen.press("ctrl-z");
    screen.click_at(20.0, 20.0);
    screen.assert_rows(&["car", "car"], Some(0));

    screen.right_click(row(1));
    screen.assert_rows(&["car", "car"], Some(1));
    screen.assert_label("label-menu-class", "更換類別");
    screen.assert_label("label-menu-delete", "刪除");
    screen.click("label-menu-class");
    screen.type_text("bu");
    screen.press("enter");
    screen.assert_rows(&["car", "bus"], Some(1));
    screen.assert_saved("0.txt", Some(&text(&[(0, A), (1, B)])));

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
    screen.press("enter");
    screen.assert_saved("0.txt", None);
    assert!(!screen.is_enabled("labels-clear"));
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));
    screen.press("ctrl-y");
    screen.close();
    assert!(!folder.join("0.txt").exists());
}
