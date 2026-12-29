//! What the panel says about labels that cannot be shown or edited.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, label_files};

const TOO_SHORT: &str =
    "標註檔的長度跟 plate.names 不符：應該有 7 個字，實際有 3 個字。這張圖片不能標記。";

#[gpui_kit::test]
fn another_format_is_replaced_only_after_a_choice(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("0.txt", "100")]);
    let before = label_files(&folder);

    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("locked-reason", TOO_SHORT);
    screen.assert_chosen("0000000");
    let try_to_edit = |screen: &mut Screen| {
        screen.choose(0);
        screen.press("u");
        screen.press("ctrl-z");
        screen.assert_chosen("0000000");
        screen.assert_saved("0.txt", Some("100"));
    };
    try_to_edit(&mut screen);
    screen.click("locked-start-over");
    screen.click("locked-cancel");
    screen.assert_label("locked-reason", TOO_SHORT);
    try_to_edit(&mut screen);
    screen.click("locked-start-over");
    screen.click("locked-confirm");
    assert!(!screen.shows("locked-reason"));
    screen.close();
    assert_eq!(label_files(&folder), before);

    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("locked-reason", TOO_SHORT);
    screen.click("locked-start-over");
    screen.click("locked-confirm");
    screen.choose(3);
    screen.assert_chosen("0001000");
    screen.assert_saved("0.txt", Some("0001000"));
    // The text in the other format is gone for good.
    screen.press("ctrl-z");
    screen.close();
    assert!(!folder.join("0.txt").exists());
}

#[gpui_kit::test]
fn the_panel_says_why_an_image_is_locked(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = [("0.txt", "100101x"), ("2.txt", "1001010")];
    let folder = place.image_folder("a", 3, &labels);
    fs::write(folder.join("1.txt"), [0xff, 0xfe, 0x30]).unwrap();
    let before = label_files(&folder);
    // Nobody else can open the file.
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(folder.join("2.txt"))
        .unwrap();
    let mut screen = Screen::open(&place, &folder, cx);

    for (reason, can_start_over) in [
        ("標註檔的內容有 0 和 1 以外的字，這張圖片不能標記。", true),
        (
            "標註檔不是 UTF-8 文字，讀不到內容，這張圖片不能標記。",
            false,
        ),
        (
            "讀不到標註檔（可能被其他程式鎖住，或沒有權限），這張圖片不能標記。",
            false,
        ),
    ] {
        screen.assert_label("locked-reason", reason);
        assert_eq!(
            screen.shows("locked-start-over"),
            can_start_over,
            "{reason}"
        );
        assert!(!screen.is_enabled(("attribute", 0_usize)), "{reason}");
        screen.choose(0);
        screen.assert_chosen("0000000");
        screen.press("right");
    }
    screen.close();
    drop(held);
    assert_eq!(label_files(&folder), before);
}

#[gpui_kit::test]
fn deleted_images_cannot_change_their_format(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder(".deleted", 1, &[("0.txt", "100")]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("locked-reason", TOO_SHORT);
    assert!(!screen.shows("locked-start-over"));
    assert!(screen.shows("attributes-read-only"));
    screen.close();
}
