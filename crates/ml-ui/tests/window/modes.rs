use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::write_last_index;

use crate::common::{MODE_FILE, NEEDS_FILE, Place, Screen};

fn is_chosen(screen: &mut Screen, id: &'static str) -> bool {
    screen.frame(|window, _| window.find(id).checked()) == Some(true)
}

#[gpui_kit::test]
fn asks_for_the_mode(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 2);
    let new = place.image_folder("new", 3);
    fs::write(new.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&old);

    screen.open(&new);
    assert!(screen.shows("mode-picker"));
    assert!(!screen.shows("scan"));
    assert!(!screen.shows("mode-lost"));
    screen.assert_label("mode-needs-file", "Needs a file");
    screen.assert_label("mode-always", "Always");
    assert!(is_chosen(&mut screen, "mode-needs-file"));
    screen.assert_label("mode-reason-needs-file", "建議：has mode.txt");
    assert!(!screen.shows("mode-reason-always"));

    for key in ["ctrl-o", "right"] {
        screen.press(key);
    }
    screen.click("toolbar-left-panel");
    assert!(!screen.cx.did_prompt_for_paths());
    assert!(screen.shows("left-panel"));
    screen.assert_label("canvas-picture", "000.bmp");
    screen.assert_label("toolbar-position", "1 / 2");

    screen.press("enter");
    assert!(!screen.shows("mode-picker"));
    screen.assert_label("toolbar-position", "1 / 3");
    screen.assert_label("fake-panel", NEEDS_FILE);
    screen.press("ctrl-o");
    assert!(screen.cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn switching_the_mode_does_not_scan(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    write_last_index(&folder, 1).unwrap();
    fs::write(folder.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    fs::copy(folder.join("000.bmp"), folder.join("new.bmp")).unwrap();
    screen.click("toolbar-mode");
    assert!(is_chosen(&mut screen, "mode-always"));
    assert!(!screen.shows("mode-reason-always"));
    screen.click("mode-needs-file");
    screen.click("mode-confirm");
    screen.assert_label("fake-panel", NEEDS_FILE);
    screen.assert_label("toolbar-mode", "Needs a file");
    screen.assert_label("canvas-picture", "001.bmp");
    screen.assert_label("toolbar-position", "2 / 3");
    screen.assert_label("thumbnails-count", "3 張");
}
