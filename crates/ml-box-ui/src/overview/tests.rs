use super::*;

/// 100 pixels high, in an image of 1000 × 1000.
fn label(class: u32, left: f64, right: f64) -> LabelBox {
    LabelBox::from_pixels(class, left, 100.0, right, 200.0, (1000, 1000)).unwrap()
}

#[test]
fn boxes_on_almost_the_same_area_overlap() {
    let wide = label(0, 100.0, 200.0);
    let almost = label(1, 100.0, 181.0);
    let apart = label(0, 300.0, 400.0);
    for (boxes, expected) in [
        (vec![], vec![]),
        (
            vec![wide.clone(), apart.clone(), almost.clone()],
            vec![true, false, true],
        ),
        (vec![wide.clone(), wide.clone(), almost], vec![true; 3]),
        (vec![wide, label(REDACT, 100.0, 200.0)], vec![true; 2]),
    ] {
        assert_eq!(overlaps(&boxes), expected);
    }
}

#[test]
fn an_iou_of_exactly_the_limit_is_no_overlap() {
    for left in 0..90 {
        let left = f64::from(left) * 10.0;
        let boxes = [label(0, left, left + 100.0), label(0, left, left + 80.0)];
        assert_eq!(overlaps(&boxes), [false; 2], "{left}");
    }
}

#[test]
fn redactions_are_not_counted() {
    let boxes = [7, 0, REDACT, 7].map(|class| label(class, 0.0, 10.0));
    let counts: Vec<_> = counts(&boxes).into_iter().collect();
    assert_eq!(counts, [(0, 1), (7, 2)]);
}
