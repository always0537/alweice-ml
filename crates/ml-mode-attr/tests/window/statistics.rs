//! The number of images in the toolbar and what is behind it.

use std::fs;
use std::path::Path;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen};

const TOTAL: &str = "attributes-total";

#[gpui_kit::test]
fn the_statistics_list_every_plate(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = [("0.txt", "1001100"), ("1.txt", "1000100"), ("2.txt", "100")];
    let folder = place.image_folder("a", 4, &labels);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label(TOTAL, "4 張圖片");
    screen.press("end");
    screen.press("delete");
    screen.assert_label(TOTAL, "3 張圖片");

    screen.click(TOTAL);
    for (id, text) in [
        ("statistics-images", "圖片總數 3"),
        ("statistics-total", "紀錄總數 5"),
        ("statistics-rate", "圖片 / 小時 —"),
        (
            "statistics-uncounted",
            "1 張圖有內容沒有算進去：不是這個模式的格式、讀不到，或有不能顯示的行。",
        ),
    ] {
        screen.assert_label(id, text);
    }
    for (group, heading, pie) in [
        (0_usize, "GENDER SINGLE 已選圖片 2", Some("MALE 100.0%")),
        (1, "TOP MULTI 勾選次數 3", Some("WHITE 33.3%、OTHER 66.7%")),
        (2, "AGE SINGLE 已選圖片 0", None),
    ] {
        screen.assert_label(("statistics-group", group), heading);
        assert_eq!(screen.label(("statistics-pie", group)).as_deref(), pie);
    }
    screen.assert_label(("statistics-no-data", 2_usize), "無數據");
    for (row, text) in [
        (0_usize, "MALE 2 100.0%"),
        (1, "FEMALE 0 0.0%"),
        (1000, "255,0,0 0 0.0%"),
        (1002, "OTHER 2 66.7%"),
        (2001, "OLD 0 0.0%"),
    ] {
        screen.assert_label(("statistics-row", row), text);
    }
    screen.press("escape");
    screen.close();
}

#[gpui_kit::test]
fn images_are_counted_without_plates(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 3, &[]);
    let break_plates = |root: &Path| fs::write(root.join("plate.names"), "").unwrap();
    let mut screen = Screen::open_after(break_plates, &place, &folder, cx);
    screen.assert_label(TOTAL, "3 張圖片");
    assert!(!screen.is_enabled(TOTAL));
    screen.press("delete");
    screen.assert_label(TOTAL, "2 張圖片");
    screen.click("toolbar-restore");
    screen.assert_label(TOTAL, "3 張圖片");
    screen.close();
}
