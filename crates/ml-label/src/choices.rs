//! What was chosen from the plates for a whole image: one `0` or `1` for each
//! item, in the order of the plates.

#[cfg(test)]
mod tests;

use std::ops::Range;

use crate::{Plate, without_bom};

/// The default is an image without a label, which is not the same as one where
/// nothing is chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choices {
    /// One for each item of each plate, or empty without a label.
    pub chosen: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoicesError {
    /// In characters, without whitespace.
    Length {
        expected: usize,
        found: usize,
    },
    OtherCharacters,
}

/// Ignores whitespace. Text without anything else is an image without a label.
pub fn parse_choices(text: &str, plates: &[Plate]) -> Result<Choices, ChoicesError> {
    let characters = || without_bom(text).chars().filter(|c| !c.is_whitespace());
    let expected = item_count(plates);
    let found = characters().count();
    if found == 0 {
        return Ok(Choices::default());
    }
    if found != expected {
        return Err(ChoicesError::Length { expected, found });
    }
    let chosen = characters()
        .map(|character| match character {
            '0' => Ok(false),
            '1' => Ok(true),
            _ => Err(ChoicesError::OtherCharacters),
        })
        .collect::<Result<_, _>>()?;
    Ok(Choices { chosen })
}

impl Choices {
    /// `None` without a label.
    pub fn to_text(&self) -> Option<String> {
        if self.chosen.is_empty() {
            return None;
        }
        let digit = |chosen: &bool| if *chosen { '1' } else { '0' };
        Some(self.chosen.iter().map(digit).collect())
    }

    /// Items of a plate with the same name count as one: it is chosen when any of
    /// them is.
    pub fn is_chosen(&self, plates: &[Plate], plate: usize, item: usize) -> bool {
        let Some((items, range)) = items_of(plates, plate) else {
            return false;
        };
        let Some(name) = items.get(item) else {
            return false;
        };
        items
            .iter()
            .zip(range)
            .any(|(other, index)| other == name && self.chosen.get(index) == Some(&true))
    }

    /// The choices after a click on an item. Every plate then has the same digit
    /// for all items with the same name, like in other labeling tools that read
    /// the same folder.
    pub fn toggled(&self, plates: &[Plate], plate: usize, item: usize) -> Self {
        let Some(name) = plates.get(plate).and_then(|plate| plate.items.get(item)) else {
            return self.clone();
        };
        let was_chosen = self.is_chosen(plates, plate, item);
        let mut chosen = Vec::with_capacity(item_count(plates));
        for (plate_index, other_plate) in plates.iter().enumerate() {
            for (item_index, other) in other_plate.items.iter().enumerate() {
                let is_clicked = plate_index == plate && other == name;
                let is_replaced = plate_index == plate && !other_plate.multiple;
                chosen.push(if is_clicked {
                    !was_chosen
                } else {
                    !is_replaced && self.is_chosen(plates, plate_index, item_index)
                });
            }
        }
        Self { chosen }
    }

    /// Nothing is chosen any more. Without a choice before it stays the same, so
    /// that an image without a label does not get one.
    pub fn cleared(&self) -> Self {
        Self {
            chosen: vec![false; self.chosen.len()],
        }
    }
}

fn item_count(plates: &[Plate]) -> usize {
    plates.iter().map(|plate| plate.items.len()).sum()
}

/// The items of a plate, and where they are among all items.
fn items_of(plates: &[Plate], plate: usize) -> Option<(&[String], Range<usize>)> {
    let items = &plates.get(plate)?.items;
    let start = item_count(&plates[..plate]);
    Some((items, start..start + items.len()))
}
