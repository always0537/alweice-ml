//! What the labels of a whole folder add up to.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use ml_session::Label;

/// What one label has. The mode decides what the kinds are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count<K> {
    pub kinds: BTreeMap<K, usize>,
    /// Some of its content is in none of the kinds, and the user should know.
    pub has_uncounted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals<K> {
    /// Without the kinds that no label has.
    pub kinds: BTreeMap<K, usize>,
    /// Of all kinds together.
    pub sum: usize,
    /// How many images have content that is not in these numbers.
    pub uncounted: usize,
}

impl<K: Ord> Totals<K> {
    /// `count` is only asked about labels in the format of the mode. What the others
    /// say is not known.
    pub fn new<'a, D: 'a>(
        labels: impl IntoIterator<Item = Label<'a, D>>,
        count: impl Fn(&D) -> Count<K>,
    ) -> Self {
        let mut kinds = BTreeMap::new();
        let mut uncounted = 0;
        for label in labels {
            match label {
                Label::Unread | Label::Removed => {}
                Label::Unreadable(_) | Label::Foreign(_) => uncounted += 1,
                Label::Ready(content) => {
                    let count = count(content);
                    uncounted += usize::from(count.has_uncounted);
                    for (kind, number) in count.kinds.into_iter().filter(|(_, number)| *number > 0)
                    {
                        *kinds.entry(kind).or_default() += number;
                    }
                }
            }
        }
        Self {
            sum: kinds.values().sum(),
            kinds,
            uncounted,
        }
    }

    pub fn of(&self, kind: &K) -> usize {
        self.kinds.get(kind).copied().unwrap_or(0)
    }
}
