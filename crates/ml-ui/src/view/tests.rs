use super::*;

const CANVAS: Point = Point { x: 800.0, y: 600.0 };

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[track_caller]
fn assert_close(actual: Point, expected: Point, tolerance: f64) {
    let close =
        (actual.x - expected.x).abs() < tolerance && (actual.y - expected.y).abs() < tolerance;
    assert!(close, "{actual:?} is not {expected:?}");
}

#[test]
fn fit_centers_the_whole_picture() {
    let view = View::fit(CANVAS, point(1000.0, 500.0));
    assert!((view.scale - 0.768).abs() < 1e-9);
    assert_close(view.origin, point(16.0, 108.0), 1e-9);

    let tall = View::fit(CANVAS, point(100.0, 1000.0));
    assert!((tall.scale - 0.576).abs() < 1e-9);
    assert_close(tall.origin, point(371.2, 12.0), 1e-9);
}

#[test]
fn zoom_keeps_the_point_under_the_mouse() {
    for at in [point(0.0, 0.0), point(123.4, 567.8), point(799.0, 1.0)] {
        let mut view = View::fit(CANVAS, point(16000.0, 12000.0));
        let under_mouse = view.to_image(at);
        while view.scale < 50.0 {
            view = view.zoom_in(at);
            assert_close(view.to_image(at), under_mouse, 0.01);
        }
        assert_eq!(view.scale, 50.0);
        assert_eq!(view.zoom_in(at), view);

        while view.scale > 0.05 {
            view = view.zoom_out(at);
            assert_close(view.to_image(at), under_mouse, 0.01);
        }
        assert_eq!(view.scale, 0.05);
        assert_eq!(view.zoom_out(at), view);
    }
}

#[test]
fn zoom_from_a_fit_past_the_limits_never_goes_the_wrong_way() {
    let at = point(10.0, 20.0);

    let huge = View::fit(CANVAS, point(40000.0, 100.0));
    assert!(huge.scale < 0.05);
    assert_eq!(huge.zoom_out(at), huge);
    assert!((huge.zoom_in(at).scale - huge.scale * 1.12).abs() < 1e-9);

    let tiny = View::fit(CANVAS, point(2.0, 2.0));
    assert!(tiny.scale > 50.0);
    assert_eq!(tiny.zoom_in(at), tiny);
    assert!((tiny.zoom_out(at).scale - tiny.scale / 1.12).abs() < 1e-9);
}

#[test]
fn pan_moves_the_picture_as_far_as_the_mouse() {
    let view = View::fit(CANVAS, point(1000.0, 500.0));
    let corner = point(1000.0, 500.0);
    let before = view.to_canvas(corner);
    let moved = view.pan(point(-2000.0, 35.5));
    assert_eq!(moved.scale, view.scale);
    assert_close(
        moved.to_canvas(corner),
        point(before.x - 2000.0, before.y + 35.5),
        1e-9,
    );
}

#[test]
fn image_and_canvas_coordinates_convert_back() {
    let view = View {
        scale: 2.0,
        origin: point(10.0, -20.0),
    };
    assert_eq!(view.to_canvas(point(5.0, 30.0)), point(20.0, 40.0));
    assert_eq!(view.to_image(point(20.0, 40.0)), point(5.0, 30.0));
}
