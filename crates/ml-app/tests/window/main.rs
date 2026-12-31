mod common;
mod english;

use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{CHARACTERS, PLATES, Place, Screen};

#[gpui_kit::test]
fn suggests_a_mode_from_the_files(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    let choices = ["mode-attr", "mode-char", "mode-box"];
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
fn the_texts_have_our_font(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    assert_eq!(screen.font(), "IBM Plex Sans");
    screen.close();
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
