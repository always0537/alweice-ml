use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use crate::common::{Place, Screen};

#[track_caller]
fn assert_at(screen: &mut Screen, number: usize, total: usize) {
    screen.assert_label("canvas-picture", &format!("{:03}.bmp", number - 1));
    screen.assert_label("toolbar-position", &format!("{number} / {total}"));
    for (id, off) in [
        ("toolbar-first", number == 1),
        ("toolbar-previous", number == 1),
        ("toolbar-next", number == total),
        ("toolbar-last", number == total),
    ] {
        assert_eq!(is_disabled(screen, id), off, "{id}");
    }
}

fn is_disabled(screen: &mut Screen, id: &'static str) -> bool {
    screen.frame(|window, _| window.find(id).disabled()) == Some(true)
}

#[gpui_kit::test]
fn moves_between_images(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 4);
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    assert_at(&mut screen, 1, 4);
    screen.press("tab");

    for (key, number) in [
        ("left", 1),
        ("home", 1),
        ("right", 2),
        ("shift-right", 3),
        ("shift-left", 2),
        ("left", 1),
        ("end", 4),
        ("right", 4),
        ("end", 4),
        ("home", 1),
    ] {
        screen.press(key);
        assert_at(&mut screen, number, 4);
    }
    for (button, number) in [
        ("toolbar-next", 2),
        ("toolbar-last", 4),
        ("toolbar-last", 4),
        ("toolbar-previous", 3),
        ("toolbar-first", 1),
        ("toolbar-first", 1),
    ] {
        screen.click(button);
        assert_at(&mut screen, number, 4);
    }
}
