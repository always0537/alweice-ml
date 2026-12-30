//! Which images the user wants to see, by their attributes.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use ml_label::Plate;
use ml_session::Label;

use crate::attributes::Attributes;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Any,
    Labeled,
    Unlabeled,
}

/// What an image must have of an item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Want {
    #[default]
    Any,
    Has,
    Not,
}

/// An image has to match all of these.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conditions {
    pub status: Status,
    /// By plate and item, without those that can be anything. Items of a plate with
    /// the same name are one condition, which is at the first of them.
    wants: BTreeMap<(usize, usize), Want>,
}

impl Conditions {
    /// Images without a label have no items, so the wants do not count while the user
    /// looks for those. They stay here for later.
    pub fn use_items(&self) -> bool {
        self.status != Status::Unlabeled
    }

    /// Whether every image matches.
    pub fn is_empty(&self) -> bool {
        self.status == Status::Any && self.wants.is_empty()
    }

    pub fn want(&self, plates: &[Plate], plate: usize, item: usize) -> Want {
        let key = (plate, first_same(plates, plate, item));
        self.wants.get(&key).copied().unwrap_or_default()
    }

    pub fn set_want(&mut self, plates: &[Plate], plate: usize, item: usize, want: Want) {
        let key = (plate, first_same(plates, plate, item));
        if want == Want::Any {
            self.wants.remove(&key);
        } else {
            self.wants.insert(key, want);
        }
    }

    /// A label that cannot be shown is one, but nobody knows what it says about an
    /// item.
    pub fn matches(&self, plates: &[Plate], label: &Label<Attributes>) -> bool {
        let choices = match label {
            Label::Unread | Label::Removed => return false,
            Label::Ready(attributes) => Some(&attributes.choices),
            Label::Foreign(_) | Label::Unreadable(_) => None,
        };
        let is_labeled = choices.is_none_or(|choices| !choices.chosen.is_empty());
        match self.status {
            Status::Unlabeled => return !is_labeled,
            Status::Labeled if !is_labeled => return false,
            Status::Labeled | Status::Any => {}
        }
        self.wants.iter().all(|((plate, item), want)| {
            choices.is_some_and(|choices| {
                choices.is_chosen(plates, *plate, *item) == (*want == Want::Has)
            })
        })
    }
}

/// The first item of the plate with the name of this one.
fn first_same(plates: &[Plate], plate: usize, item: usize) -> usize {
    let items = plates.get(plate).map_or(&[][..], |plate| &plate.items);
    items
        .iter()
        .position(|other| Some(other) == items.get(item))
        .unwrap_or(item)
}
