use std::fs;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, STAYED, Screen, bmp, lines, own_label, places, text};

fn tools(screen: &mut Screen) -> Vec<&'static str> {
    let ids = [
        "toolbar-delete",
        "toolbar-restore",
        "toolbar-trash",
        "toolbar-mode",
    ];
    ids.into_iter().filter(|id| screen.shows(*id)).collect()
}

fn is_in_trash(screen: &mut Screen) -> bool {
    screen.frame(|window, _| window.find("toolbar-trash").checked()) == Some(true)
}

#[gpui_kit::test]
fn the_trash_leaves_the_folder_alone(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 6);
    place.fill_trash(&folder, &["old-1", "old-2"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.list_only(Some(&[1, 3, 5]));
    screen.press("right");
    screen.press("x");
    assert!(!is_in_trash(&mut screen));
    screen.log.take();

    screen.click("toolbar-trash");
    assert!(is_in_trash(&mut screen));
    screen.assert_label("toolbar-trash", "離開 .deleted 檢視");
    assert_eq!(tools(&mut screen), ["toolbar-trash"]);
    assert_eq!(screen.log.take(), ["start always a read-only", "show 0"]);
    assert_eq!(screen.listed(), ["old-1.bmp", "old-2.bmp"]);
    screen.assert_label("canvas-picture", "old-1.bmp");
    screen.press("right");
    screen.assert_label("canvas-picture", "old-2.bmp");
    screen.assert_label("toolbar-position", "2 / 2");
    screen.press("x");
    screen.press("delete");
    screen.assert_label("toolbar-position", "2 / 2");
    screen.log.take();

    screen.click("toolbar-trash");
    assert!(!is_in_trash(&mut screen));
    assert_eq!(screen.log.take(), ["show 3"]);
    screen.assert_label("canvas-picture", "003.bmp");
    screen.assert_label("toolbar-position", "2 / 3");
    assert_eq!(screen.listed(), ["001.bmp", "003.bmp", "005.bmp"]);
    assert_eq!(tools(&mut screen).len(), 4);
    screen.click("canvas");
    assert_eq!(screen.log.take(), ["mouse_down always a"]);
    screen.press("z");
    screen.close();
    assert_eq!(text(folder.join("003.txt")), Some(own_label(3)));
    let old = text(folder.join(".deleted/old-2.txt"));
    assert_eq!(old.as_deref(), Some("always old-2"));
}

#[gpui_kit::test]
fn images_restored_in_the_trash_are_listed(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 5);
    place.fill_trash(&folder, &["002-old"]);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("right");
    screen.press("delete");
    screen.press("right");
    screen.press("delete");
    screen.press("left");
    screen.press("left");
    screen.assert_label("canvas-picture", "000.bmp");

    screen.click("toolbar-trash");
    assert_eq!(screen.listed(), ["001.bmp", "002-old.bmp", "003.bmp"]);
    screen.press("end");
    screen.click("canvas-restore");
    assert_eq!(places(&folder, "003.bmp"), STAYED);
    assert_eq!(places(&folder, "003.txt"), STAYED);
    screen.assert_label("canvas-picture", "002-old.bmp");
    screen.assert_label("toolbar-position", "2 / 2");
    screen.click("canvas-restore");
    assert_eq!(places(&folder, "002-old.bmp"), STAYED);
    assert_eq!(screen.listed(), ["001.bmp"]);
    screen.log.take();

    screen.click("toolbar-trash");
    assert_eq!(screen.log.take(), ["returned 3", "added 6", "show 0"]);
    let expected = ["000.bmp", "002-old.bmp", "002.bmp", "003.bmp", "004.bmp"];
    assert_eq!(screen.listed(), expected);
    screen.assert_label("canvas-picture", "000.bmp");
    screen.assert_label("toolbar-position", "1 / 5");
    let labels = screen.labels();
    assert_eq!(labels[3], lines(&own_label(3)));
    assert_eq!(labels[5], lines("always 002-old"));
    for index in [3_usize, 5] {
        assert!(screen.shows(("thumbnail-picture", index)), "{index}");
    }

    screen.click("toolbar-restore");
    screen.assert_label("canvas-picture", "001.bmp");
    assert!(screen.is_disabled("toolbar-restore"));
}

#[gpui_kit::test]
fn an_older_image_with_the_same_name(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 2);
    place.fill_trash(&folder, &["000"]);
    fs::write(folder.join(".deleted/000.bmp"), bmp(20, 60)).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.press("delete");

    screen.click("toolbar-trash");
    assert_eq!(screen.listed(), ["000.bmp", "000.deleted-2.bmp"]);
    screen.click("canvas-restore");
    screen.click("toolbar-trash");
    screen.press("home");
    screen.press("i");
    let info = screen.label("canvas-info").unwrap();
    assert!(info.starts_with("000.bmp\n20 × 60 px\n3.6 KB"), "{info}");
    let details = screen.frame(|window, _| {
        let item = window.find(("thumbnail", 0_usize));
        item.description().unwrap().to_string()
    });
    assert_eq!(details, "000.bmp\n20 × 60\n3.6 KB");
    assert_eq!(screen.labels()[0], lines("always 000"));

    screen.click("toolbar-restore");
    assert!(screen.shows("notice-move"));
    screen.press("x");
    assert_eq!(screen.labels()[0], lines("always 000\nedited"));
}
