//! What is drawn over the picture, as a list of simple shapes.

#[cfg(test)]
mod tests;

use ml_label::REDACT;
use ml_ui::view::Point;

use crate::colors::{Rgb, WHITE, class_color};
use crate::gesture::{Gesture, Picture, Visibility};
use crate::shape::{Handle, Rect};
use crate::tag::tag_text;

const SELECTED: Rgb = [0x3b, 0x82, 0xf6];
const ERASED: Rgb = [0xef, 0x44, 0x44];
const CROSSHAIR: Rgb = [0x4a, 0xde, 0x80];

const HANDLE_SIZE: f64 = 10.0;
/// From the corner of the box to the text of its tag.
const TAG_MARGIN: f64 = 3.0;

/// In canvas pixels. Later ones go over earlier ones.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Box {
        rect: Rect,
        line: Option<Line>,
        fill: Option<Fill>,
        /// Of the corners.
        radius: f64,
    },
    Tag {
        at: Point,
        text: String,
        color: Rgb,
    },
    /// Dashed lines through this point, from edge to edge of the canvas.
    Crosshair {
        at: Point,
        color: Rgb,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub color: Rgb,
    pub width: f64,
    pub is_dashed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    pub color: Rgb,
    pub opacity: f64,
}

pub fn shapes(gesture: &Gesture, picture: &Picture) -> Vec<Shape> {
    let mut shapes = Vec::new();
    if gesture.visibility() != Visibility::Hidden {
        add_boxes(&mut shapes, gesture, picture);
    }
    if let Some(rect) = gesture.drawn(picture) {
        let color = class_color(gesture.drawing_class());
        shapes.push(plain(rect, Some(dashed(color)), None));
    }
    if let Some(rect) = gesture.erased(picture) {
        shapes.push(plain(rect, Some(dashed(ERASED)), fill(ERASED, 0.08)));
    }
    if let Some(at) = gesture.mouse().filter(|_| gesture.has_crosshair()) {
        shapes.push(Shape::Crosshair {
            at,
            color: CROSSHAIR,
        });
    }
    shapes
}

fn add_boxes(shapes: &mut Vec<Shape>, gesture: &Gesture, picture: &Picture) {
    let (selected, hovered) = (gesture.selected(), gesture.hovered());
    // The others would be in the way.
    let focus = selected.or(hovered);
    let touched = gesture.touched(picture);
    for (index, label) in picture.boxes.iter().enumerate() {
        let is_redaction = label.class == REDACT;
        if !is_redaction && focus.is_some_and(|focus| focus != index) {
            continue;
        }
        let rect = gesture
            .rect_of(index, label, picture.place.image)
            .to_canvas(picture.place.view);
        let is_selected = selected == Some(index);
        let is_hovered = hovered == Some(index);
        let is_touched = touched.binary_search(&index).is_ok();
        let color = if is_touched {
            ERASED
        } else {
            class_color(label.class)
        };
        shapes.push(if is_redaction {
            let line = (is_touched || is_hovered).then(|| solid(color, 2.0));
            plain(rect, line, fill(WHITE, 1.0))
        } else if is_selected {
            plain(rect, Some(solid(SELECTED, 2.5)), None)
        } else {
            let fill = fill(color, 0.15).filter(|_| is_touched || is_hovered);
            plain(rect, Some(solid(color, 1.5)), fill)
        });
        if gesture.visibility() == Visibility::All
            && let Some(text) = tag_text(label, picture.names)
        {
            shapes.push(Shape::Tag {
                at: Point {
                    x: rect.left + TAG_MARGIN,
                    y: rect.top + TAG_MARGIN,
                },
                text,
                color,
            });
        }
        if is_selected {
            shapes.extend(Handle::ALL.map(|handle| handle_shape(handle.center(rect))));
        }
    }
}

fn handle_shape(center: Point) -> Shape {
    let half = HANDLE_SIZE / 2.0;
    Shape::Box {
        rect: Rect {
            left: center.x - half,
            top: center.y - half,
            right: center.x + half,
            bottom: center.y + half,
        },
        line: Some(solid(SELECTED, 1.5)),
        fill: fill(WHITE, 1.0),
        radius: 1.0,
    }
}

fn plain(rect: Rect, line: Option<Line>, fill: Option<Fill>) -> Shape {
    Shape::Box {
        rect,
        line,
        fill,
        radius: 0.0,
    }
}

fn solid(color: Rgb, width: f64) -> Line {
    Line {
        color,
        width,
        is_dashed: false,
    }
}

fn dashed(color: Rgb) -> Line {
    Line {
        color,
        width: 1.5,
        is_dashed: true,
    }
}

fn fill(color: Rgb, opacity: f64) -> Option<Fill> {
    Some(Fill { color, opacity })
}
