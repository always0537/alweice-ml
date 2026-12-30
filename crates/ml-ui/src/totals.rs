#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use ml_session::Label;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count<K> {
    pub kinds: BTreeMap<K, usize>,
    pub has_uncounted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals<K> {
    pub kinds: BTreeMap<K, usize>,
    pub sum: usize,
    pub uncounted: usize,
}

impl<K: Ord> Totals<K> {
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
