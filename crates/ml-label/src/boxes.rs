#[cfg(test)]
mod tests;

/// The class of boxes that hide a part of the image. It is not in the class
/// list.
pub const REDACT: u32 = 9999;

/// Other labeling tools round the numbers they write, so a box at the edge of
/// the image can end slightly outside it.
const EDGE_TOLERANCE: f64 = 1e-6;

/// The numbers are fractions of the image size, from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelBox {
    pub class: u32,
    /// The center, not the left edge.
    pub x: f64,
    /// The center, not the top edge.
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The sixth column as it was written, usually a confidence. Clear it when
    /// the user changes the box, because it no longer describes that box.
    pub extra: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoxLabels {
    pub boxes: Vec<LabelBox>,
    /// Lines that are not boxes, kept so that saving does not lose them.
    pub kept: Vec<String>,
}

impl BoxLabels {
    pub fn parse(text: &str) -> Self {
        let mut labels = Self::default();
        // `str::lines` keeps the `\r` of a last line that has no `\n`.
        for line in crate::without_bom(text).split('\n') {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            match parse_box(line) {
                Some(label) => labels.boxes.push(label),
                None => labels.kept.push(line.to_string()),
            }
        }
        labels
    }

    /// `None` when nothing is left to write: the caller deletes the file.
    pub fn to_text(&self) -> Option<String> {
        if self.boxes.is_empty() && self.kept.is_empty() {
            return None;
        }
        let lines: Vec<String> = self
            .boxes
            .iter()
            .map(box_line)
            .chain(self.kept.iter().cloned())
            .collect();
        Some(lines.join("\n"))
    }

    /// Moves every box to whole pixels and cuts it at the edges of the image. A
    /// box that would become empty keeps its numbers instead: a width of 0 is not
    /// read as a box again.
    pub fn aligned(mut self, image: (u32, u32)) -> Self {
        for label in &mut self.boxes {
            label.align(image);
        }
        self
    }
}

impl LabelBox {
    /// Takes the edges in pixels. `None` when less than one pixel is left of the
    /// box inside the image.
    pub fn from_pixels(
        class: u32,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        image: (u32, u32),
    ) -> Option<Self> {
        let (x, width) = ratio_from_pixels(left, right, image.0);
        let (y, height) = ratio_from_pixels(top, bottom, image.1);
        let mut label = Self {
            class,
            x,
            y,
            width,
            height,
            extra: None,
        };
        label.align(image).then_some(label)
    }

    /// Whether the box still covers a pixel in both directions; it does not
    /// change otherwise.
    fn align(&mut self, image: (u32, u32)) -> bool {
        let horizontal = align_side(self.x, self.width, image.0);
        let vertical = align_side(self.y, self.height, image.1);
        let (Some((x, width)), Some((y, height))) = (horizontal, vertical) else {
            return false;
        };
        (self.x, self.y, self.width, self.height) = (x, y, width, height);
        true
    }

    /// How much two boxes overlap, from 0 to 1: the shared area divided by the
    /// area they cover together. A box compared with itself can give slightly less
    /// than 1.
    pub fn iou(&self, other: &Self) -> f64 {
        let (left, right) = shared_side(self.x, self.width, other.x, other.width);
        let (top, bottom) = shared_side(self.y, self.height, other.y, other.height);
        if right <= left || bottom <= top {
            return 0.0;
        }
        let shared = (right - left) * (bottom - top);
        let covered = self.width * self.height + other.width * other.height - shared;
        if covered > 0.0 { shared / covered } else { 0.0 }
    }
}

fn parse_box(line: &str) -> Option<LabelBox> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    // A line with more columns can be a polygon, whose first numbers would make
    // a wrong box.
    let ([class, x, y, width, height], extra) = match *fields.as_slice() {
        [class, x, y, width, height] => ([class, x, y, width, height], None),
        [class, x, y, width, height, extra] => {
            ([class, x, y, width, height], Some(extra.to_string()))
        }
        _ => return None,
    };
    let label = LabelBox {
        class: parse_class(class)?,
        x: x.parse().ok()?,
        y: y.parse().ok()?,
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        extra,
    };
    let inside = is_inside(label.x, label.width) && is_inside(label.y, label.height);
    inside.then_some(label)
}

/// Some tools write the class as `1.0`.
fn parse_class(field: &str) -> Option<u32> {
    let class = field.parse::<f64>().ok()?;
    let fits = class.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&class);
    fits.then_some(class as u32)
}

/// Asks what must be true instead of what must not, so that `NaN` fails.
fn is_inside(center: f64, length: f64) -> bool {
    length > 0.0
        && center - length / 2.0 >= -EDGE_TOLERANCE
        && center + length / 2.0 <= 1.0 + EDGE_TOLERANCE
}

fn box_line(label: &LabelBox) -> String {
    let LabelBox {
        class,
        x,
        y,
        width,
        height,
        extra,
    } = label;
    let line = format!("{class} {x} {y} {width} {height}");
    match extra {
        Some(extra) => format!("{line} {extra}"),
        None => line,
    }
}

/// The center and the length, as fractions of `size`.
fn ratio_from_pixels(low: f64, high: f64, size: u32) -> (f64, f64) {
    let size = f64::from(size);
    let low = low.max(0.0) / size;
    let high = high.min(size) / size;
    ((low + high) / 2.0, high - low)
}

/// Other labeling tools that read the same folder calculate in this order. Any
/// other order, also one that is equal on paper, changes the last digits of the
/// numbers in the file.
fn align_side(center: f64, length: f64, size: u32) -> Option<(f64, f64)> {
    let size = f64::from(size);
    let start = ((center - length / 2.0) * size).round();
    let pixels = (length * size).round();
    let center = (start + pixels / 2.0) / size;
    let length = pixels / size;
    let low = (center - length / 2.0).max(0.0);
    let high = (center + length / 2.0).min(1.0);
    let length = high - low;
    let center = low + length / 2.0;
    // An empty side can be a tiny number instead of 0, so compare in pixels.
    (length * size >= 0.5).then_some((center, length))
}

/// The low and high edge that two sides have in common; high is not above low
/// when they do not overlap.
fn shared_side(center: f64, length: f64, other_center: f64, other_length: f64) -> (f64, f64) {
    let low = (center - length / 2.0).max(other_center - other_length / 2.0);
    let high = (center + length / 2.0).min(other_center + other_length / 2.0);
    (low, high)
}
