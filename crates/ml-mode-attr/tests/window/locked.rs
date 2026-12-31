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
    screen.press("ctrl-z");
    screen.close();
    assert!(!folder.join("0.txt").exists());
}
