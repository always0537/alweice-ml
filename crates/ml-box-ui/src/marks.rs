#[cfg(test)]
mod tests;

use ml_label::{BoxLabels, LabelBox, REDACT};
use ml_session::Label;
use ml_ui::{Badge, Mark, MarkBox};

use crate::colors::class_color;
use crate::paint::to_hsla;

/// What a thumbnail shows. Redactions are left out: they are not objects. Nothing
/// at all means that the label is not known, which an empty one is.
pub fn mark(label: Label<BoxLabels>) -> Mark {
    let Label::Ready(labels) = label else {
        return Mark::default();
    };
    let boxes: Vec<MarkBox> = labels
        .boxes
        .iter()
        .filter(|label| label.class != REDACT)
        .map(mark_box)
        .collect();
    let badge = match boxes.len() {
        0 => Badge::Empty,
        count => Badge::Count(count),
    };
    Mark { boxes, badge }
}

fn mark_box(label: &LabelBox) -> MarkBox {
    MarkBox {
        left: (label.x - label.width / 2.0) as f32,
        top: (label.y - label.height / 2.0) as f32,
        width: label.width as f32,
        height: label.height as f32,
        color: to_hsla(class_color(label.class)),
    }
}
