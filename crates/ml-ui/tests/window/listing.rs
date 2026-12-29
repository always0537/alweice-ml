//! A list that does not have every image.

use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{ALWAYS, MODE_FILE, NEEDS_FILE, Place, Screen};

#[gpui_kit::test]
fn only_the_listed_images_are_there(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 120);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.click(("thumbnail", 3_usize));
    screen.log.take();
    screen.log.take_seen();

    screen.list_only(Some(&[1, 3, 5]));
    assert_eq!(screen.listed(), ["001.bmp", "003.bmp", "005.bmp"]);
    screen.assert_label("thumbnails-title", "篩選結果");
    screen.assert_label("thumbnails-count", "3 張 / 120 張");
    screen.assert_label("toolbar-position", "2 / 3");
    screen.assert_label("canvas-picture", "003.bmp");
    assert_eq!(screen.log.take_seen(), [[1, 3, 5]]);
    // The work knows this image already.
    assert!(screen.log.take().is_empty());

    for (key, name, position) in [
        ("right", "005.bmp", "3 / 3"),
        ("right", "005.bmp", "3 / 3"),
        ("home", "001.bmp", "1 / 3"),
        ("left", "001.bmp", "1 / 3"),
        ("right", "003.bmp", "2 / 3"),
        ("end", "005.bmp", "3 / 3"),
    ] {
        screen.press(key);
        screen.assert_label("canvas-picture", name);
        screen.assert_label("toolbar-position", position);
    }
    assert!(screen.is_disabled("toolbar-last"));
    screen.click(("thumbnail", 1_usize));
    screen.assert_label("canvas-picture", "001.bmp");
    assert!(screen.is_disabled("toolbar-first"));

    screen.press("ctrl-f");
    screen.frame(|window, cx| window.input("4", cx));
    assert!(screen.is_disabled("goto-confirm"));
    screen.press("backspace");
    screen.frame(|window, cx| window.input("3", cx));
    screen.press("enter");
    screen.assert_label("canvas-picture", "005.bmp");

    screen.list_only(None);
    screen.assert_label("thumbnails-title", "圖片列表");
    screen.assert_label("thumbnails-count", "120 張");
    screen.assert_label("toolbar-position", "6 / 120");
    assert_eq!(screen.listed()[..2], ["000.bmp", "001.bmp"]);
}

#[gpui_kit::test]
fn an_empty_result_says_so(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.log.take();

    screen.list_only(Some(&[]));
    assert!(!screen.shows("fake-panel"));
    assert!(!screen.shows("canvas-picture"));
    screen.assert_label("toolbar-position", "0 / 0");
    assert!(!screen.shows("canvas-message"));
    screen.assert_label("main-message", "篩選結果為空");
    screen.assert_label("thumbnails-message", "篩選結果為空");

    screen.list_only(None);
    screen.assert_label("fake-panel", ALWAYS);
    screen.assert_label("canvas-picture", "001.bmp");
    // The panel shows this image, because it was the last one the work heard of.
    assert_eq!(screen.log.take(), ["show 1"]);
}

#[gpui_kit::test]
fn the_same_mode_changes_nothing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 120);
    fs::write(folder.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.list_only(Some(&[1, 3]));
    screen.press("end");
    screen.log.take();
    screen.assert_label("toolbar-position", "2 / 2");

    screen.click("toolbar-mode");
    screen.click("mode-confirm");
    assert!(screen.log.take().is_empty());
    assert_eq!(screen.listed(), ["001.bmp", "003.bmp"]);

    screen.click("toolbar-mode");
    screen.click("mode-needs-file");
    screen.click("mode-confirm");
    screen.assert_label("fake-panel", NEEDS_FILE);
    assert_eq!(screen.log.take(), ["start needs-file a", "show 3"]);
    screen.assert_label("toolbar-position", "4 / 120");
    assert_eq!(screen.listed()[..2], ["000.bmp", "001.bmp"]);
}
