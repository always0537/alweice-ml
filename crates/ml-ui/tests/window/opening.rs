use gpui_kit::TestAppContext;
use ml_files::write_last_index;

use crate::common::{ALWAYS, Place, Screen};

const NO_FOLDER: &str = "請先開啟圖片資料夾";

#[gpui_kit::test]
fn opens_a_known_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    write_last_index(&folder, 1).unwrap();
    let mut screen = Screen::start(&place, cx);

    screen.open(&folder);
    screen.assert_label("canvas-picture", "001.bmp");
    screen.assert_label("thumbnails-count", "3 張");
    screen.assert_label("toolbar-position", "2 / 3");
    screen.assert_label("toolbar-mode", "Always");
    screen.assert_label("fake-panel", ALWAYS);
    for id in ["scan", "main-message", "thumbnails-message"] {
        assert!(!screen.shows(id), "{id}");
    }
}

#[gpui_kit::test]
fn cancelling_a_scan_keeps_the_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 3);
    let new = place.known_folder("new", 300);
    write_last_index(&old, 1).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&old);

    for by_key in [true, false] {
        for step in 0.. {
            screen.choose(&new);
            for _ in 0..step {
                screen.cx.executor().tick();
            }
            if !screen.shows("scan") {
                assert!(step > 3, "the scan ended after {step} steps");
                screen.cx.run_until_parked();
                screen.open(&old);
                break;
            }
            if by_key {
                screen.press_without_waiting("escape");
            } else {
                screen.click_without_waiting("scan-cancel");
            }
            assert!(!screen.shows("scan"));
            screen.cx.run_until_parked();
            assert!(!screen.shows("scan"));
            screen.assert_label("canvas-picture", "001.bmp");
            screen.assert_label("toolbar-position", "2 / 3");
        }
    }
    screen.close();
    assert_eq!(place.state().last_folder.as_ref(), Some(&old));

    let mut screen = Screen::start_without_waiting(&place, cx);
    assert!(screen.shows("scan"));
    screen.press("escape");
    assert!(!screen.shows("scan"));
    screen.assert_label("main-message", NO_FOLDER);
    screen.close();
    assert_eq!(place.state().last_folder, Some(old));
}
