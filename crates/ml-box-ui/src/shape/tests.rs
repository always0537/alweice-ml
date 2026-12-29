use super::*;

const IMAGE: (u32, u32) = (1000, 500);

const PLAIN: View = View {
    scale: 1.0,
    origin: Point { x: 0.0, y: 0.0 },
};

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn rect(left: f64, top: f64, right: f64, bottom: f64) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

fn label(left: f64, top: f64, right: f64, bottom: f64) -> LabelBox {
    LabelBox::from_pixels(0, left, top, right, bottom, IMAGE).unwrap()
}

#[test]
fn a_box_is_where_the_view_puts_its_corners() {
    let fitted = View::fit(at(800.0, 600.0), at(1000.0, 500.0));
    let zoomed = |scale| View {
        scale,
        origin: at(-123.4, 56.7),
    };
    let label = LabelBox {
        class: 0,
        x: 0.4,
        y: 0.3,
        width: 0.2,
        height: 0.5,
        extra: None,
    };
    for view in [zoomed(0.05), fitted, zoomed(50.0)] {
        let actual = Rect::of(&label, IMAGE).to_canvas(view);
        let start = view.to_canvas(at(300.0, 25.0));
        let end = view.to_canvas(at(500.0, 275.0));
        for (actual, expected) in [
            (actual.left, start.x),
            (actual.top, start.y),
            (actual.right, end.x),
            (actual.bottom, end.y),
        ] {
            assert!((actual - expected).abs() < 0.001, "{view:?}: {actual}");
        }
    }
}

#[test]
fn the_smallest_box_under_the_mouse_is_hit() {
    let boxes = [
        label(100.0, 100.0, 400.0, 400.0),
        label(200.0, 200.0, 300.0, 300.0),
        label(250.0, 250.0, 350.0, 350.0),
    ];
    for (position, expected) in [
        (at(150.0, 150.0), Some(0)),
        (at(220.0, 220.0), Some(1)),
        // Two of the same size.
        (at(275.0, 275.0), Some(1)),
        (at(320.0, 320.0), Some(2)),
        (at(100.0, 250.0), Some(0)),
        (at(400.0, 400.0), Some(0)),
        (at(99.0, 250.0), None),
        (at(250.0, 401.0), None),
    ] {
        assert_eq!(
            box_at(position, &boxes, PLAIN, IMAGE),
            expected,
            "{position:?}"
        );
    }
    assert_eq!(box_at(at(1.0, 1.0), &[], PLAIN, IMAGE), None);
}

#[test]
fn a_difference_in_the_last_digits_does_not_make_a_box_smaller() {
    let first = label(700.0, 100.0, 800.0, 200.0);
    let mut second = first.clone();
    second.width -= 1e-16;
    assert!(second.width < first.width);
    let hit = box_at(at(750.0, 150.0), &[first, second], PLAIN, IMAGE);
    assert_eq!(hit, Some(0));
}

#[test]
fn a_handle_reaches_seven_pixels() {
    let rect = rect(100.0, 100.0, 200.0, 160.0);
    for (handle, center) in [
        (Handle::TopLeft, at(100.0, 100.0)),
        (Handle::Top, at(150.0, 100.0)),
        (Handle::TopRight, at(200.0, 100.0)),
        (Handle::Left, at(100.0, 130.0)),
        (Handle::Right, at(200.0, 130.0)),
        (Handle::BottomLeft, at(100.0, 160.0)),
        (Handle::Bottom, at(150.0, 160.0)),
        (Handle::BottomRight, at(200.0, 160.0)),
    ] {
        assert_eq!(handle.center(rect), center);
        assert_eq!(Handle::at(center, rect), Some(handle));
        for (x, y) in [(7.0, 0.0), (-7.0, 0.0), (0.0, 7.0), (7.0, -7.0)] {
            let near = at(center.x + x, center.y + y);
            assert_eq!(Handle::at(near, rect), Some(handle), "{near:?}");
        }
        for (x, y) in [(7.5, 0.0), (-7.5, 0.0), (0.0, 7.5), (0.0, -7.5)] {
            let far = at(center.x + x, center.y + y);
            assert_eq!(Handle::at(far, rect), None, "{far:?}");
        }
    }
}

#[test]
fn the_first_of_overlapping_handles_is_hit() {
    let tiny = rect(100.0, 100.0, 104.0, 104.0);
    for (position, expected) in [
        (at(102.0, 102.0), Handle::TopLeft),
        (at(108.0, 102.0), Handle::Top),
        (at(110.0, 102.0), Handle::TopRight),
        (at(102.0, 108.0), Handle::Left),
        (at(110.0, 108.0), Handle::Right),
        (at(102.0, 110.0), Handle::BottomLeft),
        (at(108.0, 110.0), Handle::Bottom),
        (at(110.0, 110.0), Handle::BottomRight),
    ] {
        assert_eq!(Handle::at(position, tiny), Some(expected), "{position:?}");
    }
}
