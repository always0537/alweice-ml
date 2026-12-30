use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ScrollDelta, TestAppContext, point};
use ml_files::read_last_index;

use crate::common::{Place, Screen};

/// Checks the picture, the position and which buttons are off. `number` counts
/// from 1.
#[track_caller]
fn assert_at(screen: &mut Screen, number: usize, total: usize) {
    screen.assert_label("canvas-picture", &format!("{:03}.bmp", number - 1));
    screen.assert_label("toolbar-position", &format!("{number} / {total}"));
    for (id, off) in [
        ("toolbar-first", number == 1),
        ("toolbar-previous", number == 1),
        ("toolbar-next", number == total),
        ("toolbar-last", number == total),
    ] {
        assert_eq!(is_disabled(screen, id), off, "{id}");
    }
}

fn is_disabled(screen: &mut Screen, id: &'static str) -> bool {
    screen.frame(|window, _| window.find(id).disabled()) == Some(true)
}

#[gpui_kit::test]
fn moves_between_images(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 4);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    assert_at(&mut screen, 1, 4);
    // The keys also work while a button has the focus.
    screen.press("tab");

    for (key, number) in [
        ("left", 1),
        ("home", 1),
        ("right", 2),
        ("shift-right", 3),
        ("shift-left", 2),
        ("left", 1),
        ("end", 4),
        ("right", 4),
        ("end", 4),
        ("home", 1),
    ] {
        screen.press(key);
        assert_at(&mut screen, number, 4);
    }
    for (button, number) in [
        ("toolbar-next", 2),
        ("toolbar-last", 4),
        ("toolbar-last", 4),
        ("toolbar-previous", 3),
        ("toolbar-first", 1),
        ("toolbar-first", 1),
    ] {
        screen.click(button);
        assert_at(&mut screen, number, 4);
    }
}

#[gpui_kit::test]
fn nothing_moves_without_images(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 0);
    let mut screen = Screen::start(&place, cx);
    screen.press("ctrl-f");
    assert!(!screen.shows("goto"));

    screen.open(&folder);
    for id in [
        "toolbar-first",
        "toolbar-previous",
        "toolbar-next",
        "toolbar-last",
        "toolbar-goto",
    ] {
        assert!(is_disabled(&mut screen, id), "{id}");
    }
    for key in ["right", "end", "ctrl-f"] {
        screen.press(key);
    }
    assert!(!screen.shows("goto"));
    assert!(!screen.shows("canvas-fit"));
    screen.assert_label("toolbar-position", "0 / 0");
}

#[gpui_kit::test]
fn goes_to_an_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 5);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.press("ctrl-f");
    let input = screen.frame(|window, _| window.find("goto-input"));
    assert_eq!(input.focused(), Some(true));
    assert_eq!(input.placeholder(), Some("1 – 5"));
    // Which texts count is up to a unit test.
    screen.frame(|window, cx| window.input("6", cx));
    assert!(is_disabled(&mut screen, "goto-confirm"));
    screen.press("enter");
    assert!(screen.shows("goto"));
    // These belong to the text here.
    for key in ["home", "right", "ctrl-o"] {
        screen.press(key);
    }
    assert!(!screen.cx.did_prompt_for_paths());
    assert_at(&mut screen, 1, 5);

    screen.press("ctrl-a");
    screen.frame(|window, cx| window.input("3", cx));
    assert!(!is_disabled(&mut screen, "goto-confirm"));
    screen.press("enter");
    assert!(!screen.shows("goto"));
    assert_at(&mut screen, 3, 5);
    // The keys work again at once.
    screen.press("right");
    assert_at(&mut screen, 4, 5);

    screen.click("toolbar-goto");
    screen.frame(|window, cx| window.input("5", cx));
    screen.click("goto-confirm");
    assert!(!screen.shows("goto"));
    assert_at(&mut screen, 5, 5);

    for by_key in [true, false] {
        screen.press("ctrl-f");
        screen.frame(|window, cx| window.input("1", cx));
        if by_key {
            screen.press("escape");
        } else {
            screen.click("goto-cancel");
        }
        assert!(!screen.shows("goto"));
        assert_at(&mut screen, 5, 5);
    }
}

#[gpui_kit::test]
fn controls_the_canvas(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for (key, shown) in [("i", true), ("shift-i", false)] {
        screen.press(key);
        assert_eq!(screen.shows("canvas-info"), shown);
    }
    screen.click("toolbar-info");
    for (key, percent) in [
        ("]", 110),
        ("ctrl-alt-9->]", 120),
        ("ctrl-alt-9", 120),
        ("[", 110),
    ] {
        screen.press(key);
        let info = screen.label("canvas-info").unwrap();
        assert!(info.ends_with(&format!("亮度 {percent}%")), "{info}");
    }

    let fitted = screen.bounds("canvas-picture");
    screen.frame(|window, cx| {
        window.scroll("canvas", ScrollDelta::Lines(point(0.0, 1.0)), cx);
    });
    assert_ne!(screen.bounds("canvas-picture"), fitted);
    screen.click("canvas-fit");
    assert_eq!(screen.bounds("canvas-picture"), fitted);
}

fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect()
}

#[gpui_kit::test]
fn keys_of_later_features_do_nothing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    fs::write(folder.join("000.txt"), "always").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("i");
    let files_before = files(&folder);
    let look = |screen: &mut Screen| {
        let info = screen.label("canvas-info");
        let picture = screen.bounds("canvas-picture");
        let panels = ["left-panel", "right-panel"].map(|id| screen.bounds(id));
        let others = ["scan", "goto", "mode-picker"].map(|id| screen.shows(id));
        (info, picture, panels, others)
    };
    let before = look(&mut screen);

    for key in ["u", "e", "g", "h", "f", "ctrl-z", "ctrl-y", "ctrl-t"] {
        screen.press(key);
        assert_eq!(look(&mut screen), before, "{key}");
        assert_at(&mut screen, 1, 3);
    }
    screen.close();
    assert_eq!(files(&folder), files_before);
}

#[gpui_kit::test]
fn moves_past_a_broken_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    fs::write(folder.join("001.bmp"), "not an image").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for (key, number) in [("right", 3), ("left", 1)] {
        screen.press(key);
        screen.assert_label("canvas-message", "001.bmp\n無法顯示這張圖片");
        screen.press(key);
        assert_at(&mut screen, number, 3);
    }
}

#[gpui_kit::test]
fn closing_writes_the_position(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 20);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for _ in 0..12 {
        screen.press_without_waiting("right");
    }
    screen.close();
    assert_eq!(read_last_index(&folder), 12);
}

#[gpui_kit::test]
fn the_main_window_uses_the_chosen_keys(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 6);
    fs::write(folder.join("004.bmp"), "not an image").unwrap();
    let settings = r#"{"shortcuts": {"next": "d", "brightUp": "p"}}"#;
    fs::write(place.settings_file(), settings).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("i");
    let brightness = |screen: &mut Screen, percent: u32| {
        let info = screen.label("canvas-info").unwrap();
        assert!(info.ends_with(&format!("亮度 {percent}%")), "{info}");
    };

    screen.press("right");
    screen.press("]");
    assert_at(&mut screen, 1, 6);
    brightness(&mut screen, 100);
    screen.press("p");
    brightness(&mut screen, 110);
    screen.press("d");
    screen.repeat("d");
    assert_at(&mut screen, 3, 6);
    screen.press("ctrl-alt-left");
    assert_at(&mut screen, 3, 6);

    // The second key comes before the image of the first one is there.
    screen.press("home");
    screen.press_without_waiting("d");
    screen.press("d");
    assert_at(&mut screen, 3, 6);
    screen.press("d");
    screen.press("d");
    screen.assert_label("canvas-message", "004.bmp\n無法顯示這張圖片");
    screen.press("d");
    assert_at(&mut screen, 6, 6);

    screen.press("home");
    // The first dialog has a text field, and the second one has none.
    for button in ["toolbar-goto", "toolbar-mode"] {
        screen.click(button);
        screen.press("d");
        screen.press("escape");
        assert_at(&mut screen, 1, 6);
    }
    screen.press_without_waiting("delete");
    assert!(screen.shows("moving"));
    screen.press_without_waiting("d");
    screen.cx.run_until_parked();
    screen.assert_label("canvas-picture", "001.bmp");
    screen.assert_label("toolbar-position", "1 / 5");
    screen.close();
}
