use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, label_files, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const NOT_BOXES: &str = "標註檔的內容不是框，這張圖片不能編輯。";

#[gpui_kit::test]
fn another_format_is_replaced_only_after_an_edit(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("0.txt", "0101")]);
    let before = label_files(&folder);

    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("locked-reason", NOT_BOXES);
    screen.click("locked-start-over");
    screen.click("locked-cancel");
    screen.assert_label("locked-reason", NOT_BOXES);
    screen.drag((10.0, 10.0), (30.0, 30.0));
    screen.assert_saved("0.txt", Some("0101"));

    assert!(!screen.shows(("thumbnail-empty", 0_usize)));
    screen.click("locked-start-over");
    screen.click("locked-confirm");
    assert!(!screen.shows("locked-reason"));
    screen.assert_label("labels-message", "此圖片尚無標註");
    assert!(screen.shows(("thumbnail-empty", 0_usize)));
    screen.open_folder(&folder);
    screen.assert_label("locked-reason", NOT_BOXES);
    assert_eq!(label_files(&folder), before);

    screen.click("locked-start-over");
    screen.click("locked-confirm");
    screen.drag((10.0, 10.0), (30.0, 30.0));
    screen.assert_saved("0.txt", Some(&text(&[(0, A)])));
    screen.press("ctrl-z");
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", None);
    screen.close();
    assert!(!folder.join("0.txt").exists());
}
