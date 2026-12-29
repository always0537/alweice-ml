//! Looking at the deleted images of a folder.

use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::{read_last_index, write_last_index};

use crate::common::{
    ALWAYS, MOVED, Place, STAYED, Screen, bmp, hold, lines, own_label, places, text,
};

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

#[gpui_kit::test]
fn images_restored_in_the_trash_are_listed(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 5);
    place.fill_trash(&folder, &["002-old"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.press("delete");
    screen.press("right");
    screen.press("delete");
    screen.press("left");
    screen.press("left");
    screen.assert_label("canvas-picture", "000.bmp");

    screen.click("toolbar-trash");
    assert_eq!(screen.listed(), ["001.bmp", "002-old.bmp", "003.bmp"]);
    screen.press("end");
    screen.click("canvas-restore");
    assert_eq!(places(&folder, "003.bmp"), STAYED);
    assert_eq!(places(&folder, "003.txt"), STAYED);
    screen.assert_label("canvas-picture", "002-old.bmp");
    screen.assert_label("toolbar-position", "2 / 2");
    screen.click("canvas-restore");
    assert_eq!(places(&folder, "002-old.bmp"), STAYED);
    assert_eq!(screen.listed(), ["001.bmp"]);
    screen.log.take();

    screen.click("toolbar-trash");
    assert_eq!(screen.log.take(), ["returned 3", "added 6", "show 0"]);
    // In the order of the paths: `-` comes before `.`.
    let expected = ["000.bmp", "002-old.bmp", "002.bmp", "003.bmp", "004.bmp"];
    assert_eq!(screen.listed(), expected);
    screen.assert_label("canvas-picture", "000.bmp");
    screen.assert_label("toolbar-position", "1 / 5");
    let labels = screen.labels();
    assert_eq!(labels[3], lines(&own_label(3)));
    assert_eq!(labels[5], lines("always 002-old"));
    for index in [3_usize, 5] {
        assert!(screen.shows(("thumbnail-picture", index)), "{index}");
    }

    // 003 is back already.
    screen.click("toolbar-restore");
    screen.assert_label("canvas-picture", "001.bmp");
    assert!(screen.is_disabled("toolbar-restore"));
}

#[gpui_kit::test]
fn an_older_image_with_the_same_name(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 2);
    place.fill_trash(&folder, &["000"]);
    fs::write(folder.join(".deleted/000.bmp"), bmp(20, 60)).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    // This one gets another name there.
    screen.press("delete");

    screen.click("toolbar-trash");
    assert_eq!(screen.listed(), ["000.bmp", "000.deleted-2.bmp"]);
    screen.click("canvas-restore");
    screen.click("toolbar-trash");
    screen.press("home");
    screen.press("i");
    let info = screen.label("canvas-info").unwrap();
    // 60 rows of 20 pixels of 3 bytes and a header of 54 bytes. The other image has
    // 2.4 KB.
    assert!(info.starts_with("000.bmp\n20 × 60 px\n3.6 KB"), "{info}");
    let details = screen.frame(|window, _| {
        let item = window.find(("thumbnail", 0_usize));
        item.description().unwrap().to_string()
    });
    assert_eq!(details, "000.bmp\n20 × 60\n3.6 KB");
    assert_eq!(screen.labels()[0], lines("always 000"));

    // The other one cannot go back now, and that must not lock this one.
    screen.click("toolbar-restore");
    assert!(screen.shows("notice-move"));
    screen.press("x");
    assert_eq!(screen.labels()[0], lines("always 000\nedited"));
}

#[gpui_kit::test]
fn closing_in_the_trash_keeps_the_position(cx: &mut TestAppContext) {
    let place = Place::new();
    let other = place.known_folder("other", 1);
    // An old image that comes before the current one moves it by one.
    let prepare = |name: &str| {
        let folder = place.known_folder(name, 3);
        place.fill_trash(&folder, &["000-old"]);
        write_last_index(&folder, 1).unwrap();
        folder
    };
    let [same, another, closed] = ["same", "another", "closed"].map(prepare);
    let mut screen = Screen::start(&place, cx);
    let restore = |screen: &mut Screen| {
        screen.assert_label("canvas-picture", "001.bmp");
        screen.click("toolbar-trash");
        screen.click("canvas-restore");
    };

    screen.open(&same);
    restore(&mut screen);
    screen.open(&same);
    screen.assert_label("canvas-picture", "001.bmp");
    screen.assert_label("toolbar-position", "3 / 4");
    assert!(!is_in_trash(&mut screen));

    screen.open(&another);
    restore(&mut screen);
    screen.open(&other);
    assert!(!is_in_trash(&mut screen));

    screen.open(&closed);
    restore(&mut screen);
    screen.close();
    for folder in [same, another, closed] {
        assert_eq!(read_last_index(&folder), 2, "{}", folder.display());
    }
}

#[gpui_kit::test]
fn quitting_in_the_trash_keeps_the_position(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    place.fill_trash(&folder, &["000-old"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.click("toolbar-trash");
    screen.click("canvas-restore");

    let _view = screen.log.main_view();
    screen.cx.quit();
    assert_eq!(read_last_index(&folder), 2);
}

#[gpui_kit::test]
fn a_folder_with_only_deleted_images(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 0);
    place.fill_trash(&folder, &["1", "2"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.assert_label("main-message", "資料夾內沒有圖片");

    screen.click("toolbar-trash");
    screen.assert_label("canvas-picture", "1.bmp");
    assert!(screen.shows("right-panel"));
    assert!(!screen.shows("fake-panel"));
    screen.click("canvas-restore");
    screen.assert_label("canvas-picture", "2.bmp");

    screen.click("toolbar-trash");
    assert!(screen.shows("mode-picker"));
    screen.press("escape");
    assert!(!is_in_trash(&mut screen));
    screen.assert_label("main-message", "資料夾內沒有圖片");
    assert!(!screen.shows("canvas-picture"));

    screen.click("toolbar-trash");
    screen.click("canvas-restore");
    screen.click("toolbar-trash");
    screen.press("enter");
    screen.assert_label("fake-panel", ALWAYS);
    assert_eq!(screen.listed(), ["1.bmp", "2.bmp"]);
}

#[gpui_kit::test]
fn an_opened_deleted_folder_can_restore(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    place.fill_trash(&folder, &["1", "2"]);
    let trash = folder.join(".deleted");
    place.remember_mode(&trash, ALWAYS);
    let mut screen = Screen::start(&place, cx);
    screen.open(&trash);
    assert_eq!(tools(&mut screen), ["toolbar-mode"]);
    let [restore, fit] = ["canvas-restore", "canvas-fit"].map(|id| screen.bounds(id));
    assert!(restore.right() <= fit.left());

    screen.press("delete");
    assert_eq!(screen.listed(), ["1.bmp", "2.bmp"]);
    screen.click("canvas-restore");
    assert_eq!(places(&folder, "1.bmp"), STAYED);
    assert_eq!(places(&folder, "1.txt"), STAYED);
    assert_eq!(screen.listed(), ["2.bmp"]);
    screen.close();
    assert!(!trash.join(".labeler.conf").exists());
}

#[gpui_kit::test]
fn closing_waits_for_a_restore_in_the_trash(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    place.fill_trash(&folder, &["000-old"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.click("toolbar-trash");

    screen.click_without_waiting("canvas-restore");
    assert!(!screen.try_to_close());
    assert!(is_in_trash(&mut screen));
    screen.cx.run_until_parked();
    assert!(screen.is_gone());
    assert_eq!(places(&folder, "000-old.bmp"), STAYED);
    assert_eq!(read_last_index(&folder), 2);
}

#[gpui_kit::test]
fn an_image_in_use_stays_in_the_trash(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    place.fill_trash(&folder, &["000-old"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.click("toolbar-trash");

    let _held = hold(&folder.join(".deleted/000-old.bmp"));
    screen.click("canvas-restore");
    screen.assert_label(
        "notice-move",
        "沒有還原，因為這個檔案搬不動，可能不見了或正被其他程式使用：.deleted\\000-old.bmp",
    );
    assert_eq!(places(&folder, "000-old.bmp"), MOVED);
    assert_eq!(places(&folder, "000-old.txt"), MOVED);
    screen.assert_label("canvas-picture", "000-old.bmp");
    assert!(!screen.shows("canvas-message"));
    assert_eq!(screen.labels(), [lines("always 000-old")]);
}
