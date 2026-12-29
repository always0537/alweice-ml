//! Where the picture is on the canvas. Plain math, without GPUI.

#[cfg(test)]
mod tests;

const FIT_MARGIN: f64 = 0.96;
const ZOOM_STEP: f64 = 1.12;
const MIN_ZOOM: f64 = 0.05;
const MAX_ZOOM: f64 = 50.0;

/// A position, a distance or a size. `f32`, which GPUI uses, is not exact
/// enough for a large picture at a high zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Canvas pixels per image pixel.
    pub scale: f64,
    /// The top left corner of the picture, in canvas coordinates.
    pub origin: Point,
}

impl View {
    /// Shows the whole picture in the center. This may go past the zoom limits,
    /// which are for the mouse wheel only.
    pub fn fit(canvas: Point, image: Point) -> Self {
        let scale = (canvas.x / image.x).min(canvas.y / image.y) * FIT_MARGIN;
        Self {
            scale,
            origin: Point {
                x: (canvas.x - image.x * scale) / 2.0,
                y: (canvas.y - image.y * scale) / 2.0,
            },
        }
    }

    /// Enlarges by one step and keeps the image point under `at` in place.
    pub fn zoom_in(self, at: Point) -> Self {
        // A fitted view may already be past the limit; it must not shrink here.
        let limit = MAX_ZOOM.max(self.scale);
        self.zoom_to((self.scale * ZOOM_STEP).min(limit), at)
    }

    /// The opposite of [`View::zoom_in`].
    pub fn zoom_out(self, at: Point) -> Self {
        let limit = MIN_ZOOM.min(self.scale);
        self.zoom_to((self.scale / ZOOM_STEP).max(limit), at)
    }

    fn zoom_to(self, scale: f64, at: Point) -> Self {
        if scale == self.scale {
            return self;
        }
        let ratio = scale / self.scale;
        Self {
            scale,
            origin: Point {
                x: at.x - (at.x - self.origin.x) * ratio,
                y: at.y - (at.y - self.origin.y) * ratio,
            },
        }
    }

    pub fn pan(self, by: Point) -> Self {
        Self {
            origin: Point {
                x: self.origin.x + by.x,
                y: self.origin.y + by.y,
            },
            ..self
        }
    }

    pub fn to_canvas(self, image: Point) -> Point {
        Point {
            x: self.origin.x + image.x * self.scale,
            y: self.origin.y + image.y * self.scale,
        }
    }

    pub fn to_image(self, canvas: Point) -> Point {
        Point {
            x: (canvas.x - self.origin.x) / self.scale,
            y: (canvas.y - self.origin.y) / self.scale,
        }
    }
}
