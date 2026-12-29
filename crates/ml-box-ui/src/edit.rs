//! Changes of the boxes of one image.

#[cfg(test)]
mod tests;

use ml_label::{BoxLabels, LabelBox};

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Add(LabelBox),
    /// Gives a box another position and size. It keeps its class.
    Reshape(usize, LabelBox),
    SetClass(usize, u32),
    Remove(Vec<usize>),
}

/// `None` when every box keeps its class and its pixels. The numbers of a file
/// can change by the alignment alone, and that must not count: a click on a box
/// would write the file.
pub fn apply(edit: &Edit, labels: &BoxLabels, image: (u32, u32)) -> Option<BoxLabels> {
    let mut new = labels.clone();
    match edit {
        Edit::Add(label) => new.boxes.push(label.clone()),
        Edit::Reshape(index, shape) => {
            let label = new.boxes.get_mut(*index)?;
            *label = LabelBox {
                class: label.class,
                extra: None,
                ..shape.clone()
            };
        }
        Edit::SetClass(index, class) => {
            let label = new.boxes.get_mut(*index)?;
            label.class = *class;
            label.extra = None;
        }
        Edit::Remove(indices) => {
            let mut index = 0;
            new.boxes.retain(|_| {
                let stays = !indices.contains(&index);
                index += 1;
                stays
            });
        }
    }
    let new = new.aligned(image);
    let before = labels.clone().aligned(image);
    (!are_the_same(&new.boxes, &before.boxes)).then_some(new)
}

/// Leaves out the extra column.
fn are_the_same(a: &[LabelBox], b: &[LabelBox]) -> bool {
    let numbers = |label: &LabelBox| (label.class, label.x, label.y, label.width, label.height);
    a.iter().map(numbers).eq(b.iter().map(numbers))
}
