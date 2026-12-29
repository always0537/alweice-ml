use std::fs;

use gpui_kit::TestAppContext;
use ml_files::write_last_index;

use crate::common::{ALWAYS, Place, Screen};

#[gpui_kit::test]
fn reopens_where_it_was(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    write_last_index(&folder, 2).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.close();

    let mut screen = Screen::start_without_waiting(&place, cx);
    assert!(screen.shows("scan"));
    screen.cx.run_until_parked();
    assert!(!screen.shows("scan"));
    assert!(!screen.shows("mode-picker"));
    screen.assert_label("canvas-picture", "002.bmp");
    screen.assert_label("fake-panel", ALWAYS);
}

#[gpui_kit::test]
fn reopening_can_be_cancelled(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.close();

    let mut screen = Screen::start_without_waiting(&place, cx);
    screen.press("escape");
    assert!(!screen.shows("scan"));
    screen.assert_label("main-message", "請先開啟圖片資料夾");
    screen.close();
    assert_eq!(place.state().last_folder, Some(folder));
}

#[gpui_kit::test]
fn explains_a_missing_last_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let gone = place.known_folder("gone", 1);
    let other = place.known_folder("other", 2);
    let mut screen = Screen::start(&place, cx);
    screen.open(&gone);
    screen.close();
    fs::remove_dir_all(&gone).unwrap();

    let mut screen = Screen::start(&place, cx);
    screen.assert_label(
        "notice-folder",
        &format!("找不到資料夾：{}", gone.display()),
    );
    screen.assert_label("main-message", "請先開啟圖片資料夾");
    screen.open(&other);
    screen.assert_label("canvas-picture", "000.bmp");
}
