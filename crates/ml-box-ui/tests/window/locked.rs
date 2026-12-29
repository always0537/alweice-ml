//! What the panel says about labels that cannot be shown or edited.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, label_files, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const NOT_BOXES: &str = "標註檔的內容不是框，這張圖片不能編輯。";

#[gpui_kit::test]
fn hidden_lines_are_mentioned_and_kept(cx: &mut TestAppContext) {
    let place = Place::new();
    // A polygon, a box outside the image and something else.
    let hidden = "0 1 2 3 4 5 6 7\n0 0.9 0.5 0.4 0.1\nnote";
    let labels = format!("{}\n{hidden}", text(&[(0, A)]));
    let folder = place.image_folder("a", 1, &[("0.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);

    let message = "有 3 行沒有顯示：不是框，或超出圖片。存檔時會原樣保留。";
    screen.assert_label("labels-hidden", message);
    screen.assert_label("labels-count", "1 個物件");
    screen.click("labels-clear");
    screen.click("clear-confirm");
    screen.assert_label("labels-hidden", message);
    screen.assert_label("labels-message", "此圖片尚無標註");
    screen.close();
    assert_eq!(fs::read_to_string(folder.join("0.txt")).unwrap(), hidden);
}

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
    // It is read again.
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

/// Confirmed, but closed before the first edit.
#[gpui_kit::test]
fn starting_over_alone_writes_nothing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("0.txt", "0101")]);
    let before = label_files(&folder);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.click("locked-start-over");
    screen.click("locked-confirm");
    screen.close();
    assert_eq!(label_files(&folder), before);
}

#[gpui_kit::test]
fn unreadable_labels_cannot_be_replaced(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 2, &[("1.txt", &labels)]);
    let bytes = [0xff, 0xfe, 0x30];
    fs::write(folder.join("0.txt"), bytes).unwrap();
    let before = label_files(&folder);
    // Nobody else can open the file.
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(folder.join("1.txt"))
        .unwrap();
    let mut screen = Screen::open(&place, &folder, cx);

    for reason in [
        "標註檔不是 UTF-8 文字，讀不到內容，這張圖片不能編輯。",
        "讀不到標註檔（可能被其他程式鎖住，或沒有權限），這張圖片不能編輯。",
    ] {
        screen.assert_label("locked-reason", reason);
        assert!(!screen.shows("locked-start-over"), "{reason}");
        screen.drag((40.0, 40.0), (60.0, 60.0));
        screen.press("right");
    }
    screen.close();
    drop(held);
    assert_eq!(label_files(&folder), before);
}

#[gpui_kit::test]
fn deleted_images_cannot_change_their_format(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder(".deleted", 1, &[("0.txt", "0101")]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("locked-reason", NOT_BOXES);
    assert!(!screen.shows("locked-start-over"));
    assert!(screen.shows("labels-read-only"));
    screen.close();
}
