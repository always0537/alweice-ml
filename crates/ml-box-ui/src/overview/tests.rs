use super::*;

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
fn overlapping_boxes_come_first_in_the_list() {
    for (overlaps, expected) in [
        (vec![], vec![]),
        (vec![false; 3], vec![0, 1, 2]),
        (vec![false, true, false, true], vec![1, 3, 0, 2]),
    ] {
        assert_eq!(overlapping_first(&overlaps), expected);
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
