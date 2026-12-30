use std::fs;
use std::path::Path;

use gpui_kit::{TestAppContext, px};
use ml_ui::Language;

use crate::common::{Place, Screen, label_files};

#[gpui_kit::test]
fn the_panel_shows_the_plates(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[("0.txt", "1001010")]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.assert_label("attributes-count", "3 組");
    let mut last_top = px(0.0);
    for (plate, title) in ["GENDER SINGLE", "TOP MULTI", "AGE SINGLE"]
        .into_iter()
        .enumerate()
    {
        let id = ("attribute-plate", plate);
        screen.assert_label(id, title);
        let top = screen.bounds(id).top();
        assert!(top > last_top, "{title}");
        last_top = top;
    }
    for (item, text) in [
        "MALE", "FEMALE", "255,0,0", "WHITE", "OTHER", "YOUNG", "OLD",
    ]
    .into_iter()
    .enumerate()
    {
        screen.assert_label(("attribute", item), text);
    }
    screen.assert_chosen("1001010");
    for message in ["attributes-message", "attributes-read-only"] {
        assert!(!screen.shows(message), "{message}");
    }

    // The thumbnails say nothing about the choices.
    for image in 0..2_usize {
        for mark in ["thumbnail-badge", "thumbnail-empty"] {
            assert!(!screen.shows((mark, image)), "{mark} {image}");
        }
    }
    screen.press("right");
    screen.assert_chosen("0000000");
    screen.close();
}

#[gpui_kit::test]
fn the_panel_keeps_its_place(cx: &mut TestAppContext) {
    let place = Place::new();
    let plates: String = (0..60)
        .map(|plate| format!("single text PLATE{plate} A B\n"))
        .collect();
    let files = [("plate.names", plates.as_str()), ("1.txt", "100")];
    let folder = place.image_folder("a", 2, &files);
    let mut screen = Screen::open(&place, &folder, cx);

    let item = ("attribute", 60_usize);
    let at_first = screen.bounds(item);
    screen.scroll_down(700.0);
    let scrolled = screen.bounds(item);
    assert_eq!(at_first.top() - scrolled.top(), px(700.0));

    screen.press("right");
    assert!(screen.shows("locked-reason"));
    screen.press("left");
    assert!(!screen.shows("locked-reason"));
    assert_eq!(screen.bounds(item), scrolled);
    screen.close();
}

/// The folder was fine when the user chose the mode.
#[gpui_kit::test]
fn broken_plates_are_reported(cx: &mut TestAppContext) {
    let break_plates: fn(&Path) = |root| {
        let text = "single text GENDER Male Female\nsingle text AGE";
        fs::write(root.join("plate.names"), text).unwrap();
    };
    let remove_plates: fn(&Path) = |root| fs::remove_file(root.join("plate.names")).unwrap();
    for (name, change, message) in [
        (
            "broken",
            break_plates,
            "plate.names 第 2 行的格式不對，不能標記。請修正後重新開啟資料夾。",
        ),
        (
            "missing",
            remove_plates,
            "讀不到 plate.names，不能標記。請重新開啟資料夾。",
        ),
    ] {
        let place = Place::new();
        let folder = place.image_folder(name, 2, &[("0.txt", "1001010")]);
        let before = label_files(&folder);
        let mut screen = Screen::open_after(change, &place, &folder, cx);
        screen.assert_label("attributes-message", message);
        assert!(!screen.shows("attributes-list"), "{name}");
        assert!(!screen.shows(("attribute", 0_usize)), "{name}");
        screen.press("f");
        assert!(!screen.is_enabled("attributes-status-labeled"), "{name}");
        assert!(!screen.shows("attributes-filter-list"), "{name}");
        screen.press("right");
        screen.assert_label("canvas-picture", "1.bmp");
        screen.close();
        assert_eq!(label_files(&folder), before);
    }
}

#[gpui_kit::test]
fn the_reason_changes_its_language(cx: &mut TestAppContext) {
    let break_plates: fn(&Path) = |root| {
        let text = "single text GENDER Male Female\nsingle text AGE";
        fs::write(root.join("plate.names"), text).unwrap();
    };
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[]);
    let mut screen = Screen::open_after(break_plates, &place, &folder, cx);
    screen.set_language(Language::English);
    screen.assert_label(
        "attributes-message",
        "Line 2 of plate.names is not in the right format, so nothing can be labeled. \
         Correct it and open the folder again.",
    );
    screen.close();
}
