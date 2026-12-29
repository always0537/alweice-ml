use std::fs;
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ScrollDelta, TestAppContext, point, px};
use image::RgbImage;

use crate::common::{Place, Screen};

/// The images whose thumbnails are at least partly on the screen.
fn visible(screen: &mut Screen, total: usize) -> Vec<usize> {
    screen.frame(|window, _| {
        (0..total)
            .filter(|index| {
                window
                    .try_find(("thumbnail", *index))
                    .is_some_and(|item| item.visible())
            })
            .collect()
    })
}

/// Down is positive.
fn scroll(screen: &mut Screen, pixels: f32) {
    screen.frame(|window, cx| {
        let delta = ScrollDelta::Pixels(point(px(0.0), px(-pixels)));
        window.scroll("thumbnails", delta, cx);
    });
    screen.cx.run_until_parked();
}

fn is_fully_visible(screen: &mut Screen, index: usize) -> bool {
    let list = screen.bounds("thumbnails");
    screen.frame(|window, _| {
        window
            .try_find(("thumbnail", index))
            .is_some_and(|item| item.bounds().intersect(&list) == item.bounds())
    })
}

fn is_current(screen: &mut Screen, index: usize) -> bool {
    screen.frame(|window, _| window.find(("thumbnail", index)).selected()) == Some(true)
}

/// The file name is below the picture, inside the same item.
#[gpui_kit::test]
fn a_tall_picture_leaves_room_for_the_name(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 1);
    RgbImage::new(40, 400)
        .save(folder.join("tall.png"))
        .unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for index in [0_usize, 1] {
        let picture = screen.bounds(("thumbnail-picture", index));
        assert_eq!(picture.size.height, px(56.0), "{index}");
    }
}

#[gpui_kit::test]
fn every_visible_thumbnail_appears(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 200);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    for (pixels, first, last) in [(0.0, 0, 5), (9600.0, 100, 105), (20000.0, 194, 199)] {
        scroll(&mut screen, pixels);
        let visible = visible(&mut screen, 200);
        assert!(visible.contains(&first), "{visible:?}");
        assert!(visible.contains(&last), "{visible:?}");
        for index in visible {
            assert!(screen.shows(("thumbnail-picture", index)), "{index}");
        }
    }
}

#[gpui_kit::test]
fn the_list_follows_the_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 200);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    assert!(is_current(&mut screen, 0));

    for (key, index) in [("end", 199), ("home", 0)] {
        assert!(!is_fully_visible(&mut screen, index));
        screen.press(key);
        assert!(is_fully_visible(&mut screen, index));
        assert!(is_current(&mut screen, index));
    }

    // Moving to an image that is already there does not scroll.
    let before = screen.bounds(("thumbnail", 3_usize));
    screen.click(("thumbnail", 3_usize));
    assert_eq!(screen.bounds(("thumbnail", 3_usize)), before);
    screen.assert_label("canvas-picture", "003.bmp");
    screen.assert_label("toolbar-position", "4 / 200");
    assert!(is_current(&mut screen, 3));
    assert!(!is_current(&mut screen, 0));

    // The user can look at another part of the list.
    scroll(&mut screen, 9600.0);
    screen.press("i");
    assert!(!visible(&mut screen, 200).contains(&3));
    screen.press("right");
    assert!(is_fully_visible(&mut screen, 4));
}

#[gpui_kit::test]
fn a_new_folder_starts_at_its_own_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let old = place.known_folder("old", 200);
    let new = place.known_folder("new", 150);
    let mut screen = Screen::start(&place, cx);
    screen.open(&old);
    screen.press("end");

    screen.open(&new);
    assert!(is_fully_visible(&mut screen, 0));
    assert!(is_current(&mut screen, 0));
    for index in visible(&mut screen, 150) {
        assert!(screen.shows(("thumbnail-picture", index)), "{index}");
    }
}

#[gpui_kit::test]
fn a_thumbnail_tells_its_details(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    fs::write(folder.join("001.bmp"), "not an image").unwrap();
    let mut screen = Screen::start(&place, cx);
    let description = |screen: &mut Screen, index: usize| {
        screen.frame(|window, _| {
            let item = window.find(("thumbnail", index));
            item.description().unwrap().to_string()
        })
    };

    screen.choose(&folder);
    while screen.shows("scan") {
        assert!(screen.cx.executor().tick(), "the scan did not end");
    }
    // 40 × 20 pixels of 3 bytes and a header of 54 bytes.
    assert_eq!(description(&mut screen, 0), "000.bmp\n2.4 KB");
    screen.cx.run_until_parked();

    let hover = |screen: &mut Screen, id: &'static str| {
        screen.frame(|window, cx| window.hover(id, cx));
    };
    for (index, expected) in [
        (0, "000.bmp\n40 × 20\n2.4 KB"),
        // Its size will never be known.
        (1, "001.bmp\n12 B"),
    ] {
        assert_eq!(description(&mut screen, index), expected);
        assert!(!screen.shows("thumbnail-tooltip"));
        screen.frame(|window, cx| window.hover(("thumbnail", index), cx));
        assert!(!screen.shows("thumbnail-tooltip"));
        screen.cx.executor().advance_clock(Duration::from_secs(1));
        screen.cx.run_until_parked();
        screen.assert_label("thumbnail-tooltip", expected);
        hover(&mut screen, "canvas");
        screen.cx.executor().advance_clock(Duration::from_secs(1));
        screen.cx.run_until_parked();
    }
    assert!(!screen.shows("thumbnail-tooltip"));
    assert!(!screen.shows(("thumbnail-picture", 1_usize)));
}
