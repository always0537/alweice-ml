use ml_label::{parse_choices, parse_plates};
use ml_session::Label;

use super::*;

/// The second plate has the same item twice.
const PLATES: &str = "single text GENDER Male Female
multiple text HAT Yes No Yes
multiple color TOP 255,0,0 Other Transparent Blue";

fn attributes(text: &str, plates: &[Plate]) -> Attributes {
    parse_choices(text, plates).unwrap().into()
}

#[test]
fn every_chosen_item_counts() {
    let plates = parse_plates(PLATES).unwrap();
    for (text, kinds) in [
        ("", vec![]),
        ("000000000", vec![]),
        ("010000000", vec![(0, 1)]),
        ("100101001", vec![(0, 0), (1, 1), (2, 0), (2, 3)]),
        // Only one of the items with the same name is in the file.
        ("001000000", vec![(1, 0), (1, 2)]),
    ] {
        let expected = Count {
            kinds: kinds.into_iter().map(|kind| (kind, 1)).collect(),
            has_uncounted: false,
        };
        assert_eq!(count(&plates, &attributes(text, &plates)), expected);
    }
}

#[test]
fn every_plate_lists_all_of_its_items() {
    let plates = parse_plates(PLATES).unwrap();
    let images = ["100010000", "101000001", "", "000000000"].map(|text| attributes(text, &plates));
    let foreign = Attributes::default();
    let labels = images
        .iter()
        .map(Label::Ready)
        .chain([Label::Foreign(&foreign)]);
    let totals = Totals::new(labels, |attributes| count(&plates, attributes));
    assert_eq!(totals.uncounted, 1);

    let groups = groups(&totals, &plates);
    let headings: Vec<_> = groups
        .iter()
        .map(|group| {
            let heading = group.heading.as_ref().unwrap();
            (heading.name.as_ref(), heading.kind, heading.total)
        })
        .collect();
    assert_eq!(
        headings,
        [
            ("GENDER", "SINGLE", "已選圖片"),
            ("HAT", "MULTI", "勾選次數"),
            ("TOP", "MULTI", "勾選次數"),
        ]
    );
    let counts: Vec<Vec<_>> = groups
        .iter()
        .map(|group| group.rows.iter().map(|row| row.count).collect())
        .collect();
    assert_eq!(counts, [vec![2, 0], vec![2, 0, 2], vec![0, 0, 0, 1]]);
}

#[test]
fn items_have_the_color_of_their_place_or_their_own() {
    let plates = parse_plates(PLATES).unwrap();
    let totals = Totals::new([], |attributes| count(&plates, attributes));
    let colors: Vec<Vec<_>> = groups(&totals, &plates)
        .iter()
        .map(|group| {
            group
                .rows
                .iter()
                .map(|row| (row.color, row.swatch))
                .collect()
        })
        .collect();
    let text = |number| (Some(class_color(number)), false);
    let own = |color| (color, true);
    assert_eq!(
        colors,
        [
            vec![text(0), text(1)],
            vec![text(7), text(8), text(9)],
            vec![
                own(Some([255, 0, 0])),
                own(None),
                own(None),
                own(Some([0, 0, 255])),
            ],
        ]
    );
}

#[test]
fn the_rate_is_about_all_images() {
    let plates = parse_plates(PLATES).unwrap();
    let labeled = attributes("100010000", &plates);
    let labels = [Label::Ready(&labeled), Label::Unread, Label::Unread];
    let summary = Summary {
        totals: Totals::new(labels, |attributes| count(&plates, attributes)),
        read: 1,
        images: 3,
    };
    let statistics = statistics(&summary, &plates);
    assert_eq!(statistics.per_hour, ("圖片 / 小時", 3));
    // The items with the same name are two.
    assert_eq!(statistics.total, ("紀錄總數", 3));
}
