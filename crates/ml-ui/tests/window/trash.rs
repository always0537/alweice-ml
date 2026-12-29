//! Looking at the deleted images of a folder.

use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen, own_label, text};

const NO_DELETED_IMAGES: &str = "沒有刪除的圖片";

/// The buttons that are there only sometimes.
fn tools(screen: &mut Screen) -> Vec<&'static str> {
    let ids = [
        "toolbar-delete",
        "toolbar-restore",
        "toolbar-trash",
        "toolbar-mode",
    ];
    ids.into_iter().filter(|id| screen.shows(*id)).collect()
}

fn is_in_trash(screen: &mut Screen) -> bool {
    screen.frame(|window, _| window.find("toolbar-trash").checked()) == Some(true)
}

#[gpui_kit::test]
fn the_trash_leaves_the_folder_alone(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 6);
    place.fill_trash(&folder, &["old-1", "old-2"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.list_only(Some(&[1, 3, 5]));
    screen.press("right");
    screen.press("x");
    assert!(!is_in_trash(&mut screen));
    screen.log.take();

    screen.click("toolbar-trash");
    assert!(is_in_trash(&mut screen));
    screen.assert_label("toolbar-trash", "離開 .deleted 檢視");
    assert_eq!(tools(&mut screen), ["toolbar-trash"]);
    // The files of the mode are in the folder itself.
    assert_eq!(screen.log.take(), ["start always a read-only", "show 0"]);
    assert_eq!(screen.listed(), ["old-1.bmp", "old-2.bmp"]);
    screen.assert_label("canvas-picture", "old-1.bmp");
    screen.press("right");
    screen.assert_label("canvas-picture", "old-2.bmp");
    screen.assert_label("toolbar-position", "2 / 2");
    screen.press("x");
    screen.press("delete");
    screen.assert_label("toolbar-position", "2 / 2");
    screen.log.take();

    screen.click("toolbar-trash");
    assert!(!is_in_trash(&mut screen));
    assert_eq!(screen.log.take(), ["show 3"]);
    screen.assert_label("canvas-picture", "003.bmp");
    screen.assert_label("toolbar-position", "2 / 3");
    assert_eq!(screen.listed(), ["001.bmp", "003.bmp", "005.bmp"]);
    assert_eq!(tools(&mut screen).len(), 4);
    screen.click("canvas");
    assert_eq!(screen.log.take(), ["mouse_down always a"]);
    screen.press("z");
    screen.close();
    assert_eq!(text(folder.join("003.txt")), Some(own_label(3)));
    let old = text(folder.join(".deleted/old-2.txt"));
    assert_eq!(old.as_deref(), Some("always old-2"));
}

#[gpui_kit::test]
fn the_folder_goes_on_during_the_trash(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 400);
    place.fill_trash(&folder, &["old"]);
    let mut screen = Screen::start(&place, cx);
    screen.choose(&folder);
    while !screen.shows("fake-panel") {
        assert!(screen.cx.executor().tick(), "the work did not start");
    }
    let outside = screen.log.seat();
    screen.click_without_waiting("toolbar-trash");
    while !is_in_trash(&mut screen) {
        assert!(screen.cx.executor().tick(), "the trash did not open");
    }
    let is_unread = |screen: &mut Screen| {
        let labels = outside.read_with(screen.cx, |seat, cx| seat.labels(cx));
        labels.iter().any(Option::is_none)
    };
    assert!(is_unread(&mut screen), "the labels were read too early");

    screen.cx.run_until_parked();
    assert!(!is_unread(&mut screen));
    outside.update(screen.cx, |seat, cx| {
        seat.list_only(Some(vec![2, 4]), cx);
    });
    screen.cx.run_until_parked();
    assert_eq!(screen.listed(), ["old.bmp"]);
    screen.assert_label("toolbar-position", "1 / 1");

    screen.click("toolbar-trash");
    assert_eq!(screen.listed(), ["002.bmp", "004.bmp"]);
    screen.assert_label("canvas-picture", "002.bmp");
}

#[gpui_kit::test]
fn an_empty_trash_can_be_opened(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let trash = folder.join(".deleted");
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.log.take();

    for exists in [false, true] {
        if exists {
            fs::create_dir(&trash).unwrap();
        }
        screen.click("toolbar-trash");
        screen.assert_label("main-message", NO_DELETED_IMAGES);
        screen.assert_label("thumbnails-message", NO_DELETED_IMAGES);
        screen.assert_label("toolbar-position", "0 / 0");
        assert!(!screen.shows("fake-panel"));
        screen.click("toolbar-trash");
        screen.assert_label("canvas-picture", "001.bmp");
    }
    assert_eq!(screen.log.take(), ["show 1", "show 1"]);

    // A file cannot be listed.
    fs::remove_dir(&trash).unwrap();
    fs::write(&trash, "").unwrap();
    screen.click("toolbar-trash");
    let expected = format!("無法讀取資料夾：{}", trash.display());
    screen.assert_label("notice-folder", &expected);
    assert!(!is_in_trash(&mut screen));

    for by_key in [true, false] {
        screen.click_without_waiting("toolbar-trash");
        assert!(screen.shows("scan"));
        if by_key {
            screen.press("escape");
        } else {
            screen.click("scan-cancel");
        }
        assert!(!is_in_trash(&mut screen));
        screen.assert_label("canvas-picture", "001.bmp");
    }
    assert!(screen.log.take().is_empty());

    screen.click_without_waiting("toolbar-trash");
    assert!(screen.shows("scan"));
    screen.close();
}
