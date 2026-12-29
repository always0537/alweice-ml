use gpui_kit::Bounds;
use ml_label::{BoxLabels, REDACT};
use ml_ui::view::View;

use super::*;
use crate::edit::apply;

const IMAGE: (u32, u32) = (1000, 500);

/// Holds the mouse over an image of 1000 × 500 and makes the edits. Canvas and
/// image pixels are the same at first.
struct Hand {
    gesture: Gesture,
    labels: BoxLabels,
    before: Vec<BoxLabels>,
    undone: Vec<BoxLabels>,
    place: Place,
    names: Vec<String>,
    can_edit: bool,
    ctrl: bool,
}

/// What the function gets besides the gesture. A method would borrow all of it.
macro_rules! picture {
    ($hand:expr) => {
        &Picture {
            place: &$hand.place,
            boxes: &$hand.labels.boxes,
            names: &$hand.names,
            can_edit: $hand.can_edit,
        }
    };
}

type Edges = [f64; 4];

impl Hand {
    /// The boxes have the class 1.
    fn new(boxes: &[Edges]) -> Self {
        Self {
            gesture: Gesture::new(CharacterKeys::None),
            labels: BoxLabels {
                boxes: boxes.iter().map(|edges| label(1, *edges)).collect(),
                kept: vec![],
            },
            before: vec![],
            undone: vec![],
            place: Place {
                view: View {
                    scale: 1.0,
                    origin: at(0.0, 0.0),
                },
                image: IMAGE,
                area: Bounds::default(),
            },
            names: vec![],
            can_edit: true,
            ctrl: false,
        }
    }

    fn down(&mut self, x: f64, y: f64) {
        let wish = self.gesture.mouse_down(at(x, y), self.ctrl, picture!(self));
        self.grant(wish);
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.gesture.mouse_move(at(x, y), self.ctrl, picture!(self));
    }

    fn up(&mut self, x: f64, y: f64) {
        let wish = self.gesture.mouse_up(at(x, y), picture!(self));
        self.grant(wish);
    }

    fn click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.down(x, y);
        self.up(x, y);
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.move_to(from.0, from.1);
        self.down(from.0, from.1);
        self.move_to((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.move_to(to.0, to.1);
        self.up(to.0, to.1);
    }

    /// The wish, when it is not one for an edit.
    fn right_click(&mut self, x: f64, y: f64) -> Option<Wish> {
        assert!(!self.gesture.right_down());
        let wish = self.gesture.right_click(at(x, y), picture!(self));
        self.grant(wish)
    }

    fn act(&mut self, action: Action) {
        let wish = self.gesture.act(action, &self.labels.boxes);
        self.grant(wish);
    }

    fn grant(&mut self, wish: Option<Wish>) -> Option<Wish> {
        match wish? {
            Wish::Edit(edit) => {
                if let Some(new) = apply(&edit, &self.labels, IMAGE) {
                    self.before.push(mem::replace(&mut self.labels, new));
                    self.gesture.edited(&edit, self.labels.boxes.len());
                }
            }
            Wish::Undo => {
                if let Some(labels) = self.before.pop() {
                    self.undone.push(mem::replace(&mut self.labels, labels));
                    self.gesture.restored();
                }
            }
            Wish::Redo => {
                if let Some(labels) = self.undone.pop() {
                    self.before.push(mem::replace(&mut self.labels, labels));
                    self.gesture.restored();
                }
            }
            other => return Some(other),
        }
        None
    }

    /// In whole image pixels.
    fn boxes(&self) -> Vec<Edges> {
        let edges = |label| {
            let rect = Rect::of(label, IMAGE);
            [rect.left, rect.top, rect.right, rect.bottom].map(f64::round)
        };
        self.labels.boxes.iter().map(edges).collect()
    }

    fn edits(&self) -> usize {
        self.before.len()
    }

    fn cursor(&self, x: f64, y: f64) -> CursorStyle {
        self.gesture.cursor(at(x, y), self.ctrl, picture!(self))
    }

    fn is_idle(&self) -> bool {
        matches!(self.gesture.state, State::Idle)
    }

    /// 50 canvas pixels per image pixel, with the image point (100, 100) at the
    /// top left corner.
    fn zoom_in(&mut self) {
        self.place.view = View {
            scale: 50.0,
            origin: at(-5000.0, -5000.0),
        };
    }
}

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn label(class: u32, [left, top, right, bottom]: Edges) -> LabelBox {
    LabelBox::from_pixels(class, left, top, right, bottom, IMAGE).unwrap()
}

const BOX: Edges = [100.0, 100.0, 200.0, 180.0];

#[test]
fn dragging_draws_a_box() {
    for (from, to, expected) in [
        ((100.0, 50.0), (300.0, 200.0), [100.0, 50.0, 300.0, 200.0]),
        ((300.0, 200.0), (100.0, 50.0), [100.0, 50.0, 300.0, 200.0]),
        (
            (900.0, 400.0),
            (1300.0, 900.0),
            [900.0, 400.0, 1000.0, 500.0],
        ),
        ((-50.0, -20.0), (80.0, 90.0), [0.0, 0.0, 80.0, 90.0]),
    ] {
        let mut hand = Hand::new(&[BOX]);
        hand.ctrl = true;
        hand.drag(from, to);
        assert_eq!(hand.boxes(), [BOX, expected]);
        assert_eq!(hand.labels.boxes[1].class, 0);
        assert_eq!(hand.gesture.selected(), Some(1));
        assert!(hand.is_idle());
    }
}

#[test]
fn a_box_starts_at_the_same_place_of_the_image_after_zooming() {
    let mut hand = Hand::new(&[]);
    hand.down(100.0, 100.0);
    hand.move_to(120.0, 120.0);
    hand.zoom_in();
    hand.move_to(500.0, 250.0);
    hand.up(500.0, 250.0);
    assert_eq!(hand.boxes(), [[100.0, 100.0, 110.0, 105.0]]);
}

#[test]
fn two_clicks_draw_a_box_at_the_second_press() {
    let mut hand = Hand::new(&[]);
    hand.click(100.0, 50.0);
    hand.move_to(300.0, 200.0);
    assert_eq!(hand.edits(), 0);
    hand.down(300.0, 200.0);
    assert_eq!(hand.boxes(), [[100.0, 50.0, 300.0, 200.0]]);
    hand.move_to(400.0, 300.0);
    hand.up(400.0, 300.0);
    assert_eq!(hand.boxes(), [[100.0, 50.0, 300.0, 200.0]]);
    assert!(hand.is_idle());
}

#[test]
fn a_double_click_on_nothing_leaves_nothing_behind() {
    let mut hand = Hand::new(&[]);
    hand.click(100.0, 50.0);
    hand.click(101.0, 50.0);
    assert!(hand.is_idle());
    assert_eq!(hand.edits(), 0);
}

#[test]
fn five_pixels_are_still_a_click() {
    let mut hand = Hand::new(&[]);
    hand.down(100.0, 100.0);
    hand.move_to(103.0, 104.0);
    hand.up(103.0, 104.0);
    assert!(matches!(hand.gesture.state, State::Placed(_)));
    // From where the button went down, not from where it was released.
    hand.down(150.0, 150.0);
    assert_eq!(hand.boxes(), [[100.0, 100.0, 150.0, 150.0]]);

    let mut hand = Hand::new(&[]);
    hand.down(100.0, 100.0);
    hand.move_to(106.0, 106.0);
    hand.up(106.0, 106.0);
    assert_eq!(hand.boxes(), [[100.0, 100.0, 106.0, 106.0]]);

    let mut hand = Hand::new(&[]);
    hand.down(100.0, 100.0);
    hand.move_to(110.0, 110.0);
    hand.move_to(101.0, 101.0);
    hand.up(101.0, 101.0);
    assert!(hand.is_idle(), "it became a click again");
}

#[test]
fn a_box_has_at_least_six_canvas_pixels_and_one_image_pixel() {
    for (to, count) in [(5.9, 0), (6.0, 1)] {
        let mut hand = Hand::new(&[]);
        hand.drag((100.0, 100.0), (100.0 + to, 200.0));
        assert_eq!(hand.boxes().len(), count, "{to} pixels wide");
        let mut hand = Hand::new(&[]);
        hand.drag((100.0, 100.0), (200.0, 100.0 + to));
        assert_eq!(hand.boxes().len(), count, "{to} pixels high");
    }
    // Only what is inside the image counts.
    let mut hand = Hand::new(&[]);
    hand.drag((-100.0, 100.0), (5.0, 200.0));
    hand.drag((-100.0, 100.0), (-20.0, 200.0));
    assert_eq!(hand.edits(), 0);

    let mut hand = Hand::new(&[]);
    hand.zoom_in();
    hand.drag((100.0, 100.0), (110.0, 300.0));
    assert_eq!(hand.edits(), 0);
}

#[test]
fn ctrl_draws_over_another_box() {
    let mut hand = Hand::new(&[BOX, [300.0, 100.0, 400.0, 200.0]]);
    hand.click(350.0, 150.0);
    assert_eq!(hand.gesture.selected(), Some(1));
    hand.move_to(120.0, 120.0);
    assert_eq!(hand.gesture.hovered(), Some(0));

    hand.ctrl = true;
    hand.down(120.0, 120.0);
    assert_eq!(hand.gesture.selected(), None);
    assert_eq!(hand.gesture.hovered(), None);
    hand.move_to(150.0, 150.0);
    hand.up(150.0, 150.0);
    assert_eq!(hand.boxes()[2], [120.0, 120.0, 150.0, 150.0]);
    assert_eq!(hand.gesture.selected(), Some(2));
}

#[test]
fn the_first_drag_only_selects() {
    let mut hand = Hand::new(&[BOX]);
    hand.drag((150.0, 140.0), (250.0, 240.0));
    assert_eq!(hand.gesture.selected(), Some(0));
    assert_eq!(hand.edits(), 0);
    assert!(hand.is_idle());
}

#[test]
fn a_selected_box_moves_and_stays_inside() {
    for (to, expected) in [
        ((160.0, 155.0), [110.0, 115.0, 210.0, 195.0]),
        ((-900.0, 145.0), [0.0, 105.0, 100.0, 185.0]),
        ((5000.0, 5000.0), [900.0, 420.0, 1000.0, 500.0]),
    ] {
        let mut hand = Hand::new(&[BOX]);
        hand.click(150.0, 140.0);
        hand.drag((150.0, 140.0), to);
        assert_eq!(hand.boxes(), [expected]);
        assert_eq!(hand.gesture.selected(), Some(0));
        assert_eq!(hand.labels.boxes[0].class, 1);
    }
}

/// The second place is on a handle, but not at its center.
const BOX_AND_HANDLE: [(f64, f64); 2] = [(150.0, 140.0), (203.0, 183.0)];

#[test]
fn a_shaky_click_on_the_selected_box_is_no_edit() {
    for (x, y) in BOX_AND_HANDLE {
        for (right, down) in [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.0, -2.0), (1.4, 1.4)] {
            // One canvas pixel is five image pixels.
            for scale in [1.0, 0.2] {
                let mut hand = Hand::new(&[BOX]);
                hand.place.view = View {
                    scale,
                    origin: at(x - x * scale, y - y * scale),
                };
                hand.act(Action::SelectNext);
                hand.down(x, y);
                hand.move_to(x + right, y + down);
                hand.up(x + right, y + down);
                assert!(hand.is_idle());
                assert_eq!(hand.gesture.selected(), Some(0));
                assert_eq!(hand.edits(), 0, "{x} {y}, {right} {down}, {scale}");
            }
        }
    }
}

#[test]
fn a_drag_begins_after_two_pixels_and_does_not_lose_them() {
    for ((x, y), expected) in BOX_AND_HANDLE
        .into_iter()
        .zip([[103.0, 100.0, 203.0, 180.0], [100.0, 100.0, 206.0, 183.0]])
    {
        let mut hand = Hand::new(&[BOX]);
        hand.act(Action::SelectNext);
        hand.drag((x, y), (x + 3.0, y));
        assert_eq!(hand.boxes(), [expected]);
    }
    // Back to where it began.
    let mut hand = Hand::new(&[BOX]);
    hand.act(Action::SelectNext);
    hand.down(150.0, 140.0);
    hand.move_to(170.0, 160.0);
    hand.move_to(151.0, 140.0);
    hand.up(150.0, 140.0);
    assert_eq!((hand.boxes(), hand.edits()), (vec![BOX], 0));
}

#[test]
fn a_box_wider_than_the_image_can_be_moved() {
    let mut hand = Hand::new(&[]);
    hand.labels = BoxLabels::parse("0 0.5 0.5 1.000001 1");
    assert_eq!(hand.labels.boxes.len(), 1);
    hand.click(500.0, 250.0);
    hand.drag((500.0, 250.0), (600.0, 300.0));
    assert_eq!(hand.boxes(), [[0.0, 0.0, 1000.0, 500.0]]);
}

#[test]
fn each_handle_changes_its_own_edges() {
    for (handle, expected) in [
        ((100.0, 100.0), [110.0, 120.0, 200.0, 180.0]),
        ((150.0, 100.0), [100.0, 120.0, 200.0, 180.0]),
        ((200.0, 100.0), [100.0, 120.0, 210.0, 180.0]),
        ((100.0, 140.0), [110.0, 100.0, 200.0, 180.0]),
        ((200.0, 140.0), [100.0, 100.0, 210.0, 180.0]),
        ((100.0, 180.0), [110.0, 100.0, 200.0, 200.0]),
        ((150.0, 180.0), [100.0, 100.0, 200.0, 200.0]),
        ((200.0, 180.0), [100.0, 100.0, 210.0, 200.0]),
    ] {
        let mut hand = Hand::new(&[BOX]);
        hand.click(150.0, 140.0);
        hand.drag(handle, (handle.0 + 10.0, handle.1 + 20.0));
        assert_eq!(hand.boxes(), [expected], "{handle:?}");
        assert_eq!(hand.gesture.selected(), Some(0));
        assert_eq!(hand.labels.boxes[0].class, 1);
    }
}

#[test]
fn a_handle_can_go_past_the_other_side_and_the_image() {
    for (from, to, expected) in [
        ((100.0, 140.0), (260.0, 0.0), [200.0, 100.0, 260.0, 180.0]),
        ((150.0, 180.0), (0.0, 40.0), [100.0, 40.0, 200.0, 100.0]),
        ((100.0, 100.0), (250.0, 230.0), [200.0, 180.0, 250.0, 230.0]),
        (
            (200.0, 180.0),
            (2000.0, 900.0),
            [100.0, 100.0, 1000.0, 500.0],
        ),
        ((100.0, 100.0), (-50.0, -50.0), [0.0, 0.0, 200.0, 180.0]),
    ] {
        let mut hand = Hand::new(&[BOX]);
        hand.click(150.0, 140.0);
        hand.drag(from, to);
        assert_eq!(hand.boxes(), [expected], "{from:?} to {to:?}");
    }
}

#[test]
fn a_box_cannot_become_too_small() {
    for to in [(194.5, 140.0), (205.5, 140.0)] {
        let mut hand = Hand::new(&[BOX]);
        hand.click(150.0, 140.0);
        hand.drag((100.0, 140.0), to);
        assert_eq!((hand.boxes(), hand.edits()), (vec![BOX], 0));
    }

    // Enlarged 50 times, the box goes from 100 to 250 in canvas pixels.
    let small = [102.0, 102.0, 105.0, 105.0];
    let mut hand = Hand::new(&[small]);
    hand.zoom_in();
    hand.click(150.0, 200.0);
    assert_eq!(hand.gesture.selected(), Some(0));
    hand.drag((100.0, 175.0), (240.0, 175.0));
    assert_eq!((hand.boxes(), hand.edits()), (vec![small], 0));
}

const THREE: [Edges; 3] = [
    [100.0, 100.0, 200.0, 200.0],
    [300.0, 100.0, 400.0, 200.0],
    [500.0, 100.0, 600.0, 200.0],
];

#[test]
fn erasing_removes_what_it_touches_in_one_edit() {
    for (to, expected) in [
        ((153.0, 154.0), &THREE[..]),
        ((350.0, 160.0), &THREE[2..]),
        // Only the edge.
        ((300.0, 160.0), &THREE[2..]),
        ((299.0, 160.0), &THREE[1..]),
    ] {
        let mut hand = Hand::new(&THREE);
        hand.labels.boxes[1].class = REDACT;
        hand.act(Action::ToggleErasing);
        hand.drag((150.0, 150.0), to);
        assert_eq!(hand.boxes(), expected, "{to:?}");
        assert_eq!(hand.edits(), usize::from(expected.len() < 3));
        assert!(hand.gesture.is_erasing());
        assert!(hand.is_idle());
        hand.act(Action::Undo);
        assert_eq!(hand.boxes(), THREE);
    }
}

#[test]
fn nothing_is_deleted_without_a_selection() {
    let mut hand = Hand::new(&THREE);
    // Pointing at a box does not select it.
    hand.move_to(150.0, 150.0);
    hand.act(Action::Delete);
    assert_eq!((hand.boxes(), hand.edits()), (THREE.to_vec(), 0));
}

/// Everything that can be going on, each with the position for the release.
fn unfinished() -> Vec<(&'static str, Hand, (f64, f64))> {
    let with = |start: fn(&mut Hand)| {
        let mut hand = Hand::new(&THREE);
        start(&mut hand);
        assert!(!hand.is_idle());
        hand
    };
    vec![
        ("pressed", with(|hand| hand.down(20.0, 20.0)), (21.0, 21.0)),
        (
            "drawing",
            with(|hand| {
                hand.down(20.0, 20.0);
                hand.move_to(80.0, 80.0);
            }),
            (90.0, 90.0),
        ),
        ("placed", with(|hand| hand.click(20.0, 20.0)), (90.0, 90.0)),
        (
            "moving",
            with(|hand| {
                hand.click(150.0, 150.0);
                hand.down(150.0, 150.0);
                hand.move_to(170.0, 170.0);
            }),
            (180.0, 180.0),
        ),
        (
            "resizing",
            with(|hand| {
                hand.click(150.0, 150.0);
                hand.down(100.0, 100.0);
                hand.move_to(120.0, 120.0);
            }),
            (130.0, 130.0),
        ),
        (
            "erasing",
            with(|hand| {
                hand.act(Action::ToggleErasing);
                hand.down(20.0, 20.0);
                hand.move_to(150.0, 150.0);
            }),
            (350.0, 150.0),
        ),
    ]
}

type Interruption = fn(&mut Hand);

#[test]
fn everything_else_drops_what_is_going_on() {
    let interruptions: [(&str, Interruption); 9] = [
        ("cancel", |hand| hand.gesture.cancel()),
        ("another image", |hand| hand.gesture.another_image()),
        ("undo", |hand| hand.act(Action::Undo)),
        ("redo", |hand| hand.act(Action::Redo)),
        ("erase mode", |hand| hand.act(Action::ToggleErasing)),
        ("delete", |hand| hand.act(Action::Delete)),
        ("clear", |hand| hand.act(Action::Clear)),
        ("previous", |hand| hand.act(Action::SelectPrevious)),
        ("next", |hand| hand.act(Action::SelectNext)),
    ];
    for (interruption, interrupt) in interruptions {
        for (doing, mut hand, (x, y)) in unfinished() {
            interrupt(&mut hand);
            assert!(hand.is_idle(), "{interruption} while {doing}");
            let boxes = hand.boxes();
            hand.move_to(x, y);
            hand.up(x, y);
            assert_eq!(hand.boxes(), boxes, "{interruption} while {doing}");
            assert!(hand.is_idle(), "{interruption} while {doing}");
        }
    }
}

#[test]
fn a_deleted_box_does_not_pass_its_move_on() {
    let mut hand = Hand::new(&THREE);
    hand.click(150.0, 150.0);
    hand.down(150.0, 150.0);
    hand.move_to(170.0, 170.0);
    hand.act(Action::Delete);
    hand.up(190.0, 190.0);
    assert_eq!(hand.boxes(), THREE[1..]);
}

#[test]
fn a_box_keeps_the_class_it_gets_while_it_moves() {
    let mut hand = Hand::new(&[BOX]);
    hand.click(150.0, 140.0);
    hand.down(150.0, 140.0);
    hand.move_to(160.0, 150.0);
    hand.labels.boxes[0].class = 7;
    hand.up(160.0, 150.0);
    assert_eq!(hand.labels.boxes, [label(7, [110.0, 110.0, 210.0, 190.0])]);
}

#[test]
fn the_right_button_cancels() {
    for (doing, mut hand, (x, y)) in unfinished() {
        let selected = hand.gesture.selected();
        if doing == "erasing" {
            assert!(hand.gesture.right_down());
        } else {
            assert_eq!(hand.right_click(x, y), None, "{doing}");
        }
        assert!(hand.is_idle(), "{doing}");
        hand.up(x, y);
        assert_eq!(hand.edits(), 0, "{doing}");
        assert_eq!(hand.gesture.selected(), selected, "{doing}");
    }
}

#[test]
fn the_right_button_deletes_selects_and_asks_for_classes() {
    // The tag is 28 pixels wide and 16 high.
    let on_tag = (110.0, 110.0);
    let choose_box = Some(Wish::ChooseBoxClass {
        index: 0,
        at: at(110.0, 110.0),
    });
    let choose_drawing = |x, y| Some(Wish::ChooseDrawingClass { at: at(x, y) });

    let mut hand = Hand::new(&THREE);
    assert_eq!(hand.right_click(on_tag.0, on_tag.1), choose_box);
    hand.click(150.0, 150.0);
    assert_eq!(hand.right_click(on_tag.0, on_tag.1), choose_box);
    assert_eq!(hand.gesture.selected(), Some(0));

    // Another box is only selected, also on its tag.
    assert_eq!(hand.right_click(310.0, 110.0), None);
    assert_eq!((hand.gesture.selected(), hand.edits()), (Some(1), 0));

    assert_eq!(hand.right_click(20.0, 30.0), choose_drawing(20.0, 30.0));
    assert_eq!((hand.gesture.selected(), hand.edits()), (None, 0));

    assert_eq!(hand.right_click(350.0, 150.0), None);
    assert_eq!(hand.boxes(), [THREE[0], THREE[2]]);
    hand.click(150.0, 150.0);
    assert_eq!(hand.right_click(150.0, 150.0), None);
    assert_eq!(hand.boxes(), [THREE[2]]);

    // Without a tag, its place is a part of the box.
    let mut hand = Hand::new(&THREE);
    hand.labels.boxes[0].class = REDACT;
    assert_eq!(hand.right_click(on_tag.0, on_tag.1), None);
    assert_eq!(hand.boxes(), THREE[1..]);
    hand.act(Action::NextVisibility);
    assert_eq!(hand.right_click(310.0, 110.0), None);
    assert_eq!(hand.boxes(), THREE[2..]);

    // A longer name makes a wider tag.
    let mut hand = Hand::new(&THREE);
    hand.names = vec!["car".to_string(), "fire engine".to_string()];
    assert!(hand.right_click(170.0, 110.0).is_some());
}

#[test]
fn locked_images_ignore_the_buttons() {
    let mut hand = Hand::new(&[]);
    hand.can_edit = false;
    hand.drag((100.0, 100.0), (300.0, 300.0));
    assert!(hand.is_idle());
    assert_eq!(hand.right_click(100.0, 100.0), None);
    assert_eq!(hand.edits(), 0);
    assert_eq!(hand.cursor(100.0, 100.0), CursorStyle::Arrow);
}

#[test]
fn hidden_boxes_cannot_be_reached() {
    let hidden = || {
        let mut hand = Hand::new(&THREE);
        hand.act(Action::NextVisibility);
        hand.act(Action::NextVisibility);
        hand
    };
    let mut hand = hidden();
    hand.move_to(150.0, 150.0);
    assert_eq!(hand.gesture.hovered(), None);
    assert_eq!(hand.cursor(150.0, 150.0), CursorStyle::Crosshair);
    hand.down(150.0, 150.0);
    assert_eq!(hand.gesture.selected(), None);
    hand.move_to(180.0, 180.0);
    hand.up(180.0, 180.0);
    assert_eq!(hand.boxes()[3], [150.0, 150.0, 180.0, 180.0]);

    let mut hand = hidden();
    let choice = hand.right_click(150.0, 150.0);
    assert!(matches!(choice, Some(Wish::ChooseDrawingClass { .. })));
    hand.act(Action::ToggleErasing);
    hand.drag((50.0, 50.0), (700.0, 300.0));
    assert_eq!(hand.boxes(), THREE);

    // The keys still reach them.
    hand.act(Action::SelectNext);
    hand.act(Action::Delete);
    assert_eq!(hand.boxes(), THREE[1..]);

    // They can also be hidden after the start.
    let mut hand = Hand::new(&THREE);
    hand.act(Action::ToggleErasing);
    hand.down(50.0, 50.0);
    hand.move_to(700.0, 300.0);
    hand.act(Action::NextVisibility);
    hand.act(Action::NextVisibility);
    hand.up(700.0, 300.0);
    assert_eq!(hand.boxes(), THREE);
}

#[test]
fn the_mouse_hovers_only_when_it_could_select() {
    let mut hand = Hand::new(&THREE);
    let hovered = |hand: &mut Hand| {
        hand.move_to(150.0, 150.0);
        hand.gesture.hovered()
    };
    assert_eq!(hovered(&mut hand), Some(0));
    hand.ctrl = true;
    assert_eq!(hovered(&mut hand), None);
    hand.ctrl = false;
    hand.act(Action::ToggleErasing);
    assert_eq!(hovered(&mut hand), None);
    hand.act(Action::Leave);
    assert_eq!(hovered(&mut hand), Some(0));
    hand.gesture.mouse_left();
    assert_eq!((hand.gesture.hovered(), hand.gesture.mouse()), (None, None));

    // After the first corner of a box, too.
    hand.click(20.0, 20.0);
    assert_eq!(hovered(&mut hand), Some(0));
}

#[test]
fn an_edit_ends_the_hovering() {
    let mut hand = Hand::new(&THREE);
    hand.click(150.0, 150.0);
    hand.drag((150.0, 150.0), (160.0, 160.0));
    assert_eq!(hand.gesture.hovered(), None);
    hand.move_to(160.0, 160.0);
    assert_eq!(hand.gesture.hovered(), Some(0));
    hand.act(Action::Undo);
    assert_eq!(
        (hand.gesture.hovered(), hand.gesture.selected()),
        (None, None)
    );
}

#[test]
fn leaving_goes_one_step_at_a_time() {
    let mut hand = Hand::new(&THREE);
    hand.act(Action::ToggleErasing);
    hand.down(20.0, 20.0);
    hand.act(Action::Leave);
    assert!(hand.is_idle() && hand.gesture.is_erasing());
    hand.act(Action::Leave);
    assert!(!hand.gesture.is_erasing());

    hand.click(150.0, 150.0);
    hand.down(150.0, 150.0);
    hand.act(Action::Leave);
    assert_eq!(hand.gesture.selected(), Some(0));
    hand.act(Action::Leave);
    assert_eq!(hand.gesture.selected(), None);
}

#[test]
fn the_cursor_shows_what_a_press_would_do() {
    let mut hand = Hand::new(&THREE);
    hand.move_to(20.0, 20.0);
    assert_eq!(hand.cursor(20.0, 20.0), CursorStyle::Crosshair);
    hand.move_to(150.0, 150.0);
    assert_eq!(hand.cursor(150.0, 150.0), CursorStyle::PointingHand);
    // Not selected yet, so it has no handles.
    assert_eq!(hand.cursor(100.0, 100.0), CursorStyle::PointingHand);

    hand.click(150.0, 150.0);
    for (x, y, expected) in [
        (100.0, 100.0, CursorStyle::ResizeUpLeftDownRight),
        (150.0, 100.0, CursorStyle::ResizeUpDown),
        (200.0, 100.0, CursorStyle::ResizeUpRightDownLeft),
        (100.0, 150.0, CursorStyle::ResizeLeftRight),
        (200.0, 150.0, CursorStyle::ResizeLeftRight),
        (100.0, 200.0, CursorStyle::ResizeUpRightDownLeft),
        (150.0, 200.0, CursorStyle::ResizeUpDown),
        (200.0, 200.0, CursorStyle::ResizeUpLeftDownRight),
    ] {
        assert_eq!(hand.cursor(x, y), expected);
        // While it is dragged, wherever the mouse is.
        hand.down(x, y);
        assert_eq!(hand.cursor(700.0, 400.0), expected);
        hand.gesture.cancel();
    }

    hand.ctrl = true;
    assert_eq!(hand.cursor(100.0, 100.0), CursorStyle::Crosshair);
    hand.ctrl = false;

    hand.down(150.0, 150.0);
    assert_eq!(hand.cursor(700.0, 400.0), CursorStyle::PointingHand);
    hand.gesture.cancel();

    for (doing, hand, _) in unfinished() {
        if ["drawing", "placed", "erasing"].contains(&doing) {
            assert_eq!(hand.cursor(150.0, 150.0), CursorStyle::Crosshair, "{doing}");
        }
    }

    hand.act(Action::ToggleErasing);
    hand.move_to(150.0, 150.0);
    assert_eq!(hand.cursor(150.0, 150.0), CursorStyle::Crosshair);
    hand.can_edit = false;
    assert_eq!(hand.cursor(150.0, 150.0), CursorStyle::Arrow);
}

#[test]
fn the_arrow_keys_go_around() {
    for (count, clicked, previous, next) in [
        (3, None, Some(2), Some(0)),
        (3, Some(0), Some(2), Some(1)),
        (3, Some(1), Some(0), Some(2)),
        (3, Some(2), Some(1), Some(0)),
        (1, None, Some(0), Some(0)),
        (1, Some(0), Some(0), Some(0)),
        (0, None, None, None),
    ] {
        for (action, expected) in [
            (Action::SelectPrevious, previous),
            (Action::SelectNext, next),
        ] {
            let mut hand = Hand::new(&THREE[..count]);
            if let Some(index) = clicked {
                hand.click(150.0 + 200.0 * index as f64, 150.0);
            }
            assert_eq!(hand.gesture.selected(), clicked);
            hand.act(action);
            assert_eq!(hand.gesture.selected(), expected, "{count} {clicked:?}");
        }
    }
}

#[test]
fn a_class_goes_to_the_selected_box_or_to_the_boxes_to_come() {
    let mut hand = Hand::new(&[BOX, [300.0, 100.0, 400.0, 180.0]]);
    let classes = |hand: &Hand| -> Vec<u32> {
        let boxes = hand.labels.boxes.iter();
        boxes.map(|label| label.class).collect()
    };
    hand.act(Action::SelectNext);
    hand.act(Action::SetClass(REDACT));
    assert_eq!(classes(&hand), [REDACT, 1]);
    assert_eq!(hand.gesture.selected(), Some(0));
    assert_eq!(hand.gesture.drawing_class(), 0);

    hand.act(Action::Leave);
    hand.act(Action::SetClass(5));
    assert_eq!(classes(&hand), [REDACT, 1]);
    hand.down(500.0, 100.0);
    hand.move_to(550.0, 150.0);
    hand.act(Action::SetClass(7));
    hand.up(600.0, 200.0);
    assert_eq!(classes(&hand), [REDACT, 1, 7]);
}

#[test]
fn the_list_and_the_canvas_share_the_hovering() {
    let mut hand = Hand::new(&[BOX, [300.0, 100.0, 400.0, 180.0]]);
    hand.gesture.hover(0, true);
    assert_eq!(hand.gesture.hovered(), Some(0));
    // The mouse can come to the next one before it leaves this one.
    hand.gesture.hover(1, true);
    hand.gesture.hover(0, false);
    assert_eq!(hand.gesture.hovered(), Some(1));
    hand.gesture.hover(1, false);
    assert_eq!(hand.gesture.hovered(), None);

    hand.gesture.hover(1, true);
    hand.move_to(150.0, 140.0);
    hand.gesture.hover(1, false);
    assert_eq!(hand.gesture.hovered(), Some(0));

    // The mouse does not leave a row that goes away.
    hand.gesture.hover(1, true);
    hand.act(Action::SelectPrevious);
    hand.act(Action::Delete);
    assert_eq!(hand.gesture.hovered(), None);
}

#[test]
fn the_list_does_not_hover_during_a_drag() {
    let mut hand = Hand::new(&[BOX]);
    hand.down(300.0, 200.0);
    hand.move_to(350.0, 250.0);
    hand.gesture.hover(0, true);
    assert_eq!(hand.gesture.hovered(), None);
}
