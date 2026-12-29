use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::{folder_key, write_last_index};

use crate::common::{ALWAYS, MODE_FILE, NEEDS_FILE, Place, Screen};

const NO_FOLDER: &str = "請先開啟圖片資料夾";

fn is_chosen(screen: &mut Screen, id: &'static str) -> bool {
    screen.frame(|window, _| window.find(id).checked()) == Some(true)
}

fn is_disabled(screen: &mut Screen, id: &'static str) -> bool {
    screen.frame(|window, _| window.find(id).disabled()) == Some(true)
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

    // The old folder stays, and nothing can be done with it.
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
    // The keys work again at once.
    screen.press("ctrl-o");
    assert!(screen.cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn enter_accepts_the_suggested_mode_at_once(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);

    for (name, has_file, mode) in [("a", true, NEEDS_FILE), ("b", false, ALWAYS)] {
        let folder = place.image_folder(name, 1);
        if has_file {
            fs::write(folder.join(MODE_FILE), "").unwrap();
        }
        screen.open(&folder);
        // Nothing touches the dialog before this.
        screen.press("enter");
        assert!(!screen.shows("mode-picker"));
        screen.assert_label("fake-panel", mode);
    }
}

#[gpui_kit::test]
fn uses_the_chosen_mode(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);

    for by_key in [false, true] {
        let folder = place.image_folder(if by_key { "a" } else { "b" }, 1);
        fs::write(folder.join(MODE_FILE), "").unwrap();
        screen.open(&folder);
        screen.click("mode-always");
        assert!(is_chosen(&mut screen, "mode-always"));
        if by_key {
            // The chosen radio button has the focus.
            screen.press("tab");
            screen.press("enter");
        } else {
            screen.click("mode-confirm");
        }
        assert!(!screen.shows("mode-picker"));
        screen.assert_label("toolbar-mode", "Always");
        screen.assert_label("fake-panel", ALWAYS);
    }
}

#[gpui_kit::test]
fn cancelling_the_mode_keeps_the_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 3);
    let new = place.image_folder("new", 1);
    write_last_index(&old, 1).unwrap();
    let mut screen = Screen::start(&place, cx);

    for has_folder in [false, true] {
        if has_folder {
            screen.open(&old);
        }
        for by_key in [true, false] {
            screen.open(&new);
            if by_key {
                screen.press("escape");
            } else {
                screen.click("mode-cancel");
            }
            assert!(!screen.shows("mode-picker"));
            if has_folder {
                screen.assert_label("canvas-picture", "001.bmp");
                screen.assert_label("toolbar-position", "2 / 3");
            } else {
                screen.assert_label("main-message", NO_FOLDER);
            }
        }
    }
    screen.close();
    let state = place.state();
    assert_eq!(state.last_folder, Some(old));
    assert!(!state.modes.contains_key(&folder_key(&new)));
}

#[gpui_kit::test]
fn a_mode_that_does_not_fit_is_disabled(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1);
    let mut screen = Screen::start(&place, cx);

    screen.open(&folder);
    screen.assert_label("mode-reason-needs-file", "不能使用：no mode.txt");
    screen.assert_label("mode-reason-always", "建議：fits every folder");
    assert!(is_disabled(&mut screen, "mode-needs-file"));
    screen.click("mode-needs-file");
    assert!(!is_chosen(&mut screen, "mode-needs-file"));
    assert!(is_chosen(&mut screen, "mode-always"));
}

#[gpui_kit::test]
fn explains_a_lost_mode(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1);
    place.remember_mode(&folder, NEEDS_FILE);
    let mut screen = Screen::start(&place, cx);

    screen.open(&folder);
    screen.assert_label("mode-lost", "上次的工作模式不能用了：no mode.txt");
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

#[gpui_kit::test]
fn the_mode_menu_looks_at_the_files_again(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.click("toolbar-mode");
    assert!(is_disabled(&mut screen, "mode-needs-file"));
    screen.press("escape");
    fs::write(folder.join(MODE_FILE), "").unwrap();
    screen.click("toolbar-mode");
    assert!(!is_disabled(&mut screen, "mode-needs-file"));
}

#[gpui_kit::test]
fn the_mode_menu_opens_once(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.click_without_waiting("toolbar-mode");
    screen.click("toolbar-mode");
    screen.press("escape");
    assert!(!screen.shows("mode-picker"));
    // A folder on its way is more important.
    screen.click_without_waiting("toolbar-mode");
    screen.press("ctrl-o");
    assert!(!screen.shows("mode-picker"));
}

#[gpui_kit::test]
fn a_current_mode_that_was_lost_cannot_be_confirmed(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1);
    place.remember_mode(&folder, NEEDS_FILE);
    fs::write(folder.join(MODE_FILE), "").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    fs::remove_file(folder.join(MODE_FILE)).unwrap();
    screen.click("toolbar-mode");
    assert!(is_disabled(&mut screen, "mode-confirm"));
    screen.press("enter");
    assert!(screen.shows("mode-picker"));
    screen.click("mode-always");
    assert!(!is_disabled(&mut screen, "mode-confirm"));
    screen.press("enter");
    screen.assert_label("fake-panel", ALWAYS);
}

#[gpui_kit::test]
fn warns_about_labels_of_another_format(cx: &mut TestAppContext) {
    let place = Place::new();
    let [none, right, wrong] = ["none", "right", "wrong"].map(|name| place.known_folder(name, 2));
    fs::write(right.join("000.txt"), ALWAYS).unwrap();
    fs::write(wrong.join("000.txt"), "something else").unwrap();
    fs::write(right.join(MODE_FILE), "").unwrap();
    let warning = |mode: &str| format!("標註檔的格式跟「{mode}」不同，可能選錯工作模式");
    let mut screen = Screen::start(&place, cx);

    for folder in [&none, &right] {
        screen.open(folder);
        assert!(!screen.shows("notice-labels"));
    }
    screen.open(&wrong);
    screen.assert_label("notice-labels", &warning("Always"));
    screen.let_animations_end();
    screen.assert_label("notice-labels", &warning("Always"));

    screen.open(&right);
    screen.let_animations_end();
    assert!(!screen.shows("notice-labels"));

    for (choice, expected) in [
        ("mode-needs-file", Some(warning("Needs a file"))),
        ("mode-always", None),
    ] {
        screen.click("toolbar-mode");
        screen.click(choice);
        screen.click("mode-confirm");
        screen.let_animations_end();
        assert_eq!(screen.label("notice-labels"), expected);
    }
}
