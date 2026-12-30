use std::fs;

use gpui_kit::TestAppContext;

use crate::common::{Place, Screen, label_files, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];

#[gpui_kit::test]
fn a_drawn_box_is_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label("labels-count", "0 個物件");

    screen.drag((20.1, 10.1), (60.1, 50.1));
    screen.press("right");
    screen.close();
    let saved = fs::read_to_string(folder.join("0.txt")).unwrap();
    assert_eq!(saved, text(&[(0, [20.0, 10.0, 60.0, 50.0])]));
    assert!(!folder.join("1.txt").exists());
}

/// The edges are at 20.1, 16.1, 60.2 and 48.1, so that moving it by one pixel of
/// the canvas leaves it on the same pixels of the image.
#[gpui_kit::test]
fn a_shaky_double_click_changes_nothing(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = "0 0.401500 0.401250 0.401000 0.400000";
    let folder = place.image_folder("a", 1, &[("0.txt", labels)]);
    let before = label_files(&folder);
    let mut screen = Screen::open(&place, &folder, cx);
    assert!(screen.is_fitted());
    screen.zoom_in(20.0, 16.0);
    screen.zoom_in(20.0, 16.0);
    assert!(!screen.is_fitted());

    screen.shaky_double_click_at(40.0, 32.0, 1.0);
    assert!(screen.is_fitted());
    screen.press("ctrl-z");
    screen.close();
    assert_eq!(label_files(&folder), before);
}

/// One pixel of the canvas is about five of the image, as with a photo in a
/// window of the usual size. Reading a photo takes many seconds without
/// optimizations, so both are smaller here.
#[gpui_kit::test]
fn shaky_clicks_on_a_large_image_change_nothing(cx: &mut TestAppContext) {
    let place = Place::new();
    let image = (1500, 1200);
    let labels = "0 0.500000 0.500000 0.400000 0.400000 0.9";
    let folder = place.folder_of(image, "a", 1, &[("0.txt", labels)]);
    let mut screen = Screen::open_with(image, (700.0, 500.0), &place, &folder, cx);

    screen.click_at(750.0, 600.0);
    // Any save would write shorter numbers, so the text also shows that there was
    // none.
    // Inside the box, and on a handle but not at its center.
    for (x, y) in [(750.0, 600.0), (1060.0, 830.0)] {
        for shake in [1.0, 2.0] {
            screen.shaky_click_at(x, y, shake);
            screen.assert_saved("0.txt", Some(labels));
            screen.shaky_double_click_at(x, y, shake);
            screen.assert_saved("0.txt", Some(labels));
        }
    }
    // The box was selected all the time.
    screen.press("delete");
    screen.assert_saved("0.txt", None);
    screen.close();
}

#[gpui_kit::test]
fn another_image_drops_the_drawing(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.down(20.0, 10.0);
    screen.drag_to(50.0, 40.0);
    screen.press("right");
    screen.drag_to(60.0, 50.0);
    screen.up(60.0, 50.0);

    // The first corner of a box, and then the first corner of another one.
    screen.click_at(20.0, 10.0);
    screen.press("left");
    screen.click_at(60.0, 50.0);
    screen.press("escape");
    screen.close();
    assert!(label_files(&folder).is_empty());
}

#[gpui_kit::test]
fn edits_can_be_undone_on_each_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let (a, b) = (text(&[(0, A)]), text(&[(0, B)]));
    let folder = place.image_folder("a", 2, &[("0.txt", &a), ("1.txt", &b)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click_at(20.0, 20.0);
    screen.press("delete");
    screen.assert_saved("0.txt", None);
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&a));
    screen.press("ctrl-y");
    screen.assert_saved("0.txt", None);
    screen.press("ctrl-z");

    screen.press("right");
    screen.press("ctrl-y");
    screen.press("ctrl-z");
    screen.press("left");
    screen.assert_saved("0.txt", Some(&a));
    screen.press("ctrl-y");
    screen.assert_saved("0.txt", None);
    screen.close();
    assert!(!folder.join("0.txt").exists());
    assert_eq!(fs::read_to_string(folder.join("1.txt")).unwrap(), b);
}

#[gpui_kit::test]
fn clearing_deletes_the_file(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (3, B)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.press("u");
    screen.assert_saved("0.txt", None);
    // This is no step, or it would be the one that is undone.
    screen.press("u");
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));
    screen.press("u");
    screen.close();
    assert!(!folder.join("0.txt").exists());
}

#[gpui_kit::test]
fn erasing_goes_on_at_the_next_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (9999, B)]);
    let folder = place.image_folder("a", 2, &[("1.txt", &labels)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.press("e");
    screen.press("right");
    screen.drag((5.0, 20.0), (40.0, 25.0));
    screen.assert_saved("1.txt", Some(&text(&[(9999, B)])));
    screen.close();
}

#[gpui_kit::test]
fn saving_keeps_what_it_does_not_understand(cx: &mut TestAppContext) {
    let place = Place::new();
    // The boxes are close to 10-30 and 50-70, and at 80-90 in both directions.
    let labels = "0 0.200000 0.250000 0.200000 0.250000 0.9\n\
                  polygon 1 2 3 4 5 6 7\n\
                  1 0.601000 0.251000 0.201000 0.251000 0.8\n\
                  2 0.850000 0.812500 0.100000 0.125000";
    let folder = place.image_folder("a", 1, &[("0.txt", labels)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click_at(20.0, 20.0);
    screen.drag((20.0, 20.0), (25.0, 30.0));
    screen.close();
    let expected = text(&[
        (0, [15.0, 20.0, 35.0, 40.0]),
        (1, B),
        (2, [80.0, 60.0, 90.0, 70.0]),
    ]);
    let mut lines: Vec<String> = expected.lines().map(str::to_string).collect();
    lines[1] += " 0.8";
    lines.push("polygon 1 2 3 4 5 6 7".to_string());
    assert_eq!(
        fs::read_to_string(folder.join("0.txt")).unwrap(),
        lines.join("\n")
    );
}

#[gpui_kit::test]
fn locked_images_cannot_be_edited(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let files = [
        ("0.txt", &*labels),
        ("1.txt", "0101"),
        ("2.txt", "will not be text"),
        ("3.txt", &labels),
    ];
    let folder = place.image_folder("a", 4, &files);
    fs::write(folder.join("0.bmp"), "not an image").unwrap();
    fs::write(folder.join("2.txt"), [0xff, 0xfe, 0x30]).unwrap();
    let deleted = place.image_folder(".deleted", 1, &files[..1]);
    let before = (label_files(&folder), label_files(&deleted));

    let try_to_edit = |screen: &mut Screen| {
        screen.press("u");
        screen.drag((40.0, 40.0), (60.0, 60.0));
        screen.press("e");
        screen.drag((5.0, 5.0), (60.0, 60.0));
        screen.press("e");
        screen.right_click_at(20.0, 20.0);
    };
    let mut screen = Screen::open(&place, &folder, cx);
    for _ in 0..3 {
        try_to_edit(&mut screen);
        screen.press("right");
    }
    screen.open_folder(&deleted);
    screen.click("mode-confirm");
    screen.assert_label("canvas-picture", "0.bmp");
    try_to_edit(&mut screen);
    screen.close();
    assert_eq!((label_files(&folder), label_files(&deleted)), before);
}

/// The tag is as wide as the name, and a click with the right button deletes a
/// box anywhere but on its tag.
#[gpui_kit::test]
fn the_names_of_the_classes_are_read(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A), (1, B)]);
    let names = "fire engine\ncar\n";
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), ("class.name", names)]);
    let mut screen = Screen::open(&place, &folder, cx);

    // About 60 canvas pixels from the left edge.
    screen.right_click_at(17.5, 11.0);
    screen.assert_saved("0.txt", Some(&labels));
    screen.press("escape");
    screen.right_click_at(57.5, 11.0);
    screen.assert_saved("0.txt", Some(&text(&[(0, A)])));
    screen.close();
}

#[gpui_kit::test]
fn a_key_that_needs_alt_gr_clears(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, [10.0, 10.0, 30.0, 30.0])]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels)]);
    place.choose_keys(r#"{"clear": "@"}"#);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.press("ctrl-alt-q");
    screen.assert_saved("0.txt", Some(&labels));
    screen.press("ctrl-alt-q->@");
    screen.assert_saved("0.txt", None);
    screen.close();
}
