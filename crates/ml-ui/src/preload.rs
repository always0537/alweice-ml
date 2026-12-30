#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

const MAX_READING: usize = 3;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub opened: u64,
    pub index: usize,
    forgotten: u64,
}

#[derive(Default)]
pub struct Forgotten(HashMap<(u64, usize), u64>);

impl Forgotten {
    pub fn add(&mut self, opened: u64, index: usize) {
        *self.0.entry((opened, index)).or_default() += 1;
    }

    pub fn key(&self, opened: u64, index: usize) -> Key {
        Key {
            opened,
            index,
            forgotten: self.0.get(&(opened, index)).copied().unwrap_or(0),
        }
    }

    pub fn is_outdated(&self, key: Key) -> bool {
        self.key(key.opened, key.index) != key
    }
}

pub struct Item<T> {
    pub value: T,
    pub bytes: u64,
}

pub struct Preload<T> {
    opened: u64,
    wanted: Vec<usize>,
    finished: HashMap<usize, Option<Item<T>>>,
    reading: HashSet<Key>,
    forgotten: Forgotten,
    full: bool,
}

impl<T> Preload<T> {
    pub fn new() -> Self {
        Self {
            opened: 0,
            wanted: Vec::new(),
            finished: HashMap::new(),
            reading: HashSet::new(),
            forgotten: Forgotten::default(),
            full: false,
        }
    }

    pub fn want(&mut self, opened: u64, wanted: Vec<usize>) -> Vec<T> {
        let same_folder = opened == self.opened;
        self.opened = opened;
        self.wanted = wanted;
        self.full = false;
        let wanted = &self.wanted;
        remove_unless(&mut self.finished, |index| {
            same_folder && wanted.contains(&index)
        })
    }

    pub fn forget(&mut self, opened: u64, index: usize) -> Option<T> {
        self.forgotten.add(opened, index);
        if opened != self.opened {
            return None;
        }
        Some(self.finished.remove(&index)??.value)
    }

    pub fn start(&mut self) -> Vec<Key> {
        let candidates = if self.full { 1 } else { self.wanted.len() };
        let free = MAX_READING.saturating_sub(self.reading.len());
        let keys: Vec<Key> = self
            .wanted
            .iter()
            .take(candidates)
            .filter(|index| !self.finished.contains_key(index))
            .map(|index| self.forgotten.key(self.opened, *index))
            .filter(|key| !self.reading.contains(key))
            .take(free)
            .collect();
        self.reading.extend(&keys);
        keys
    }

    pub fn finish(&mut self, key: Key, item: Option<Item<T>>) -> Vec<T> {
        self.reading.remove(&key);
        let index = key.index;
        let current = self.wanted.first().copied();
        let needed = key.opened == self.opened
            && !self.forgotten.is_outdated(key)
            && self.wanted.contains(&index)
            && (!self.full || current == Some(index));
        if !needed {
            return item.map(|item| item.value).into_iter().collect();
        }
        self.finished.insert(index, item);
        let bytes: u64 = self
            .finished
            .values()
            .flatten()
            .map(|item| item.bytes)
            .sum();
        if bytes <= MAX_BYTES {
            return Vec::new();
        }
        self.full = true;
        remove_unless(&mut self.finished, |index| current == Some(index))
    }

    pub fn get(&self, index: usize) -> Option<Option<&T>> {
        let item = self.finished.get(&index)?;
        Some(item.as_ref().map(|item| &item.value))
    }
}

pub fn wanted(shown: &[usize], current: Option<usize>) -> Vec<usize> {
    let Some(row) = shown.iter().position(|index| Some(*index) == current) else {
        return Vec::new();
    };
    ml_image::wanted(row, shown.len())
        .into_iter()
        .map(|row| shown[row])
        .collect()
}

fn remove_unless<T>(
    finished: &mut HashMap<usize, Option<Item<T>>>,
    keep: impl Fn(usize) -> bool,
) -> Vec<T> {
    finished
        .extract_if(|index, _| !keep(*index))
        .filter_map(|(_, item)| Some(item?.value))
        .collect()
}
