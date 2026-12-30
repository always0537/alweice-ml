use ml_label::REDACT;
use ml_session::Label;

use super::*;

/// One box for each class, and the lines that are not boxes.
fn labels(classes: &[u32], kept: &[&str]) -> BoxLabels {
    let lines: Vec<_> = classes
        .iter()
        .map(|class| format!("{class} 0.5 0.5 0.1 0.1"))
        .chain(kept.iter().map(ToString::to_string))
        .collect();
    BoxLabels::parse(&lines.join("\n"))
}

#[test]
fn an_image_counts_its_objects() {
    for (labels, kinds, has_uncounted) in [
        (labels(&[], &[]), vec![], false),
        (labels(&[2, 0, 2], &[]), vec![(0, 1), (2, 2)], false),
        (labels(&[REDACT, 1], &[]), vec![(1, 1)], false),
        (labels(&[1], &["not a box"]), vec![(1, 1)], true),
    ] {
        let expected = Count {
            kinds: kinds.into_iter().collect(),
            has_uncounted,
        };
        assert_eq!(count(&labels), expected, "{labels:?}");
    }
}

#[test]
fn the_most_frequent_class_comes_first() {
    let images = [labels(&[1, 7, 0, 2], &[]), labels(&[REDACT, 2, 7, 2], &[])];
    let totals = Totals::new(images.iter().map(Label::Ready), count);
    let classes = Classes {
        names: ["car", "bus", "van"].map(str::to_string).to_vec(),
        ..Classes::default()
    };
    let row = |name: &'static str, class, count| Row {
        name: name.into(),
        color: Some(class_color(class)),
        swatch: false,
        count,
    };
    assert_eq!(
        rows(&totals, &classes),
        [
            row("van", 2, 3),
            row("Class 7", 7, 2),
            row("car", 0, 1),
            row("bus", 1, 1),
        ]
    );
}
