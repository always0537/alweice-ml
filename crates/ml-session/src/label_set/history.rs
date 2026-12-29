use std::collections::VecDeque;
use std::mem;

const MAX_STEPS: usize = 50;

/// Content that can go back. Keeps the whole content of each step.
pub struct History<D> {
    content: D,
    /// The oldest first.
    before: VecDeque<D>,
    /// The next one to redo last.
    undone: Vec<D>,
}

impl<D: PartialEq> History<D> {
    pub fn new(content: D) -> Self {
        Self {
            content,
            before: VecDeque::new(),
            undone: Vec::new(),
        }
    }

    pub fn content(&self) -> &D {
        &self.content
    }

    /// Like the other functions that change it, returns whether the content is
    /// another one now. The oldest step is lost when there are too many.
    pub fn edit(&mut self, new: D) -> bool {
        if new == self.content {
            return false;
        }
        if self.before.len() == MAX_STEPS {
            self.before.pop_front();
        }
        self.before.push_back(mem::replace(&mut self.content, new));
        self.undone.clear();
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(content) = self.before.pop_back() else {
            return false;
        };
        self.undone.push(mem::replace(&mut self.content, content));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(content) = self.undone.pop() else {
            return false;
        };
        self.before
            .push_back(mem::replace(&mut self.content, content));
        true
    }
}
