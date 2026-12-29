use super::*;

const IMAGE: (u32, u32) = (100, 80);

/// The edges of the first box are at 10.1, 20.1, 40.1 and 60.1.
const TEXT: &str = "3 0.251000 0.501250 0.300000 0.500000 0.9\n\
                    4 0.700000 0.500000 0.201000 0.500000 0.8\n\
                    not a box";

fn moved(label: &LabelBox, pixels: f64) -> LabelBox {
    LabelBox {
        x: label.x + pixels / f64::from(IMAGE.0),
        ..label.clone()
    }
}

#[test]
fn a_box_on_the_same_pixels_is_no_edit() {
    let labels = BoxLabels::parse(TEXT);
    for pixels in [0.0, 0.3, -0.3] {
        let edit = Edit::Reshape(0, moved(&labels.boxes[0], pixels));
        assert_eq!(apply(&edit, &labels, IMAGE), None, "{pixels}");
    }
    assert_eq!(apply(&Edit::Remove(vec![]), &labels, IMAGE), None);
}

#[test]
fn a_moved_box_loses_only_its_own_extra_column() {
    let labels = BoxLabels::parse(TEXT);
    // The class of the new shape does not matter.
    let shape = LabelBox {
        class: 9,
        ..moved(&labels.boxes[0], 5.0)
    };
    let new = apply(&Edit::Reshape(0, shape), &labels, IMAGE).unwrap();
    let expected = BoxLabels {
        boxes: vec![
            LabelBox::from_pixels(3, 15.0, 20.0, 45.0, 60.0, IMAGE).unwrap(),
            LabelBox {
                extra: Some("0.8".to_string()),
                ..LabelBox::from_pixels(4, 60.0, 20.0, 80.0, 60.0, IMAGE).unwrap()
            },
        ],
        kept: vec!["not a box".to_string()],
    };
    assert_eq!(new, expected);
}

#[test]
fn another_class_drops_the_extra_column_but_the_same_one_is_no_edit() {
    let labels = BoxLabels::parse(TEXT);
    let new = apply(&Edit::SetClass(1, 9999), &labels, IMAGE).unwrap();
    let changed = |label: &LabelBox| (label.class, label.extra.clone());
    assert_eq!(changed(&new.boxes[0]), (3, Some("0.9".to_string())));
    assert_eq!(changed(&new.boxes[1]), (9999, None));
    assert_eq!(apply(&Edit::SetClass(1, 4), &labels, IMAGE), None);
    assert_eq!(apply(&Edit::SetClass(2, 4), &labels, IMAGE), None);
}

#[test]
fn boxes_are_added_last_and_removed_by_number() {
    let labels = BoxLabels::parse(TEXT);
    let classes = |edit: &Edit| -> Vec<u32> {
        let new = apply(edit, &labels, IMAGE).unwrap();
        assert_eq!(new.kept, labels.kept);
        new.boxes.iter().map(|label| label.class).collect()
    };
    let added = LabelBox::from_pixels(5, 0.0, 0.0, 10.0, 10.0, IMAGE).unwrap();
    assert_eq!(classes(&Edit::Add(added)), [3, 4, 5]);
    assert_eq!(classes(&Edit::Remove(vec![0])), [4]);
    assert_eq!(classes(&Edit::Remove(vec![0, 1])), [0; 0]);
}
