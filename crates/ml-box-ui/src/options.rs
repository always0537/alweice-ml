//! What the window for choosing a class lists.

#[cfg(test)]
mod tests;

use ml_label::REDACT;

use crate::classes::{Classes, Reading};
use crate::texts;

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Class {
        class: u32,
        name: String,
    },
    /// Adds a class with this name.
    Add(String),
    /// Cannot be chosen.
    Message(String),
    Redact,
}

/// A line that can be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Class(u32),
    Add,
}

impl Line {
    pub fn choice(&self) -> Option<Choice> {
        match self {
            Self::Class { class, .. } => Some(Choice::Class(*class)),
            Self::Add(_) => Some(Choice::Add),
            Self::Message(_) => None,
            Self::Redact => Some(Choice::Class(REDACT)),
        }
    }
}

pub fn lines(classes: &Classes, search: &str) -> Vec<Line> {
    let search = search.trim();
    let wanted = search.to_lowercase();
    let mut lines: Vec<Line> = (0..)
        .zip(&classes.names)
        .filter(|(_, name)| !classes.is_disabled(name) && name.to_lowercase().contains(&wanted))
        .map(|(class, name)| Line::Class {
            class,
            name: name.clone(),
        })
        .collect();

    let mut same_name = classes
        .names
        .iter()
        .filter(|name| name.to_lowercase() == wanted)
        .peekable();
    // Somebody who types the name of the redaction does not want a class that is
    // only called the same.
    let is_new = same_name.peek().is_none() && wanted != texts::REDACT.to_lowercase();
    let is_disabled = same_name.any(|name| classes.is_disabled(name));
    if !search.is_empty() && is_new && classes.names_read == Reading::Done {
        lines.push(Line::Add(search.to_string()));
    }

    let mut messages = Vec::new();
    if is_disabled {
        messages.push(texts::class_disabled());
    } else if lines.is_empty() {
        messages.push(texts::no_class_found());
    }
    if classes.names_read == Reading::Failed {
        messages.push(texts::classes_unreadable());
    }
    if !messages.is_empty() {
        lines.push(Line::Message(messages.join("\n")));
    }
    lines.push(Line::Redact);
    lines
}

/// What Enter chooses at first: the class with exactly this name, or else the
/// first line. Never the redaction: it would be easy to choose by accident when
/// nothing is found.
pub fn first_choice(lines: &[Line], search: &str) -> Option<Choice> {
    let wanted = search.trim().to_lowercase();
    let is_exact =
        |line: &&Line| matches!(line, Line::Class { name, .. } if name.to_lowercase() == wanted);
    let mut choices = lines.iter().filter(|line| **line != Line::Redact);
    lines
        .iter()
        .find(is_exact)
        .and_then(Line::choice)
        .or_else(|| choices.find_map(Line::choice))
}

/// Goes around at both ends.
pub fn next_choice(lines: &[Line], from: Option<Choice>, forward: bool) -> Option<Choice> {
    let choices: Vec<Choice> = lines.iter().filter_map(Line::choice).collect();
    let last = choices.len().checked_sub(1)?;
    let from = from.and_then(|from| choices.iter().position(|choice| *choice == from));
    let next = match (from, forward) {
        (Some(from), true) if from < last => from + 1,
        (_, true) => 0,
        (Some(from), false) if from > 0 => from - 1,
        (_, false) => last,
    };
    Some(choices[next])
}
