use gpui_kit::test::TestWindowExt;
use gpui_kit::{Pixels, TestAppContext, point, px};

use crate::common::{Place, Screen};

/// Drags the edge at `x` by `by`.
fn drag_edge(screen: &mut Screen, x: Pixels, by: f32) {
    let y = px(400.0);
    screen.frame(|window, cx| window.drag(point(x, y), point(x + px(by), y), cx));
}

fn width(screen: &mut Screen, id: &'static str) -> f32 {
    screen.bounds(id).size.width.into()
}

#[track_caller]
fn assert_width(screen: &mut Screen, id: &'static str, expected: f32) {
    let actual = width(screen, id);
    // The edge between two panels takes a pixel.
    assert!((actual - expected).abs() <= 1.0, "{id}: {actual}");
}

#[gpui_kit::test]
fn panels_collapse_and_resize(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    assert_width(&mut screen, "left-panel", 180.0);
    assert_width(&mut screen, "right-panel", 200.0);

    for (panel, button, grow) in [
        ("left-panel", "toolbar-left-panel", 1.0),
        ("right-panel", "toolbar-right-panel", -1.0),
    ] {
        for (by, expected) in [(900.0, 600.0), (-900.0, 150.0), (100.0, 250.0)] {
            let bounds = screen.bounds(panel);
            let edge = if grow > 0.0 {
                bounds.right()
            } else {
                bounds.left()
            };
            drag_edge(&mut screen, edge, by * grow);
            assert_width(&mut screen, panel, expected);
        }

        let canvas = width(&mut screen, "canvas");
        screen.click(button);
        assert!(!screen.shows(panel));
        assert!(width(&mut screen, "canvas") >= canvas + 249.0);
        screen.click(button);
        assert_width(&mut screen, panel, 250.0);
        assert_width(&mut screen, "canvas", canvas);
    }
}
