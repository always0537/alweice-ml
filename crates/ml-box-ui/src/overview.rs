#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use ml_label::{LabelBox, REDACT};

const MAX_IOU: f64 = 0.8;

/// Two boxes with an IoU of exactly 0.8 can give slightly more.
const IOU_ROUNDING: f64 = 1e-9;

pub fn overlaps(boxes: &[LabelBox]) -> Vec<bool> {
    let mut overlaps = vec![false; boxes.len()];
    for (index, label) in boxes.iter().enumerate() {
        for (other_index, other) in boxes.iter().enumerate().skip(index + 1) {
            if label.iou(other) > MAX_IOU + IOU_ROUNDING {
                overlaps[index] = true;
                overlaps[other_index] = true;
            }
        }
    }
    overlaps
}

pub fn overlapping_first(overlaps: &[bool]) -> Vec<usize> {
    let (mut order, others): (Vec<_>, Vec<_>) =
        (0..overlaps.len()).partition(|index| overlaps[*index]);
    order.extend(others);
    order
}

pub fn counts(boxes: &[LabelBox]) -> BTreeMap<u32, usize> {
    let mut counts = BTreeMap::new();
    for label in boxes.iter().filter(|label| label.class != REDACT) {
        *counts.entry(label.class).or_default() += 1;
    }
    counts
}
