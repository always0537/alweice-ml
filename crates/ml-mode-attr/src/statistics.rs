//! What the statistics of a folder tell about its attributes.

#[cfg(test)]
mod tests;

use ml_label::Plate;
use ml_ui::colors::{Rgb, class_color};
use ml_ui::statistics::{Group, Heading, Row, Statistics, Summary};
use ml_ui::{Count, Totals};

use crate::attributes::Attributes;
use crate::color::parse_color;
use crate::texts;

/// The number of a plate, and of one of its items.
pub type Kind = (usize, usize);

/// How far apart the colors of two plates start.
const COLORS_PER_PLATE: usize = 7;

/// Items of a plate with the same name are chosen together, and each of them counts.
pub fn count(plates: &[Plate], attributes: &Attributes) -> Count<Kind> {
    let kinds = plates.iter().enumerate().flat_map(|(plate, content)| {
        (0..content.items.len())
            .filter(move |item| attributes.choices.is_chosen(plates, plate, *item))
            .map(move |item| ((plate, item), 1))
    });
    Count {
        kinds: kinds.collect(),
        has_uncounted: false,
    }
}

pub fn statistics(summary: &Summary<Kind>, plates: &[Plate]) -> Statistics {
    Statistics {
        title: texts::statistics(),
        total: (texts::choice_total(), summary.totals.sum),
        // All images on purpose, also those without a label, like in other labeling
        // tools that read the same folder.
        per_hour: (texts::images_per_hour(), summary.images),
        uncounted: summary.totals.uncounted,
        empty: None,
        groups: groups(&summary.totals, plates),
    }
}

fn groups(totals: &Totals<Kind>, plates: &[Plate]) -> Vec<Group> {
    let group = |(index, plate): (usize, &Plate)| {
        let (kind, total) = if plate.multiple {
            (texts::MULTIPLE, texts::choices())
        } else {
            (texts::SINGLE, texts::images_with_choice())
        };
        let row = |(item, name): (usize, &String)| Row {
            name: name.clone().into(),
            color: if plate.color {
                own_color(name)
            } else {
                u32::try_from(index * COLORS_PER_PLATE + item)
                    .ok()
                    .map(class_color)
            },
            swatch: plate.color,
            count: totals.of(&(index, item)),
        };
        Group {
            heading: Some(Heading {
                name: plate.name.clone().into(),
                kind,
                total,
            }),
            columns: None,
            center: None,
            rows: plate.items.iter().enumerate().map(row).collect(),
        }
    };
    plates.iter().enumerate().map(group).collect()
}

/// `None` also for a color that cannot be seen.
fn own_color(text: &str) -> Option<Rgb> {
    let [red, green, blue, opacity] = parse_color(text)?;
    (opacity > 0).then_some([red, green, blue])
}
