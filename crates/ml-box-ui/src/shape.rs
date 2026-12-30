#[cfg(test)]
mod tests;

use ml_label::LabelBox;
use ml_ui::view::{Point, View};

const HANDLE_REACH: f64 = 7.0;

/// Going from image to canvas coordinates and back is not exact.
pub const ROUNDING: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn between(a: Point, b: Point) -> Self {
        Self {
            left: a.x.min(b.x),
            top: a.y.min(b.y),
            right: a.x.max(b.x),
            bottom: a.y.max(b.y),
        }
    }

    pub fn of(label: &LabelBox, image: (u32, u32)) -> Self {
        let (width, height) = (f64::from(image.0), f64::from(image.1));
        Self {
            left: (label.x - label.width / 2.0) * width,
            top: (label.y - label.height / 2.0) * height,
            right: (label.x + label.width / 2.0) * width,
            bottom: (label.y + label.height / 2.0) * height,
        }
    }

    pub fn to_canvas(self, view: View) -> Self {
        let start = view.to_canvas(Point {
            x: self.left,
            y: self.top,
        });
        let end = view.to_canvas(Point {
            x: self.right,
            y: self.bottom,
        });
        Self::between(start, end)
    }

    pub fn cut(self, image: (u32, u32)) -> Self {
        Self {
            left: self.left.max(0.0),
            top: self.top.max(0.0),
            right: self.right.min(image.0.into()),
            bottom: self.bottom.min(image.1.into()),
        }
    }

    pub fn width(self) -> f64 {
        self.right - self.left
    }

    pub fn height(self) -> f64 {
        self.bottom - self.top
    }

    pub fn touches(self, other: Self) -> bool {
        self.left <= other.right + ROUNDING
            && other.left <= self.right + ROUNDING
            && self.top <= other.bottom + ROUNDING
            && other.top <= self.bottom + ROUNDING
    }

    pub fn contains(self, at: Point) -> bool {
        self.touches(Self::between(at, at))
    }
}

pub fn box_at(at: Point, boxes: &[LabelBox], view: View, image: (u32, u32)) -> Option<usize> {
    let mut found: Option<(usize, f64)> = None;
    for (index, label) in boxes.iter().enumerate() {
        if !Rect::of(label, image).to_canvas(view).contains(at) {
            continue;
        }
        let area = label.width * label.height;
        if found.is_none_or(|(_, smallest)| area < smallest * (1.0 - ROUNDING)) {
            found = Some((index, area));
        }
    }
    found.map(|(index, _)| index)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Handle {
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
    ];

    pub fn at(at: Point, rect: Rect) -> Option<Self> {
        Self::ALL.into_iter().find(|handle| {
            let center = handle.center(rect);
            let distance = (at.x - center.x).abs().max((at.y - center.y).abs());
            distance <= HANDLE_REACH + ROUNDING
        })
    }

    pub fn center(self, rect: Rect) -> Point {
        let x = if self.is_left() {
            rect.left
        } else if self.is_right() {
            rect.right
        } else {
            (rect.left + rect.right) / 2.0
        };
        let y = if self.is_top() {
            rect.top
        } else if self.is_bottom() {
            rect.bottom
        } else {
            (rect.top + rect.bottom) / 2.0
        };
        Point { x, y }
    }

    pub fn drag(self, rect: Rect, to: Point) -> Rect {
        let mut start = Point {
            x: rect.left,
            y: rect.top,
        };
        let mut end = Point {
            x: rect.right,
            y: rect.bottom,
        };
        if self.is_left() {
            start.x = to.x;
        } else if self.is_right() {
            end.x = to.x;
        }
        if self.is_top() {
            start.y = to.y;
        } else if self.is_bottom() {
            end.y = to.y;
        }
        Rect::between(start, end)
    }

    fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::Left | Self::BottomLeft)
    }

    fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::Right | Self::BottomRight)
    }

    fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::Top | Self::TopRight)
    }

    fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::Bottom | Self::BottomRight)
    }
}
