#[cfg(test)]
mod tests;

use std::ops::Range;

use crate::{Plate, without_bom};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choices {
    pub chosen: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoicesError {
    Length { expected: usize, found: usize },
    OtherCharacters,
}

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
    pub fn to_text(&self) -> Option<String> {
        if self.chosen.is_empty() {
            return None;
        }
        let digit = |chosen: &bool| if *chosen { '1' } else { '0' };
        Some(self.chosen.iter().map(digit).collect())
    }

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

    /// Items with the same name get the same digit, as other labeling tools write them.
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

    pub fn cleared(&self) -> Self {
        Self {
            chosen: vec![false; self.chosen.len()],
        }
    }
}

fn item_count(plates: &[Plate]) -> usize {
    plates.iter().map(|plate| plate.items.len()).sum()
}

fn items_of(plates: &[Plate], plate: usize) -> Option<(&[String], Range<usize>)> {
    let items = &plates.get(plate)?.items;
    let start = item_count(&plates[..plate]);
    Some((items, start..start + items.len()))
}
