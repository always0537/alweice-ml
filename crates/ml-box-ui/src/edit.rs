#[cfg(test)]
mod tests;

use ml_label::{BoxLabels, LabelBox};

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Add(LabelBox),
    Reshape(usize, LabelBox),
    SetClass(usize, u32),
    Remove(Vec<usize>),
}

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

fn are_the_same(a: &[LabelBox], b: &[LabelBox]) -> bool {
    let numbers = |label: &LabelBox| (label.class, label.x, label.y, label.width, label.height);
    a.iter().map(numbers).eq(b.iter().map(numbers))
}
