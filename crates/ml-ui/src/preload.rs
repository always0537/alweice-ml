//! Decides which images to read and which to let go. Knows nothing about GPUI:
//! the caller does the reading and frees what it gets back.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

const MAX_READING: usize = 3;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

/// Which time a folder was opened, and the index of the image in it.
pub type Key = (u64, usize);

pub struct Item<T> {
    pub value: T,
    pub bytes: u64,
}

pub struct Preload<T> {
    opened: u64,
    /// The current image first, then the others, most urgent first.
    wanted: Vec<usize>,
    /// `None` for an image that cannot be read, so that it is not read again.
    finished: HashMap<usize, Option<Item<T>>>,
    /// Includes images that are no longer wanted: a read that has started
    /// cannot be stopped.
    reading: HashSet<Key>,
    /// The images took too much memory. Only the current one is kept until
    /// another one becomes current; otherwise the same images would be read
    /// and dropped over and over.
    full: bool,
}

impl<T> Preload<T> {
    pub fn new() -> Self {
        Self {
            opened: 0,
            wanted: Vec::new(),
            finished: HashMap::new(),
            reading: HashSet::new(),
            full: false,
        }
    }

    /// Returns what is no longer needed.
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

    /// The images to start reading now. Each one must be passed to `finish`.
    pub fn start(&mut self) -> Vec<Key> {
        let candidates = if self.full { 1 } else { self.wanted.len() };
        let free = MAX_READING.saturating_sub(self.reading.len());
        let keys: Vec<Key> = self
            .wanted
            .iter()
            .take(candidates)
            .filter(|index| !self.finished.contains_key(index))
            .map(|index| (self.opened, *index))
            .filter(|key| !self.reading.contains(key))
            .take(free)
            .collect();
        self.reading.extend(&keys);
        keys
    }

    /// `item` is `None` when the image cannot be read. Returns what is not
    /// needed, which may include `item` itself.
    pub fn finish(&mut self, key: Key, item: Option<Item<T>>) -> Vec<T> {
        self.reading.remove(&key);
        let (opened, index) = key;
        let current = self.wanted.first().copied();
        let needed = opened == self.opened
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

    /// `None` when the image was not read yet, `Some(None)` when it cannot be
    /// read.
    pub fn get(&self, index: usize) -> Option<Option<&T>> {
        let item = self.finished.get(&index)?;
        Some(item.as_ref().map(|item| &item.value))
    }
}

/// Which images to have in memory, most urgent first. `shown` are the listed
/// images in their order, and `current` is one of them.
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
