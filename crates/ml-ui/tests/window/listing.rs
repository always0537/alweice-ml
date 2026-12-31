use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen};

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
