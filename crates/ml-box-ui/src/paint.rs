//! Puts the shapes of a scene on the screen.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Background, BorderStyle, Bounds, FontWeight, Hsla, PathBuilder, Pixels, Point,
    SharedString, TextAlign, TextRun, Window, black, div, point, px, quad, rgb, size,
    transparent_black,
};
use ml_ui::view;

use crate::colors::Rgb;
use crate::scene::{Line, Shape};
use crate::shape::Rect;

const DOT: Pixels = px(10.0);
const GRAY: u32 = 0x71717a;
const TAG_SIZE: Pixels = px(11.0);
const TAG_LINE_HEIGHT: Pixels = px(14.0);

pub fn to_hsla([red, green, blue]: Rgb) -> Hsla {
    rgb(u32::from_be_bytes([0, red, green, blue])).into()
}

/// Shows the color of a class next to its name.
pub fn dot(color: Rgb) -> impl IntoElement {
    div()
        .flex_none()
        .size(DOT)
        .rounded_full()
        .bg(to_hsla(color))
}

/// Stands for all classes.
pub fn gray_dot() -> impl IntoElement {
    div().flex_none().size(DOT).rounded_full().bg(rgb(GRAY))
}

/// Stands for no class.
pub fn hollow_dot() -> impl IntoElement {
    div()
        .flex_none()
        .size(DOT)
        .rounded_full()
        .border_1()
        .border_color(rgb(GRAY))
}

/// `area` is the canvas, in window coordinates.
pub fn paint(shapes: Vec<Shape>, area: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    for shape in shapes {
        match shape {
            Shape::Box {
                rect,
                line,
                fill,
                radius,
            } => {
                let background = fill.map_or(transparent_black(), |fill| {
                    to_hsla(fill.color).opacity(fill.opacity as f32)
                });
                paint_box(rect, line, background, radius, area, window);
            }
            Shape::Tag { at, text, color } => {
                paint_tag(in_window(at, area), text, to_hsla(color), window, cx);
            }
            Shape::Crosshair { at, color } => {
                let at = in_window(at, area);
                let color = to_hsla(color);
                dash(
                    point(area.left(), at.y),
                    point(area.right(), at.y),
                    color,
                    window,
                );
                dash(
                    point(at.x, area.top()),
                    point(at.x, area.bottom()),
                    color,
                    window,
                );
            }
        }
    }
}

pub fn in_window(at: view::Point, area: Bounds<Pixels>) -> Point<Pixels> {
    area.origin + point(px(at.x as f32), px(at.y as f32))
}

fn paint_box(
    rect: Rect,
    line: Option<Line>,
    background: impl Into<Background>,
    radius: f64,
    area: Bounds<Pixels>,
    window: &mut Window,
) {
    let width = line.map_or(0.0, |line| line.width);
    // GPUI draws a border inside the bounds. The middle of the line belongs on
    // the edge of the box.
    let half = width / 2.0;
    let start = view::Point {
        x: rect.left - half,
        y: rect.top - half,
    };
    let bounds = Bounds::new(
        in_window(start, area),
        size(
            px((rect.width() + width) as f32),
            px((rect.height() + width) as f32),
        ),
    );
    let style = if line.is_some_and(|line| line.is_dashed) {
        BorderStyle::Dashed
    } else {
        BorderStyle::Solid
    };
    let color = line.map_or(transparent_black(), |line| to_hsla(line.color));
    window.paint_quad(quad(
        bounds,
        px(radius as f32),
        background,
        px(width as f32),
        color,
        style,
    ));
}

/// GPUI has no shadow for text, so the text is drawn in black around itself.
fn paint_tag(at: Point<Pixels>, text: String, color: Hsla, window: &mut Window, cx: &mut App) {
    let text = SharedString::from(text);
    let mut font = window.text_style().font();
    font.weight = FontWeight::BOLD;
    let copies = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .map(|(x, y)| (point(px(x), px(y)), black()))
        .into_iter()
        .chain([(Point::default(), color)]);
    for (offset, color) in copies {
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(text.clone(), TAG_SIZE, &[run], None);
        // After a failure there is nothing to do but leave this frame without it.
        let _ = line.paint(
            at + offset,
            TAG_LINE_HEIGHT,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

fn dash(from: Point<Pixels>, to: Point<Pixels>, color: Hsla, window: &mut Window) {
    let mut line = PathBuilder::stroke(px(1.0)).dash_array(&[px(4.0), px(4.0)]);
    line.move_to(from);
    line.line_to(to);
    // As for the text.
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}
