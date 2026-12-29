use gpui_kit::Bounds;
use ml_label::LabelBox;
use ml_ui::Place;
use ml_ui::view::View;

use super::*;
use crate::gesture::{Action, CharacterKeys};

const RED: Rgb = [0xe6, 0x19, 0x4b];
const GREEN: Rgb = [0x3c, 0xb4, 0x4b];

/// The view enlarges the image twice and moves it by 10 pixels.
const VIEW: View = View {
    scale: 2.0,
    origin: Point { x: 10.0, y: 10.0 },
};

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A box of 100 × 100 image pixels at this corner.
fn label(class: u32, left: f64, top: f64) -> LabelBox {
    LabelBox::from_pixels(class, left, top, left + 100.0, top + 100.0, (1000, 500)).unwrap()
}

/// Two boxes and a redaction, without the crosshair.
struct Scene {
    gesture: Gesture,
    boxes: Vec<LabelBox>,
    names: Vec<String>,
    place: Place,
}

impl Scene {
    fn new() -> Self {
        let mut scene = Self {
            gesture: Gesture::new(CharacterKeys::None),
            boxes: vec![
                label(0, 0.0, 0.0),
                label(1, 200.0, 0.0),
                label(REDACT, 400.0, 0.0),
            ],
            names: vec!["car".to_string()],
            place: Place {
                view: VIEW,
                image: (1000, 500),
                area: Bounds::default(),
            },
        };
        scene.act(Action::ToggleCrosshair);
        scene
    }

    fn act(&mut self, action: Action) {
        self.gesture.act(action, &self.boxes);
    }

    fn with<T>(&mut self, act: impl FnOnce(&mut Gesture, &Picture) -> T) -> T {
        let picture = Picture {
            place: &self.place,
            boxes: &self.boxes,
            names: &self.names,
            can_edit: true,
        };
        act(&mut self.gesture, &picture)
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.with(|gesture, picture| gesture.mouse_move(at(x, y), false, picture));
    }

    fn down(&mut self, x: f64, y: f64) {
        self.with(|gesture, picture| gesture.mouse_down(at(x, y), false, picture));
    }

    fn up(&mut self, x: f64, y: f64) {
        self.with(|gesture, picture| gesture.mouse_up(at(x, y), picture));
    }

    #[track_caller]
    fn assert(&mut self, expected: &[Shape]) {
        let shapes = self.with(|gesture, picture| shapes(gesture, picture));
        let shapes: Vec<Shape> = shapes.into_iter().map(without_noise).collect();
        assert_eq!(shapes, expected);
    }
}

/// The way through fractions of the image changes the last digits.
fn without_noise(mut shape: Shape) -> Shape {
    let round = |value: &mut f64| *value = (*value * 1e6).round() / 1e6;
    match &mut shape {
        Shape::Box { rect, .. } => {
            let Rect {
                left,
                top,
                right,
                bottom,
            } = rect;
            [left, top, right, bottom].into_iter().for_each(round);
        }
        Shape::Tag { at, .. } | Shape::Crosshair { at, .. } => {
            [&mut at.x, &mut at.y].into_iter().for_each(round);
        }
    }
    shape
}

fn rect(left: f64, top: f64, right: f64, bottom: f64) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

const FIRST: Rect = Rect {
    left: 10.0,
    top: 10.0,
    right: 210.0,
    bottom: 210.0,
};
const SECOND: Rect = Rect {
    left: 410.0,
    right: 610.0,
    ..FIRST
};
const THIRD: Rect = Rect {
    left: 810.0,
    right: 1010.0,
    ..FIRST
};

fn outline(rect: Rect, color: Rgb) -> Shape {
    plain(rect, Some(solid(color, 1.5)), None)
}

fn filled(rect: Rect, color: Rgb) -> Shape {
    plain(rect, Some(solid(color, 1.5)), fill(color, 0.15))
}

fn redaction(line: Option<Rgb>) -> Shape {
    let line = line.map(|color| solid(color, 2.0));
    plain(THIRD, line, fill(WHITE, 1.0))
}

fn tag(rect: Rect, text: &str, color: Rgb) -> Shape {
    Shape::Tag {
        at: at(rect.left + 3.0, rect.top + 3.0),
        text: text.to_string(),
        color,
    }
}

fn handles(rect: Rect) -> Vec<Shape> {
    let (x, y) = (
        (rect.left + rect.right) / 2.0,
        (rect.top + rect.bottom) / 2.0,
    );
    [
        (rect.left, rect.top),
        (x, rect.top),
        (rect.right, rect.top),
        (rect.left, y),
        (rect.right, y),
        (rect.left, rect.bottom),
        (x, rect.bottom),
        (rect.right, rect.bottom),
    ]
    .map(|(x, y)| Shape::Box {
        rect: self::rect(x - 5.0, y - 5.0, x + 5.0, y + 5.0),
        line: Some(solid([0x3b, 0x82, 0xf6], 1.5)),
        fill: fill(WHITE, 1.0),
        radius: 1.0,
    })
    .to_vec()
}

#[test]
fn each_box_is_followed_by_its_tag() {
    Scene::new().assert(&[
        outline(FIRST, RED),
        tag(FIRST, "car", RED),
        outline(SECOND, GREEN),
        // The class has no name.
        tag(SECOND, "1", GREEN),
        redaction(None),
    ]);
}

#[test]
fn a_box_under_the_mouse_hides_the_others() {
    let mut scene = Scene::new();
    scene.move_to(100.0, 100.0);
    scene.assert(&[filled(FIRST, RED), tag(FIRST, "car", RED), redaction(None)]);
    scene.move_to(900.0, 100.0);
    scene.assert(&[redaction(Some(WHITE))]);
}

#[test]
fn a_row_under_the_mouse_does_the_same() {
    let mut scene = Scene::new();
    scene.gesture.hover(0, true);
    scene.assert(&[filled(FIRST, RED), tag(FIRST, "car", RED), redaction(None)]);
    scene.gesture.hover(0, false);
    scene.assert(&[
        outline(FIRST, RED),
        tag(FIRST, "car", RED),
        outline(SECOND, GREEN),
        tag(SECOND, "1", GREEN),
        redaction(None),
    ]);
}

#[test]
fn a_selected_box_has_handles() {
    let selected = |rect| plain(rect, Some(solid([0x3b, 0x82, 0xf6], 2.5)), None);
    let mut scene = Scene::new();
    scene.act(Action::SelectNext);
    // The selection wins over the box under the mouse.
    scene.move_to(500.0, 100.0);
    let mut expected = vec![selected(FIRST), tag(FIRST, "car", RED)];
    expected.extend(handles(FIRST));
    expected.push(redaction(None));
    scene.assert(&expected);

    scene.act(Action::SelectPrevious);
    let mut expected = vec![redaction(None)];
    expected.extend(handles(THIRD));
    scene.assert(&expected);

    // While it is moved, by 20 image pixels.
    let mut scene = Scene::new();
    scene.act(Action::SelectNext);
    scene.down(100.0, 100.0);
    scene.move_to(140.0, 140.0);
    let moved = rect(50.0, 50.0, 250.0, 250.0);
    let mut expected = vec![selected(moved), tag(moved, "car", RED)];
    expected.extend(handles(moved));
    expected.push(redaction(None));
    scene.assert(&expected);

    // While it is resized.
    let mut scene = Scene::new();
    scene.act(Action::SelectNext);
    scene.down(210.0, 210.0);
    scene.move_to(110.0, 310.0);
    let resized = rect(10.0, 10.0, 110.0, 310.0);
    let mut expected = vec![selected(resized), tag(resized, "car", RED)];
    expected.extend(handles(resized));
    expected.push(redaction(None));
    scene.assert(&expected);
}

#[test]
fn boxes_that_will_be_erased_are_red() {
    let erased = [0xef, 0x44, 0x44];
    let mut scene = Scene::new();
    scene.act(Action::ToggleErasing);
    scene.down(500.0, 100.0);
    scene.move_to(900.0, 150.0);
    scene.assert(&[
        outline(FIRST, RED),
        tag(FIRST, "car", RED),
        filled(SECOND, erased),
        tag(SECOND, "1", erased),
        redaction(Some(erased)),
        plain(
            rect(500.0, 100.0, 900.0, 150.0),
            Some(dashed(erased)),
            fill(erased, 0.08),
        ),
    ]);
}

#[test]
fn a_new_box_is_dashed() {
    let mut scene = Scene::new();
    scene.boxes.clear();
    let band = |right| plain(rect(100.0, 100.0, right, 200.0), Some(dashed(RED)), None);
    scene.down(100.0, 100.0);
    scene.move_to(102.0, 102.0);
    scene.assert(&[]);
    scene.move_to(300.0, 200.0);
    scene.assert(&[band(300.0)]);

    // After the first click.
    scene.with(|gesture, _| gesture.cancel());
    scene.down(100.0, 100.0);
    scene.up(100.0, 100.0);
    scene.move_to(400.0, 200.0);
    scene.assert(&[band(400.0)]);
}

#[test]
fn tags_and_boxes_can_be_hidden() {
    let mut scene = Scene::new();
    scene.act(Action::NextVisibility);
    scene.assert(&[outline(FIRST, RED), outline(SECOND, GREEN), redaction(None)]);

    scene.act(Action::NextVisibility);
    scene.act(Action::SelectNext);
    scene.assert(&[]);

    // What is being drawn and the crosshair stay.
    scene.act(Action::ToggleCrosshair);
    scene.down(100.0, 100.0);
    scene.move_to(300.0, 200.0);
    scene.assert(&[
        plain(rect(100.0, 100.0, 300.0, 200.0), Some(dashed(RED)), None),
        Shape::Crosshair {
            at: at(300.0, 200.0),
            color: [0x4a, 0xde, 0x80],
        },
    ]);
}

#[test]
fn the_crosshair_leaves_with_the_mouse() {
    let mut scene = Scene::new();
    scene.boxes.clear();
    scene.act(Action::ToggleCrosshair);
    scene.assert(&[]);
    scene.move_to(30.0, 40.0);
    scene.assert(&[Shape::Crosshair {
        at: at(30.0, 40.0),
        color: [0x4a, 0xde, 0x80],
    }]);
    scene.with(|gesture, _| gesture.mouse_left());
    scene.assert(&[]);
}
