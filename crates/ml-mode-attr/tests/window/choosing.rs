use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen, label_files};

#[gpui_kit::test]
fn a_choice_is_saved_at_once(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [("0.txt", " 1001 010\n"), ("2.txt", "")];
    let folder = place.image_folder("a", 3, &files);
    let mut screen = Screen::open(&place, &folder, cx);
    let texts = [
        "MALE", "FEMALE", "255,0,0", "WHITE", "OTHER", "YOUNG", "OLD",
    ];
    for (item, text) in texts.into_iter().enumerate() {
        screen.assert_label(("attribute", item), text);
    }
    screen.frame(|window, cx| {
        window.click(("attribute", 1_usize), cx);
        window.press("right", cx);
    });
    screen.cx.run_until_parked();
    screen.assert_label("canvas-picture", "1.bmp");
    screen.assert_chosen("0000000");

    screen.press("right");
    assert!(!screen.shows("locked-reason"));
    screen.choose(2);
    screen.assert_chosen("0010000");
    screen.close();

    let text = |file: &str| fs::read_to_string(folder.join(file)).unwrap();
    assert_eq!(text("0.txt"), "0101010");
    assert!(!folder.join("1.txt").exists());
    assert_eq!(text("2.txt"), "0010000");
}

#[gpui_kit::test]
fn choices_need_a_picture(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = [("0.txt", "1001010")];
    let broken = place.image_folder("a", 1, &labels);
    fs::write(broken.join("0.bmp"), "not a picture").unwrap();
    let deleted = place.image_folder(".deleted", 1, &labels);

    for (folder, is_deleted) in [(broken, false), (deleted, true)] {
        let before = label_files(&folder);
        let mut screen = Screen::open(&place, &folder, cx);
        screen.assert_chosen("1001010");
        for item in 0..7 {
            assert!(!screen.is_enabled(("attribute", item)), "{item}");
            screen.choose(item);
        }
        screen.press("u");
        screen.assert_chosen("1001010");
        assert!(!screen.shows("attributes-message"));
        let read_only =
            is_deleted.then(|| "這是已刪除圖片的資料夾，只能看，不能編輯。".to_string());
        assert_eq!(screen.label("attributes-read-only"), read_only);
        screen.close();
        assert_eq!(label_files(&folder), before);
    }
}
