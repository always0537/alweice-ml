#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::preload::{Forgotten, Key};

const MAX_READING: usize = 3;
const MAX_KEPT: usize = 500;

pub struct Queue<T> {
    opened: u64,
    visible: Vec<usize>,
    waiting: Vec<usize>,
    reading: HashMap<Key, u64>,
    forgotten: Forgotten,
    finished: HashMap<usize, Option<Kept<T>>>,
    now: u64,
}

struct Kept<T> {
    value: T,
    last_visible: u64,
}

impl<T> Queue<T> {
    pub fn new() -> Self {
        Self {
            opened: 0,
            visible: Vec::new(),
            waiting: Vec::new(),
            reading: HashMap::new(),
            forgotten: Forgotten::default(),
            finished: HashMap::new(),
            now: 0,
        }
    }

    pub fn reset(&mut self, opened: u64) -> Vec<T> {
        self.opened = opened;
        self.visible.clear();
        self.waiting.clear();
        self.finished
            .drain()
            .filter_map(|(_, kept)| Some(kept?.value))
            .collect()
    }

    pub fn show(&mut self, visible: Vec<usize>) {
        self.now += 1;
        self.waiting.retain(|index| visible.contains(index));
        for index in visible.iter().rev().copied() {
            let key = self.forgotten.key(self.opened, index);
            if let Some(kept) = self.finished.get_mut(&index) {
                if let Some(kept) = kept {
                    kept.last_visible = self.now;
                }
            } else if let Some(last_visible) = self.reading.get_mut(&key) {
                *last_visible = self.now;
            } else if !self.waiting.contains(&index) {
                self.waiting.push(index);
            }
        }
        self.visible = visible;
    }

    pub fn forget(&mut self, opened: u64, index: usize) -> Option<T> {
        self.forgotten.add(opened, index);
        if opened != self.opened {
            return None;
        }
        if self.visible.contains(&index) && !self.waiting.contains(&index) {
            self.waiting.push(index);
        }
        Some(self.finished.remove(&index)??.value)
    }

    pub fn start(&mut self) -> Vec<Key> {
        let free = MAX_READING.saturating_sub(self.reading.len());
        let keys: Vec<Key> = std::iter::from_fn(|| self.waiting.pop())
            .take(free)
            .map(|index| self.forgotten.key(self.opened, index))
            .collect();
        self.reading.extend(keys.iter().map(|key| (*key, self.now)));
        keys
    }

    pub fn finish(&mut self, key: Key, value: Option<T>) -> Vec<T> {
        let last_visible = self.reading.remove(&key).unwrap_or(0);
        let index = key.index;
        if key.opened != self.opened || self.forgotten.is_outdated(key) {
            return value.into_iter().collect();
        }
        let kept = value.map(|value| Kept {
            value,
            last_visible,
        });
        self.finished.insert(index, kept);

        let mut dropped = Vec::new();
        while self.finished.values().flatten().count() > MAX_KEPT {
            let Some(oldest) = self.longest_hidden() else {
                break;
            };
            let kept = self.finished.remove(&oldest).flatten();
            dropped.extend(kept.map(|kept| kept.value));
        }
        dropped
    }

    pub fn get(&self, index: usize) -> Option<Option<&T>> {
        let kept = self.finished.get(&index)?;
        Some(kept.as_ref().map(|kept| &kept.value))
    }

    fn longest_hidden(&self) -> Option<usize> {
        self.finished
            .iter()
            .filter(|(index, _)| !self.visible.contains(index))
            .filter_map(|(index, kept)| Some((kept.as_ref()?.last_visible, *index)))
            .min()
            .map(|(_, index)| index)
    }
}
