//! The language at the start, and what is on the screen when it changes.

use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::component::locale;
use ml_files::save_language;
use ml_ui::Language;

use crate::common::{Place, Screen, bmp, hold};

#[gpui_kit::test]
fn starts_in_the_saved_language(cx: &mut TestAppContext) {
    for (saved, code, open, previous) in [
        (None, "zh-TW", "開啟資料夾 (Ctrl+O)", "上一張 (←)"),
        (
            Some("en"),
            "en",
            "Open a folder (Ctrl+O)",
            "Previous image (←)",
        ),
    ] {
        let place = Place::new();
        if let Some(saved) = saved {
            save_language(&place.settings_file(), saved).unwrap();
        }
        let folder = place.known_folder("a", 1);
        let mut screen = Screen::start(&place, cx);
        screen.open(&folder);
        screen.assert_label("toolbar-open", open);
        screen.assert_label("toolbar-previous", previous);
        assert_eq!(&*locale(), code);
        screen.close();
    }
}

#[gpui_kit::test]
fn open_notices_change_their_language(cx: &mut TestAppContext) {
    let place = Place::new();
    let missing = place.path("missing");
    let folder = place.known_folder("a", 1);
    let label = folder.join("000.txt");
    fs::write(&label, "always").unwrap();
    fs::write(folder.join("001.bmp"), bmp(40, 20)).unwrap();
    fs::write(folder.join("001.txt"), "something else").unwrap();
    let _held = hold(&label);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("x");
    screen.wait_until(|screen| screen.shows("notice-save"));
    screen.open(&missing);

    let missing = missing.display();
    let chinese = [
        ("notice-folder", format!("找不到資料夾：{missing}")),
        (
            "notice-labels",
            "標註檔的格式跟「Always」不同，可能選錯工作模式".to_string(),
        ),
        ("notice-save", "這些檔案沒有存成功：\n000.txt".to_string()),
    ];
    let english = [
        ("notice-folder", format!("Folder not found: {missing}")),
        (
            "notice-labels",
            "The label files are not in the format of “Always”. This may be the wrong mode."
                .to_string(),
        ),
        (
            "notice-save",
            "These files could not be saved:\n000.txt".to_string(),
        ),
    ];
    for (id, text) in &chinese {
        screen.assert_label(*id, text);
    }
    screen.set_language(Language::English);
    for (id, text) in &english {
        screen.assert_label(*id, text);
    }

    screen.close_notice("notice-folder");
    assert!(!screen.shows("notice-folder"));
    screen.set_language(Language::Chinese);
    screen.let_animations_end();
    assert!(!screen.shows("notice-folder"));
    for (id, text) in &chinese[1..] {
        screen.assert_label(*id, text);
    }
}

#[gpui_kit::test]
fn empty_lists_change_their_language(cx: &mut TestAppContext) {
    let place = Place::new();
    let empty = place.image_folder("empty", 0);
    let folder = place.known_folder("a", 2);
    let mut screen = Screen::start(&place, cx);
    let check = |screen: &mut Screen, list: [&str; 2], canvas: [&str; 2]| {
        for (index, language) in [Language::Chinese, Language::English]
            .into_iter()
            .enumerate()
        {
            screen.set_language(language);
            screen.assert_label("thumbnails-message", list[index]);
            screen.assert_label("main-message", canvas[index]);
        }
        screen.set_language(Language::Chinese);
    };

    check(
        &mut screen,
        ["尚未開啟資料夾", "No folder is open"],
        ["請先開啟圖片資料夾", "Open a folder of images first"],
    );
    screen.open(&empty);
    let no_images = ["資料夾內沒有圖片", "No images in this folder"];
    check(&mut screen, no_images, no_images);
    screen.open(&folder);
    screen.list_only(Some(&[]));
    let no_matches = ["篩選結果為空", "No images match the filter"];
    check(&mut screen, no_matches, no_matches);
}
