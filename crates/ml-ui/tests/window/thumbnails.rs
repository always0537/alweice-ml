use gpui_kit::test::TestWindowExt;
use gpui_kit::{ScrollDelta, TestAppContext, point, px};

use crate::common::{Place, Screen};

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

    let before = screen.bounds(("thumbnail", 3_usize));
    screen.click(("thumbnail", 3_usize));
    assert_eq!(screen.bounds(("thumbnail", 3_usize)), before);
    screen.assert_label("canvas-picture", "003.bmp");
    screen.assert_label("toolbar-position", "4 / 200");
    assert!(is_current(&mut screen, 3));
    assert!(!is_current(&mut screen, 0));

    scroll(&mut screen, 9600.0);
    screen.press("i");
    assert!(!visible(&mut screen, 200).contains(&3));
    screen.press("right");
    assert!(is_fully_visible(&mut screen, 4));
}
