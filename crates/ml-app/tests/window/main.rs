//! Drives the main window with the real modes, without showing it. Each test has
//! its own temporary folder for the images and the state file.

mod common;
mod english;

use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{CHARACTERS, PLATES, Place, Screen};

const YOLO: &str = "0 0.5 0.5 0.1 0.1";
const BITS: &str = "0101";

#[gpui_kit::test]
fn suggests_a_mode_from_the_files(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    let choices = ["mode-attr", "mode-char", "mode-box"];
    // The dialog has one line per mode.
    assert_eq!(ml_app::modes().len(), choices.len());

    for (name, files, suggested) in [
        ("plates", &[PLATES][..], "mode-attr"),
        ("characters", &[CHARACTERS], "mode-char"),
        ("neither", &[], "mode-box"),
        ("both", &[PLATES, CHARACTERS], "mode-attr"),
    ] {
        screen.open(&place.image_folder(name, files));
        for choice in choices {
            assert!(screen.shows(choice), "{name}: {choice}");
            assert_eq!(screen.is_chosen(choice), choice == suggested, "{name}");
        }
        assert!(!screen.shows("canvas-picture"), "{name}");
        screen.click("mode-cancel");
    }
}

#[gpui_kit::test]
fn uses_another_mode_than_the_suggested_one(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", &[PLATES]);
    let mut screen = Screen::start(&place, cx);

    screen.open_in(&folder, "mode-box");
    screen.assert_label("toolbar-mode", "物件框");
    screen.assert_label("canvas-picture", "0.bmp");
}

#[gpui_kit::test]
fn every_mode_has_its_own_right_panel(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);

    for (name, mode, panel, text) in [
        ("a", "mode-attr", "attr-panel", "圖片屬性"),
        ("b", "mode-char", "labels-count", "0 個物件"),
        ("c", "mode-box", "labels-count", "0 個物件"),
    ] {
        let folder = place.image_folder(name, &[PLATES, CHARACTERS]);
        screen.open_in(&folder, mode);
        screen.assert_label(panel, text);
    }
}

#[gpui_kit::test]
fn both_box_modes_draw_boxes(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    let folders = [("a", "mode-char"), ("b", "mode-box")].map(|(name, mode)| {
        let folder = place.image_folder(name, &[CHARACTERS]);
        screen.open_in(&folder, mode);
        screen.draw_over_the_picture();
        folder
    });
    screen.close();
    for folder in folders {
        let label = fs::read_to_string(folder.join("0.txt")).unwrap();
        assert_eq!(label, "0 0.5 0.5 1 1");
    }
}

#[gpui_kit::test]
fn only_the_character_mode_types_classes(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    let cases = [("a", "mode-char", true, "1"), ("b", "mode-box", false, "0")];
    let folders = cases.map(|(name, mode, has_characters, class)| {
        let folder = place.image_folder(name, &[CHARACTERS]);
        screen.open_in(&folder, mode);
        assert_eq!(screen.shows("labels-characters"), has_characters, "{mode}");
        screen.press("a");
        screen.draw_over_the_picture();
        (folder, class)
    });
    screen.close();
    for (folder, class) in folders {
        let label = fs::read_to_string(folder.join("0.txt")).unwrap();
        assert_eq!(label, format!("{class} 0.5 0.5 1 1"));
    }
}

#[gpui_kit::test]
fn asks_again_when_the_plates_are_gone(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", &[PLATES]);
    let mut screen = Screen::start(&place, cx);
    screen.open_in(&folder, "mode-attr");
    screen.close();
    fs::remove_file(folder.join("plate.names")).unwrap();

    let mut screen = Screen::start(&place, cx);
    assert!(screen.shows("mode-picker"));
    screen.assert_label("mode-lost", "上次的工作模式不能用了：找不到 plate.names");
    screen.assert_label("mode-reason-attr", "不能使用：找不到 plate.names");
}

#[gpui_kit::test]
fn warns_about_the_wrong_mode(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);

    for (name, mode, labels, wrong_mode) in [
        ("attr-yolo", "mode-attr", YOLO, Some("圖片屬性")),
        ("attr-bits", "mode-attr", BITS, None),
        ("char-bits", "mode-char", BITS, Some("車牌字元")),
        ("char-yolo", "mode-char", YOLO, None),
        ("box-bits", "mode-box", BITS, Some("物件框")),
        ("box-yolo", "mode-box", YOLO, None),
    ] {
        let folder = place.image_folder(name, &[PLATES, CHARACTERS, ("0.txt", labels)]);
        screen.open_in(&folder, mode);
        screen.let_animations_end();
        match wrong_mode {
            Some(mode) => screen.assert_label(
                "notice-labels",
                &format!("標註檔的格式跟「{mode}」不同，可能選錯工作模式"),
            ),
            None => assert!(!screen.shows("notice-labels"), "{name}"),
        }
        screen.press("right");
        screen.assert_label("canvas-picture", "1.bmp");
    }
}

#[gpui_kit::test]
fn remembers_the_mode(cx: &mut TestAppContext) {
    for (id, choice, name) in [
        ("attr", "mode-attr", "圖片屬性"),
        ("char", "mode-char", "車牌字元"),
        ("box", "mode-box", "物件框"),
    ] {
        let place = Place::new();
        let folder = place.image_folder("a", &[PLATES, CHARACTERS]);
        let mut screen = Screen::start(&place, cx);
        screen.open_in(&folder, choice);
        screen.press("right");
        screen.close();
        assert_eq!(place.saved_modes(), [id]);

        let mut screen = Screen::start(&place, cx);
        assert!(!screen.shows("mode-picker"));
        screen.assert_label("toolbar-mode", name);
        screen.assert_label("toolbar-position", "2 / 2");
        screen.assert_label("canvas-picture", "1.bmp");
        screen.close();
    }
}

#[gpui_kit::test]
fn another_mode_has_no_filter(cx: &mut TestAppContext) {
    const FILTER: &str = "labels-filter";
    let place = Place::new();
    let folder = place.image_folder("a", &[CHARACTERS, ("0.txt", YOLO)]);
    let other = place.image_folder("b", &[CHARACTERS]);
    let mut screen = Screen::start(&place, cx);
    let filter = |screen: &mut Screen| {
        screen.click(FILTER);
        screen.pick("car");
        screen.press("escape");
        screen.assert_label(FILTER, "car");
        screen.assert_label("thumbnails-count", "1 張 / 2 張");
    };
    let assert_no_filter = |screen: &mut Screen| {
        screen.assert_label(FILTER, "全部");
        screen.assert_label("thumbnails-count", "2 張");
    };

    screen.open_in(&folder, "mode-char");
    filter(&mut screen);
    screen.click("toolbar-mode");
    screen.click("mode-confirm");
    screen.assert_label(FILTER, "car");
    screen.assert_label("thumbnails-count", "1 張 / 2 張");

    screen.click("toolbar-mode");
    screen.click("mode-box");
    screen.click("mode-confirm");
    screen.assert_label("toolbar-mode", "物件框");
    assert_no_filter(&mut screen);

    filter(&mut screen);
    screen.open_in(&other, "mode-box");
    assert_no_filter(&mut screen);
}
