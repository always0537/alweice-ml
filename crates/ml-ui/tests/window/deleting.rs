//! Moving the current image to `.deleted`.

use std::fs;
use std::path::Path;

use gpui_kit::test::TestEventExt;
use gpui_kit::{MouseButton, TestAppContext};

use crate::common::{MODE_FILE, Place, Screen, hold, own_label, text};

/// Whether the image is in its folder, and whether it is in `.deleted`.
fn places(folder: &Path, name: &str) -> (bool, bool) {
    let deleted = folder.join(".deleted");
    (folder.join(name).exists(), deleted.join(name).exists())
}

const STAYED: (bool, bool) = (true, false);
const MOVED: (bool, bool) = (false, true);

fn lines(text: &str) -> Option<Vec<String>> {
    Some(text.lines().map(str::to_string).collect())
}

#[gpui_kit::test]
fn delete_moves_the_image_and_shows_the_next(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.press("x");
    screen.log.take();

    screen.press("delete");
    assert_eq!(screen.log.take(), ["removed 1", "show 2"]);
    assert_eq!(places(&folder, "001.bmp"), MOVED);
    assert_eq!(places(&folder, "001.txt"), MOVED);
    screen.assert_label("canvas-picture", "002.bmp");
    screen.assert_label("toolbar-position", "2 / 2");
    assert_eq!(screen.listed(), ["000.bmp", "002.bmp"]);
    let labels = screen.labels();
    assert_eq!(labels[1], None);
    assert_eq!(labels[2], lines(&own_label(2)));

    // The edit belongs to the image that is gone.
    screen.press("z");
    screen.close();
    assert_eq!(text(folder.join("000.txt")), Some(own_label(0)));
    assert_eq!(text(folder.join("002.txt")), Some(own_label(2)));
    assert_eq!(places(&folder, "001.txt"), MOVED);
}

#[gpui_kit::test]
fn holding_delete_removes_one_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 5);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press("backspace");
    screen.assert_label("toolbar-position", "1 / 4");
    screen.press("delete");
    for _ in 0..3 {
        screen.repeat("delete");
        screen.repeat("backspace");
    }
    screen.assert_label("toolbar-position", "1 / 3");
    assert_eq!(places(&folder, "000.bmp"), MOVED);
    assert_eq!(places(&folder, "001.bmp"), MOVED);
    assert_eq!(places(&folder, "002.bmp"), STAYED);
}

#[gpui_kit::test]
fn an_unread_label_is_not_lost(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.choose(&folder);
    while !screen.shows("canvas-picture") {
        assert!(screen.cx.executor().tick(), "there is no picture");
    }
    assert_eq!(screen.labels()[0], None, "the label was read first");

    screen.press("delete");
    assert_eq!(places(&folder, "000.bmp"), MOVED);
    let deleted = folder.join(".deleted/000.txt");
    assert_eq!(text(&deleted), Some(own_label(0)));
    assert_eq!(screen.labels()[0], None);
    assert!(!folder.join("000.txt").exists());

    // The pictures ahead were on their way too when it moved.
    screen.click("toolbar-restore");
    screen.assert_label("canvas-picture", "000.bmp");
    assert!(!screen.shows("canvas-message"));
    assert!(screen.shows(("thumbnail-picture", 0_usize)));
    assert_eq!(screen.labels()[0], lines(&own_label(0)));
    screen.close();
    assert_eq!(text(folder.join("000.txt")), Some(own_label(0)));
}

#[gpui_kit::test]
fn the_last_edit_goes_along(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 2);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press_without_waiting("x");
    screen.press("delete");
    let deleted = folder.join(".deleted/000.txt");
    let expected = format!("{}\nedited", own_label(0));
    assert_eq!(text(&deleted).as_ref(), Some(&expected));
    screen.close();
    assert_eq!(places(&folder, "000.txt"), MOVED);
    assert_eq!(text(&deleted), Some(expected));
}

#[gpui_kit::test]
fn a_file_in_use_stops_the_deletion(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    let edited = format!("{}\nedited", own_label(1));

    let in_use = |file: &str| format!("沒有刪除，因為這個檔案搬不動，可能正被其他程式使用：{file}");
    for (file, edits, expected) in [
        ("001.bmp", false, in_use("001.bmp")),
        ("001.txt", false, in_use("001.txt")),
        (
            "001.txt",
            true,
            "標註存不進去，所以沒有刪除圖片：001.txt".to_string(),
        ),
    ] {
        let held = hold(&folder.join(file));
        if edits {
            screen.press("x");
        }
        screen.press("delete");
        screen.assert_label("notice-move", &expected);
        assert!(!screen.shows("moving"));
        assert_eq!(places(&folder, "001.bmp"), STAYED);
        assert_eq!(places(&folder, "001.txt"), STAYED);
        screen.assert_label("toolbar-position", "2 / 3");
        screen.assert_label("canvas-picture", "001.bmp");
        assert!(!screen.shows("canvas-message"));
        assert!(screen.shows(("thumbnail-picture", 1_usize)));
        let label = if edits { &edited } else { &own_label(1) };
        assert_eq!(screen.labels()[1], lines(label));
        drop(held);
    }

    screen.press("x");
    screen.press("delete");
    screen.let_animations_end();
    assert!(!screen.shows("notice-move"));
    let deleted = text(folder.join(".deleted/001.txt"));
    assert_eq!(deleted, Some(format!("{edited}\nedited")));
}

#[gpui_kit::test]
fn the_button_asks_first(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    fs::write(folder.join("001.bmp"), "not an image").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.click("toolbar-delete");
    screen.assert_label(
        "delete-image",
        "確定要刪除「000.bmp」嗎？圖片會移到 .deleted 資料夾，可以用「還原上一次刪除」復原。",
    );
    screen.click("delete-image-cancel");
    assert!(!screen.shows("delete-image"));
    assert_eq!(places(&folder, "000.bmp"), STAYED);

    screen.click("toolbar-delete");
    screen.click("delete-image-confirm");
    assert_eq!(places(&folder, "000.bmp"), MOVED);
    // This one cannot be shown.
    screen.assert_label("canvas-message", "001.bmp\n無法顯示這張圖片");
    screen.click("toolbar-delete");
    screen.press("enter");
    assert_eq!(places(&folder, "001.bmp"), MOVED);
    screen.assert_label("canvas-picture", "002.bmp");

    // The user was asked about another image.
    screen.click("toolbar-delete");
    screen.list_only(Some(&[]));
    screen.click("delete-image-confirm");
    assert!(!screen.shows("delete-image"));
    screen.list_only(None);
    assert_eq!(places(&folder, "002.bmp"), STAYED);
}

#[gpui_kit::test]
fn delete_needs_a_picture_and_the_window(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    fs::write(folder.join("001.bmp"), "not an image").unwrap();
    fs::write(folder.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.choose(&folder);
    while !screen.shows("canvas-message") {
        assert!(screen.cx.executor().tick(), "the folder did not open");
    }
    screen.press("delete");

    for key in ["ctrl-delete", "shift-delete", "ctrl-backspace"] {
        screen.press(key);
    }
    screen.click("toolbar-mode");
    screen.press("delete");
    screen.press("escape");
    // This dialog has a text field with the focus.
    screen.press("ctrl-f");
    screen.press("delete");
    screen.press("backspace");
    screen.press("escape");
    screen.press("right");
    screen.assert_label("canvas-message", "001.bmp\n無法顯示這張圖片");
    screen.press("delete");
    assert!(!folder.join(".deleted").exists());
}

#[gpui_kit::test]
fn nothing_happens_during_a_move(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 5);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    let thumbnail = screen.bounds(("thumbnail", 3_usize)).center();
    let next = screen.bounds("toolbar-next").center();
    screen.log.take_keys();

    screen.press_without_waiting("delete");
    assert!(screen.shows("moving"));
    for key in ["right", "x", "ctrl-o", "delete"] {
        screen.press_without_waiting(key);
    }
    for at in [thumbnail, next] {
        screen.frame(|window, cx| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Left, cx);
            window.pointer_up(at, MouseButton::Left, cx);
        });
    }
    assert!(screen.shows("moving"), "the move ended too early");
    screen.assert_label("toolbar-position", "1 / 5");
    screen.cx.run_until_parked();
    assert!(!screen.cx.did_prompt_for_paths());
    assert_eq!(screen.log.take_keys(), ["delete"]);
    assert!(!screen.shows("moving"));
    screen.assert_label("toolbar-position", "1 / 4");
    screen.assert_label("canvas-picture", "001.bmp");

    screen.press("right");
    screen.click(("thumbnail", 3_usize));
    screen.assert_label("canvas-picture", "003.bmp");
}

#[gpui_kit::test]
fn a_filter_waits_for_the_move(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 5);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");

    // While the image is on its way, the filter takes it for a deleted one.
    let held = hold(&folder.join("001.bmp"));
    screen.press_without_waiting("delete");
    screen.list_only_without_waiting(Some(&[2]));
    screen.list_only_without_waiting(Some(&[0, 4]));
    screen.assert_label("thumbnails-count", "5 張");
    screen.cx.run_until_parked();
    assert_eq!(screen.listed(), ["000.bmp", "001.bmp", "004.bmp"]);
    screen.assert_label("canvas-picture", "001.bmp");

    drop(held);
    screen.press_without_waiting("delete");
    screen.list_only_without_waiting(Some(&[0, 2]));
    screen.cx.run_until_parked();
    assert_eq!(screen.listed(), ["000.bmp", "002.bmp"]);
    assert_eq!(places(&folder, "001.bmp"), MOVED);

    screen.click_without_waiting("toolbar-restore");
    screen.list_only_without_waiting(Some(&[0, 3]));
    screen.cx.run_until_parked();
    assert_eq!(screen.listed(), ["000.bmp", "001.bmp", "003.bmp"]);
    screen.assert_label("canvas-picture", "001.bmp");
}

#[gpui_kit::test]
fn closing_waits_for_the_move(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press_without_waiting("delete");
    assert!(!screen.try_to_close());
    assert!(!screen.is_gone());
    screen.cx.run_until_parked();
    assert!(screen.is_gone());
    assert_eq!(places(&folder, "000.bmp"), MOVED);
}

#[gpui_kit::test]
fn failed_saves_are_asked_about_after_the_move(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let _held = hold(&folder.join("000.txt"));
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("x");
    screen.press("right");

    screen.press_without_waiting("delete");
    assert!(!screen.try_to_close());
    assert!(!screen.shows("unsaved"));
    screen.cx.run_until_parked();
    assert_eq!(places(&folder, "001.bmp"), MOVED);
    screen.assert_label("unsaved", "000.txt");
    assert!(!screen.is_gone());
}

#[gpui_kit::test]
fn the_last_image_can_be_deleted(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("end");

    screen.press("delete");
    screen.assert_label("canvas-picture", "000.bmp");
    screen.press("delete");
    screen.assert_label("main-message", "資料夾內沒有圖片");
    screen.assert_label("thumbnails-message", "資料夾內沒有圖片");
    screen.assert_label("toolbar-position", "0 / 0");
    assert!(screen.is_disabled("toolbar-delete"));

    assert!(!screen.is_disabled("toolbar-restore"));
    screen.click("toolbar-restore");
    screen.assert_label("canvas-picture", "000.bmp");
    screen.assert_label("toolbar-position", "1 / 1");
    assert!(screen.shows("fake-panel"));
}

#[gpui_kit::test]
fn another_mode_does_not_bring_it_back(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    fs::write(folder.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.press("delete");
    screen.log.take();

    screen.click("toolbar-mode");
    screen.click("mode-needs-file");
    screen.click("mode-confirm");
    let expected = ["start needs-file a without [1]", "show 2"];
    assert_eq!(screen.log.take(), expected);
    assert_eq!(screen.listed(), ["000.bmp", "002.bmp"]);
    let labels = screen.labels();
    assert_eq!(labels, [lines(&own_label(0)), None, lines(&own_label(2))]);
}
