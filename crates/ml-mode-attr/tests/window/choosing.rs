use std::fs;
use std::path::Path;
use std::thread;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen, label_files};

#[gpui_kit::test]
fn a_choice_is_saved_at_once(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [("0.txt", " 1001 010\n"), ("2.txt", "")];
    let folder = place.image_folder("a", 3, &files);
    let mut screen = Screen::open(&place, &folder, cx);
    // Leaves the image in the same moment.
    screen.frame(|window, cx| {
        window.click(("attribute", 1_usize), cx);
        window.press("right", cx);
    });
    screen.cx.run_until_parked();
    screen.assert_label("canvas-picture", "1.bmp");
    screen.assert_chosen("0000000");

    // An empty file is one that nobody has labeled yet.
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

fn set_read_only(file: &Path, read_only: bool) {
    let mut permissions = fs::metadata(file).unwrap().permissions();
    permissions.set_readonly(read_only);
    fs::set_permissions(file, permissions).unwrap();
}

#[gpui_kit::test]
fn a_failed_save_keeps_the_choice(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[("0.txt", "0000000")]);
    let label = folder.join("0.txt");
    set_read_only(&label, true);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.choose(0);
    // The file is written on a real thread.
    while !screen.shows("notice-save") {
        thread::yield_now();
        screen.cx.run_until_parked();
    }
    screen.assert_label("notice-save", "這些檔案沒有存成功：\n0.txt");
    screen.assert_chosen("1000000");
    assert_eq!(fs::read_to_string(&label).unwrap(), "0000000");
    // Otherwise the temporary folder could not be removed.
    set_read_only(&label, false);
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
