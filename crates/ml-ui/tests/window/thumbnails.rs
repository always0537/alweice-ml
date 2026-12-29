use std::fs;
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ScrollDelta, SharedString, TestAppContext, point, px};
use image::RgbImage;

use crate::common::{Place, Screen};
use crate::fake_mode::MARK_BOX;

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
fn the_list_follows_the_image_to_another_row(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 200);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    let odd: Vec<usize> = (1..200).step_by(2).collect();
    screen.list_only(Some(&odd));
    screen.press("end");
    assert!(is_current(&mut screen, 199));

    screen.list_only(None);
    assert!(is_current(&mut screen, 199));
    assert!(is_fully_visible(&mut screen, 199));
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

fn box_id(index: usize, number: usize) -> SharedString {
    format!("thumbnail-box-{index}-{number}").into()
}

#[gpui_kit::test]
fn thumbnails_show_the_marks(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    fs::write(folder.join("000.txt"), "always\nmore").unwrap();
    // Not text, so there is nothing to show.
    fs::write(folder.join("002.txt"), [0xff, 0xfe]).unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    // The images are twice as wide as high.
    let area = screen.bounds(("thumbnail-picture", 0_usize));
    let picture_width = area.size.height * 2.0;
    assert!(picture_width < area.size.width);
    let picture_left = area.center().x - picture_width / 2.0;
    let expected = [
        picture_left + picture_width * MARK_BOX.left,
        area.top() + area.size.height * MARK_BOX.top,
        picture_width * MARK_BOX.width,
        area.size.height * MARK_BOX.height,
    ];
    for number in 0..2 {
        let bounds = screen.bounds(box_id(0, number));
        let actual = [
            bounds.left(),
            bounds.top(),
            bounds.size.width,
            bounds.size.height,
        ];
        // Layout rounds to whole pixels.
        let close = actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (*a - e).abs() <= px(1.0));
        assert!(close, "the box is at {actual:?}, not {expected:?}");
    }
    assert!(!screen.shows(box_id(0, 2)));
    screen.assert_label(("thumbnail-badge", 0_usize), "2");
    let badge = screen.bounds(("thumbnail-badge", 0_usize));
    let gap = area.bottom_right() - badge.bottom_right();
    assert!((gap.x - px(2.0)).abs() <= px(1.0) && (gap.y - px(2.0)).abs() <= px(1.0));

    for (index, is_empty) in [(0_usize, false), (1, true), (2, false)] {
        assert_eq!(screen.shows(("thumbnail-empty", index)), is_empty);
    }
    for index in [1, 2] {
        assert!(!screen.shows(box_id(index, 0)));
        assert!(!screen.shows(("thumbnail-badge", index)));
    }
}

#[gpui_kit::test]
fn the_marks_follow_the_labels(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    fs::write(folder.join("001.txt"), "always").unwrap();
    // A count does not need a picture.
    fs::write(folder.join("001.bmp"), "not an image").unwrap();
    let mut screen = Screen::start(&place, cx);

    screen.choose(&folder);
    while screen.shows("scan") {
        assert!(screen.cx.executor().tick(), "the scan did not end");
    }
    assert!(!screen.shows(("thumbnail-badge", 1_usize)));
    screen.cx.run_until_parked();
    screen.assert_label(("thumbnail-badge", 1_usize), "1");
    assert!(!screen.shows(box_id(1, 0)));

    for count in ["1", "2"] {
        screen.press_without_waiting("x");
        screen.assert_label(("thumbnail-badge", 0_usize), count);
    }
}

#[gpui_kit::test]
fn the_work_hears_which_thumbnails_are_visible(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 200);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    let seen = screen.log.take_seen();
    assert_eq!(seen.last().unwrap()[0], 0);

    scroll(&mut screen, 9600.0);
    let visible = visible(&mut screen, 200);
    let seen = screen.log.take_seen();
    // Once, however often the list is drawn.
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert!(!seen[0].contains(&0));
    for index in visible {
        assert!(seen[0].contains(&index), "{index} is not in {seen:?}");
    }
}
