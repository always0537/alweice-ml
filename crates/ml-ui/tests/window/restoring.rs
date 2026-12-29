//! Restoring the image that was deleted last.

use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, own_label, text};

fn lines(text: &str) -> Option<Vec<String>> {
    Some(text.lines().map(str::to_string).collect())
}

#[gpui_kit::test]
fn restoring_goes_back_step_by_step(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 5);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    assert!(screen.is_disabled("toolbar-restore"));
    screen.press("right");
    screen.press("delete");
    screen.press("right");
    screen.press("delete");
    assert_eq!(screen.listed(), ["000.bmp", "002.bmp", "004.bmp"]);
    screen.list_only(Some(&[0, 2]));
    screen.log.take();

    for (index, position, listed) in [
        (3, "3 / 3", &["000.bmp", "002.bmp", "003.bmp"][..]),
        (1, "2 / 4", &["000.bmp", "001.bmp", "002.bmp", "003.bmp"]),
    ] {
        screen.click("toolbar-restore");
        let expected = [format!("returned {index}"), format!("show {index}")];
        assert_eq!(screen.log.take(), expected);
        screen.assert_label("canvas-picture", &format!("{index:03}.bmp"));
        screen.assert_label("toolbar-position", position);
        assert_eq!(screen.listed(), listed);
        assert_eq!(screen.labels()[index], lines(&own_label(index)));
    }
    assert!(screen.is_disabled("toolbar-restore"));
    assert!(!screen.shows("notice-move"));

    screen.press("x");
    screen.close();
    let expected = format!("{}\nedited", own_label(1));
    assert_eq!(text(folder.join("001.txt")), Some(expected));
    assert_eq!(text(folder.join("003.txt")), Some(own_label(3)));
}

#[gpui_kit::test]
fn a_failed_restore_does_not_block_the_others(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 4);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.press("delete");
    screen.press("right");
    screen.press("delete");
    fs::remove_file(folder.join(".deleted/003.bmp")).unwrap();

    screen.click("toolbar-restore");
    screen.assert_label(
        "notice-move",
        "沒有還原，因為這個檔案搬不動，可能不見了或正被其他程式使用：.deleted\\003.bmp\n可以到垃圾桶處理。",
    );
    screen.assert_label("toolbar-position", "2 / 2");
    screen.click("toolbar-restore");
    screen.assert_label("canvas-picture", "001.bmp");
    assert!(folder.join("001.bmp").exists());
    screen.let_animations_end();
    assert!(!screen.shows("notice-move"));
}

#[gpui_kit::test]
fn restoring_never_replaces_files(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    // Both use the same label.
    fs::rename(folder.join("001.bmp"), folder.join("a.bmp")).unwrap();
    fs::copy(folder.join("a.bmp"), folder.join("a.jpg")).unwrap();
    fs::write(folder.join("a.txt"), "always shared").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("delete");
    screen.press("right");
    screen.assert_label("canvas-picture", "a.bmp");
    screen.press("delete");
    screen.assert_label("canvas-picture", "a.jpg");
    screen.press("x");

    screen.click("toolbar-restore");
    screen.assert_label(
        "notice-move",
        "已還原「a.bmp」，沿用現在的標註，.deleted 裡的標註檔留著。",
    );
    screen.assert_label("canvas-picture", "a.bmp");
    let labels = screen.labels();
    assert_eq!(labels[2], lines("always shared\nedited"));
    let left = text(folder.join(".deleted/a.txt"));
    assert_eq!(left.as_deref(), Some("always shared"));

    fs::write(folder.join("000.bmp"), "another file").unwrap();
    screen.click("toolbar-restore");
    screen.assert_label(
        "notice-move",
        "沒有還原，因為原本的位置已經有檔案：000.bmp\n可以到垃圾桶處理。",
    );
    assert_eq!(
        text(folder.join("000.bmp")).as_deref(),
        Some("another file")
    );
    assert!(folder.join(".deleted/000.bmp").exists());
}
