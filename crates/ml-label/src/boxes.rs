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
