#[cfg(test)]
mod tests;

use ml_label::{LabelBox, REDACT};

use crate::shape::Rect;

const HEIGHT: f64 = 16.0;
const MIN_TEXT_WIDTH: f64 = 20.0;
const CHARACTER_WIDTH: f64 = 6.5;
const PADDING: f64 = 4.0;
const MARGIN: f64 = 1.0;

pub fn tag_text(label: &LabelBox, names: &[String]) -> Option<String> {
    (label.class != REDACT).then(|| {
        names
            .get(label.class as usize)
            .cloned()
            .unwrap_or_else(|| label.class.to_string())
    })
}

/// Estimated from the length of the text, as in other tools that read the same folder.
pub fn tag_area(rect: Rect, text: &str) -> Rect {
    let length = text.encode_utf16().count() as f64;
    let left = rect.left + MARGIN;
    let top = rect.top + MARGIN;
    Rect {
        left,
        top,
        right: left + (length * CHARACTER_WIDTH).max(MIN_TEXT_WIDTH) + 2.0 * PADDING,
        bottom: top + HEIGHT,
    }
}
