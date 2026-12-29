//! What the work of a mode hears from the main window.

use std::fs;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ScrollDelta, TestAppContext, point};
use ml_files::write_last_index;

use crate::common::{ALWAYS, MODE_FILE, NEEDS_FILE, Place, Screen};

#[gpui_kit::test]
fn each_folder_and_mode_gets_its_own_work(cx: &mut TestAppContext) {
    let place = Place::new();
    let a = place.known_folder("a", 3);
    let b = place.known_folder("b", 2);
    let empty = place.image_folder("empty", 0);
    write_last_index(&a, 1).unwrap();
    fs::write(a.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    assert!(screen.log.take().is_empty());

    #[track_caller]
    fn check(screen: &mut Screen, mode: &str, folder: &str, index: usize) {
        let expected = [format!("start {mode} {folder}"), format!("show {index}")];
        assert_eq!(screen.log.take(), expected);
        screen.assert_label("fake-panel", mode);
        screen.assert_label("fake-toolbar", mode);
        screen.click("canvas");
        assert_eq!(screen.log.take(), [format!("mouse_down {mode} {folder}")]);
    }

    screen.open(&a);
    check(&mut screen, ALWAYS, "a", 1);
    let toolbar = screen.bounds("fake-toolbar");
    assert!(toolbar.left() >= screen.bounds("toolbar-info").right());
    assert!(toolbar.right() <= screen.bounds("toolbar-mode").left());

    screen.click("toolbar-mode");
    screen.click("mode-needs-file");
    screen.click("mode-confirm");
    check(&mut screen, NEEDS_FILE, "a", 1);
    // The same mode again is no change.
    screen.click("toolbar-mode");
    screen.click("mode-confirm");
    assert!(screen.log.take().is_empty());

    screen.open(&b);
    check(&mut screen, ALWAYS, "b", 0);
    screen.open(&b);
    check(&mut screen, ALWAYS, "b", 0);

    screen.open(&empty);
    assert!(screen.log.take().is_empty());
    assert!(!screen.shows("fake-panel"));
    assert!(!screen.shows("fake-toolbar"));
}

#[gpui_kit::test]
fn the_work_follows_the_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 5);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.log.take();

    screen.press("right");
    screen.click("toolbar-last");
    screen.click(("thumbnail", 2_usize));
    assert_eq!(screen.log.take(), ["show 1", "show 4", "show 2"]);

    screen.click(("thumbnail", 2_usize));
    screen.press("home");
    screen.press("home");
    screen.press("left");
    assert_eq!(screen.log.take(), ["show 0"]);
}

#[gpui_kit::test]
fn deleted_images_are_read_only(cx: &mut TestAppContext) {
    let place = Place::new();
    for parent in ["a", "b"] {
        place.image_folder(parent, 0);
    }
    let folders = [
        ("a/.deleted", "start always .deleted read-only"),
        ("b/.Deleted", "start always .Deleted read-only"),
        ("a/deleted", "start always deleted"),
    ]
    .map(|(name, start)| (place.known_folder(name, 1), start));
    let mut screen = Screen::start(&place, cx);

    for (folder, start) in folders {
        screen.open(&folder);
        assert_eq!(screen.log.take(), [start, "show 0"]);
    }
}

#[gpui_kit::test]
fn the_fit_button_is_not_the_canvas(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    let fitted = screen.bounds("canvas-picture");
    screen.frame(|window, cx| {
        window.scroll("canvas", ScrollDelta::Lines(point(0.0, 1.0)), cx);
    });
    assert_ne!(screen.bounds("canvas-picture"), fitted);
    screen.log.take();

    screen.click("canvas-fit");
    assert!(screen.log.take().is_empty());
    assert_eq!(screen.bounds("canvas-picture"), fitted);
}

#[gpui_kit::test]
fn the_work_gets_the_keys_first(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    let check = |screen: &mut Screen| {
        screen.log.take_keys();
        let info = screen.shows("canvas-info");
        screen.log.set_takes_i(true);
        screen.press("i");
        assert_eq!(screen.shows("canvas-info"), info);
        screen.log.set_takes_i(false);
        screen.press("i");
        assert_eq!(screen.shows("canvas-info"), !info);
        assert_eq!(screen.log.take_keys(), ["i", "i"]);
    };
    check(&mut screen);
    screen.click("toolbar-next");
    check(&mut screen);
    screen.press("tab");
    check(&mut screen);
}

#[gpui_kit::test]
fn typing_does_not_reach_the_work(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    screen.press("x");

    screen.open(&folder);
    screen.press("ctrl-f");
    assert_eq!(screen.log.take_keys(), ["ctrl-f"]);
    screen.press("x");
    screen.press("escape");

    screen.click("toolbar-mode");
    assert!(screen.shows("mode-picker"));
    screen.press("x");
    screen.press("escape");

    assert!(screen.log.take_keys().is_empty());

    screen.choose(&folder);
    // The key that opened the dialog.
    assert_eq!(screen.log.take_keys(), ["ctrl-o"]);
    screen.press_without_waiting("x");
    assert!(screen.shows("scan"));
    screen.cx.run_until_parked();
    assert!(screen.log.take_keys().is_empty());

    screen.press("x");
    assert_eq!(screen.log.take_keys(), ["x"]);
}
