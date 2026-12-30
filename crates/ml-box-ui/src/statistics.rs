//! What the statistics of a folder tell about its boxes.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use ml_label::BoxLabels;
use ml_ui::statistics::{Group, Row, Statistics};
use ml_ui::{Count, Totals};

use crate::classes::Classes;
use crate::colors::class_color;
use crate::overview::counts;
use crate::texts;

pub fn count(labels: &BoxLabels) -> Count<u32> {
    Count {
        kinds: counts(&labels.boxes),
        has_uncounted: !labels.kept.is_empty(),
    }
}

pub fn statistics(totals: &Totals<u32>, classes: &Classes) -> Statistics {
    let rows = rows(totals, classes);
    Statistics {
        title: texts::FOLDER_STATISTICS,
        total: (texts::OBJECT_TOTAL, totals.sum),
        per_hour: (texts::OBJECTS_PER_HOUR, totals.sum),
        uncounted: totals.uncounted,
        empty: Some(texts::NO_OBJECTS),
        groups: vec![Group {
            heading: None,
            columns: Some((texts::CLASS_COLUMN, texts::COUNT_COLUMN)),
            center: Some(texts::class_count(rows.len()).into()),
            rows,
        }],
    }
}

/// The class with the most boxes comes first.
fn rows(totals: &Totals<u32>, classes: &Classes) -> Vec<Row> {
    let mut counts: Vec<_> = totals.kinds.iter().collect();
    // Classes with the same count stay in the order of their numbers.
    counts.sort_by_key(|(_, count)| Reverse(**count));
    counts
        .into_iter()
        .map(|(&class, &count)| Row {
            name: match classes.name(class) {
                Some(name) => name.to_string().into(),
                None => texts::unnamed_class(class).into(),
            },
            color: Some(class_color(class)),
            swatch: false,
            count,
        })
        .collect()
}
