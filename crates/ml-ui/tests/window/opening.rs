use std::fs;

use gpui_kit::TestAppContext;
use ml_files::write_last_index;

use crate::common::{ALWAYS, Place, Screen};

const NO_FOLDER: &str = "請先開啟圖片資料夾";
const NO_IMAGES: &str = "資料夾內沒有圖片";

#[gpui_kit::test]
fn starts_without_a_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);

    screen.assert_label("main-message", NO_FOLDER);
    screen.assert_label("thumbnails-message", "尚未開啟資料夾");
    assert!(!screen.shows("toolbar-position"));
    assert!(!screen.shows("toolbar-mode"));
}

#[gpui_kit::test]
fn opens_the_folder_picker(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let mut screen = Screen::start(&place, cx);

    for opened in [false, true] {
        if opened {
            screen.open(&folder);
        }
        for by_key in [true, false] {
            assert!(!screen.cx.did_prompt_for_paths());
            if by_key {
                screen.press("ctrl-o");
            } else {
                screen.click("toolbar-open");
            }
            assert!(screen.cx.did_prompt_for_paths());
            // Only one dialog at a time.
            screen.press("ctrl-o");
            screen.cx.simulate_path_prompt_response(|options| {
                assert!(options.directories && !options.files && !options.multiple);
                None
            });
            screen.cx.run_until_parked();

            assert!(!screen.shows("scan"));
            if opened {
                screen.assert_label("canvas-picture", "000.bmp");
            } else {
                screen.assert_label("main-message", NO_FOLDER);
            }
        }
    }
}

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
fn shows_the_scan_progress(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 3);
    let new = place.known_folder("new", 300);
    let mut screen = Screen::start(&place, cx);
    screen.open(&old);
    // The first button has the focus from here on.
    screen.press("tab");

    screen.choose(&new);
    screen.assert_label("scan", "正在掃描資料夾...");
    let mut found = Vec::new();
    while let Some(text) = screen.label("scan-found") {
        if found.last() != Some(&text) {
            found.push(text);
        }
        screen.click_without_waiting("toolbar-left-panel");
        screen.press_without_waiting("space");
        for key in ["ctrl-o", "ctrl-f", "right", "end"] {
            screen.press_without_waiting(key);
        }
        assert!(screen.shows("left-panel"));
        assert!(!screen.shows("goto"));
        assert!(!screen.cx.did_prompt_for_paths());
        screen.assert_label("toolbar-position", "1 / 3");
        assert!(screen.cx.executor().tick(), "the scan did not end");
    }
    assert_eq!(found.first().unwrap(), "已找到 0 張圖片");
    assert_eq!(found.last().unwrap(), "已找到 300 張圖片");
    screen.assert_label("toolbar-position", "1 / 300");

    // The same keys work again.
    screen.press("space");
    assert!(!screen.shows("left-panel"));
}

#[gpui_kit::test]
fn cancelling_a_scan_keeps_the_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 3);
    let new = place.known_folder("new", 300);
    write_last_index(&old, 1).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&old);

    // Cancels at every step of the way.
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
            // At once, however long the scan still takes to stop.
            assert!(!screen.shows("scan"));
            screen.cx.run_until_parked();
            assert!(!screen.shows("scan"));
            screen.assert_label("canvas-picture", "001.bmp");
            screen.assert_label("toolbar-position", "2 / 3");
        }
    }
    screen.close();
    assert_eq!(place.state().last_folder, Some(old));
}

#[gpui_kit::test]
fn an_empty_folder_shows_a_message(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 3);
    let empty = place.image_folder("empty", 0);
    let mut screen = Screen::start(&place, cx);
    screen.open(&old);

    screen.open(&empty);
    screen.assert_label("main-message", NO_IMAGES);
    screen.assert_label("thumbnails-message", NO_IMAGES);
    screen.assert_label("thumbnails-count", "0 張");
    screen.assert_label("toolbar-position", "0 / 0");
    for id in [
        "mode-picker",
        "toolbar-mode",
        "fake-panel",
        "canvas-picture",
    ] {
        assert!(!screen.shows(id), "{id}");
    }
}

#[gpui_kit::test]
fn explains_a_folder_that_cannot_be_opened(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let missing = place.path("missing");
    let file = place.path("file");
    fs::write(&file, "not a folder").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for (path, problem) in [(&missing, "找不到資料夾"), (&file, "無法讀取資料夾")] {
        screen.open(path);
        assert!(!screen.shows("scan"));
        let expected = format!("{problem}：{}", path.display());
        screen.assert_label("notice-folder", &expected);
        // Notices do not disappear by themselves.
        screen.let_animations_end();
        screen.assert_label("notice-folder", &expected);
        screen.assert_label("canvas-picture", "000.bmp");
    }

    screen.open(&folder);
    screen.let_animations_end();
    assert!(!screen.shows("notice-folder"));
}
