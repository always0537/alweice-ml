//! Deleting an image and getting it back.

use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen};

/// Each kind of work has to connect the image that comes back by itself, and would
/// write a wrong file otherwise.
#[gpui_kit::test]
fn a_restored_label_can_be_edited(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[("0.txt", "1001010"), ("1.txt", "0100001")]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_chosen("1001010");

    screen.press("delete");
    screen.assert_chosen("0100001");
    screen.click("toolbar-restore");
    screen.assert_chosen("1001010");
    screen.choose(3);
    screen.assert_saved("0.txt", Some("1000010"));
    screen.press("ctrl-z");
    screen.close();
    assert_eq!(fs::read_to_string(folder.join("0.txt")).unwrap(), "1001010");
    assert_eq!(fs::read_to_string(folder.join("1.txt")).unwrap(), "0100001");
}

#[gpui_kit::test]
fn an_image_can_go_before_the_plates_are_read(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[("0.txt", "1001010"), ("1.txt", "0100001")]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_without_waiting(&folder);
    // The panel of the work before goes away first.
    while screen.shows("attributes-count") {
        assert!(screen.cx.executor().tick(), "the folder did not open");
    }
    screen.click_without_waiting("toolbar-delete");
    screen.click_without_waiting("delete-image-confirm");
    assert!(
        !screen.shows("attributes-count"),
        "the plates were read first"
    );
    screen.cx.run_until_parked();
    screen.assert_chosen("0100001");
    screen.click("toolbar-restore");
    screen.assert_chosen("1001010");
    screen.close();
    assert_eq!(fs::read_to_string(folder.join("0.txt")).unwrap(), "1001010");
}
