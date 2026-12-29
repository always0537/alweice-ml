use super::*;

fn label(class: u32, [x, y, width, height]: [f64; 4], extra: Option<&str>) -> LabelBox {
    LabelBox {
        class,
        x,
        y,
        width,
        height,
        extra: extra.map(str::to_string),
    }
}

#[test]
fn lines_become_boxes_or_are_kept() {
    let numbers = [0.5, 0.5, 0.25, 0.125];
    for (line, expected) in [
        ("0 0.5 0.5 0.25 0.125", label(0, numbers, None)),
        (" \t0\t0.5   0.5 \t 0.25\t0.125  ", label(0, numbers, None)),
        ("3 0.5 0.5 0.25 0.125 0.87", label(3, numbers, Some("0.87"))),
        ("1.0 0.5 0.5 0.25 0.125", label(1, numbers, None)),
        (
            "9999 0.5 0.5 1 1",
            label(REDACT, [0.5, 0.5, 1.0, 1.0], None),
        ),
        (
            "0 0.0999995 0.5 0.2 0.1",
            label(0, [0.0999995, 0.5, 0.2, 0.1], None),
        ),
    ] {
        let labels = BoxLabels {
            boxes: vec![expected],
            kept: vec![],
        };
        assert_eq!(BoxLabels::parse(line), labels, "{line:?}");
    }
    for line in [
        "0 0.099998 0.5 0.2 0.1",
        "0 0.5 0.95 0.1 0.2",
        "0 0.5 0.5 0.1",
        "0 0.1 0.1 0.9 0.1 0.9 0.9",
        "0 0.5 0.5 0 0.1",
        "0 0.5 0.5 0.1 -0.1",
        "-1 0.5 0.5 0.1 0.1",
        "1.5 0.5 0.5 0.1 0.1",
        "car 0.5 0.5 0.1 0.1",
        "4294967296 0.5 0.5 0.1 0.1",
        "0 0.5 0.5 0.1 NaN",
        "0 inf 0.5 0.1 0.1",
        "0 0.5 0.5 inf 0.1",
        "0101",
        "  # a  note ",
    ] {
        let labels = BoxLabels {
            boxes: vec![],
            kept: vec![line.to_string()],
        };
        for text in [line.to_string(), format!("{line}\r")] {
            assert_eq!(BoxLabels::parse(&text), labels, "{text:?}");
        }
    }
}

#[test]
fn text_without_lines_is_empty() {
    for text in ["", "\u{feff}", "\u{feff} \t\r\n\r\n\n  "] {
        assert_eq!(BoxLabels::parse(text), BoxLabels::default(), "{text:?}");
    }
}

#[test]
fn boxes_come_first_and_kept_lines_stay() {
    let text = "\u{feff}0 0.5 0.5 0.250 0.25 0.90\r\n# note\r\n\r\n2 0.25 0.25 0.5 0.5\r\n";
    assert_eq!(
        BoxLabels::parse(text).to_text().as_deref(),
        Some("0 0.5 0.5 0.25 0.25 0.90\n2 0.25 0.25 0.5 0.5\n# note")
    );
}

#[test]
fn nothing_left_means_no_file() {
    assert_eq!(BoxLabels::default().to_text(), None);
    assert_eq!(
        BoxLabels::parse("# note\n").to_text().as_deref(),
        Some("# note")
    );
}

/// The image size, a line, and the line after aligning. Other labeling tools
/// that read the same folder write the same numbers.
const ALIGNED: &[((u32, u32), &str, &str)] = &[
    (
        (1920, 1080),
        "0 0.512345 0.487654 0.123456 0.234567",
        "0 0.5122395833333333 0.4875 0.12343750000000003 0.23425925925925928",
    ),
    (
        (1365, 767),
        "2 0.333333 0.666667 0.101010 0.055555",
        "2 0.3333333333333333 0.666883963494133 0.10109890109890107 0.05606258148631027",
    ),
    (
        (1080, 1920),
        "5 0.250000 0.750000 0.031250 0.015625",
        "5 0.25 0.75 0.03148148148148147 0.015625",
    ),
    (
        (640, 480),
        "1 0.5 0.5 0.1 0.1",
        "1 0.5 0.5 0.10000000000000003 0.10000000000000003",
    ),
    (
        (640, 480),
        "1 0.18359375 0.140625 0.0515625 0.04375",
        "1 0.18359375 0.140625 0.05156250000000001 0.04375000000000001",
    ),
    (
        (1920, 1080),
        "0 0.026042 0.046296 0.052083 0.092593",
        "0 0.026041666666666668 0.046296296296296294 0.052083333333333336 0.09259259259259259",
    ),
    (
        (1920, 1080),
        "0 0.973958 0.953704 0.052083 0.092593",
        "0 0.9739583333333334 0.9537037037037037 0.05208333333333326 0.09259259259259256",
    ),
    ((1920, 1080), "3 0.5 0.5 1 1", "3 0.5 0.5 1 1"),
    (
        (128, 128),
        "0 0.162109375 0.201171875 0.16015625 0.22265625",
        "0 0.16796875 0.20703125 0.1640625 0.2265625",
    ),
    (
        (256, 256),
        "0 0.0830078125 0.1259765625 0.009765625 0.017578125",
        "0 0.083984375 0.126953125 0.01171875 0.01953125",
    ),
    (
        (128, 128),
        "0 0.888671875 0.853515625 0.22265625 0.29296875",
        "0 0.890625 0.85546875 0.21875 0.2890625",
    ),
    (
        (1000, 800),
        "0 0.0999995 0.0499995 0.2 0.1",
        "0 0.1 0.05 0.2 0.1",
    ),
    (
        (1000, 800),
        "0 0.9000005 0.9500005 0.2 0.1",
        "0 0.9 0.95 0.19999999999999996 0.10000000000000009",
    ),
    (
        (1920, 1080),
        "7 0.49973958333333335 0.49953703703703706 0.0005208333333333333 0.000925925925925926",
        "7 0.49973958333333335 0.49953703703703706 0.0005208333333333037 0.0009259259259258856",
    ),
    (
        (1000, 1000),
        "7 0.5003 0.5003 0.0006 0.0006",
        "7 0.5005 0.5005 0.0009999999999999454 0.0009999999999999454",
    ),
    (
        (12000, 9000),
        "4 0.123457 0.765432 0.004321 0.001234",
        "4 0.1235 0.7653888888888889 0.004333333333333342 0.0012222222222222356",
    ),
    (
        (20001, 15003),
        "4 0.654321 0.123456 0.333333 0.246913",
        "4 0.6543422828858557 0.12344197827101247 0.33333333333333326 0.24688395654202494",
    ),
    (
        (1920, 1080),
        "9999 0.700001 0.200002 0.300003 0.100004",
        "9999 0.7 0.2 0.30000000000000004 0.09999999999999998",
    ),
    (
        (800, 600),
        "1.0 5e-1 0.5 2.5e-1 0.25",
        "1 0.5 0.5 0.25 0.25",
    ),
];

/// The image size, and a line whose box would have no width after aligning.
const VANISHING: &[((u32, u32), &str)] = &[
    ((1000, 1000), "7 0.5002 0.5002 0.0004 0.1"),
    ((128, 128), "7 0.998046875 0.1171875 0.00390625 0.078125"),
];

fn align_text(text: &str, image: (u32, u32)) -> Option<String> {
    BoxLabels::parse(text).aligned(image).to_text()
}

#[test]
fn aligned_boxes_match_other_tools() {
    for (image, line, expected) in ALIGNED {
        assert_eq!(
            align_text(line, *image).as_deref(),
            Some(*expected),
            "{line:?}"
        );
    }
}

#[test]
fn aligning_twice_changes_nothing() {
    for (image, _, line) in ALIGNED {
        assert_eq!(align_text(line, *image).as_deref(), Some(*line));
    }
}

#[test]
fn written_text_reads_back_the_same() {
    for (_, _, line) in ALIGNED {
        let labels = BoxLabels::parse(line);
        assert_eq!(labels.kept, Vec::<String>::new(), "{line:?}");
        assert_eq!(labels.to_text().as_deref(), Some(*line));
    }
}

#[test]
fn boxes_that_would_vanish_keep_their_values() {
    for (image, line) in VANISHING {
        let other = "1 0.3333 0.3333 0.2222 0.2222";
        let aligned_other = align_text(other, *image).unwrap();
        assert_ne!(aligned_other, other);
        assert_eq!(
            align_text(&format!("{other}\n{line}\n{other}"), *image),
            Some(format!("{aligned_other}\n{line}\n{aligned_other}"))
        );
    }
}

#[test]
fn aligning_keeps_everything_else() {
    let text = "0 0.5003 0.5 0.2 0.2 0.87\n# note\n0 0.1 0.1 0.9 0.1 0.9 0.9";
    let labels = BoxLabels::parse(text);
    let aligned = labels.clone().aligned((100, 100));
    assert_ne!(aligned.boxes[0].x, labels.boxes[0].x);
    assert_eq!(aligned.boxes[0].extra.as_deref(), Some("0.87"));
    assert_eq!(aligned.kept, labels.kept);
}

#[test]
fn boxes_from_pixels() {
    for (image, class, [left, top, right, bottom], expected) in [
        (
            (1920, 1080),
            0,
            [100.2, 50.7, 300.9, 210.3],
            Some(
                "0 0.10442708333333334 0.12129629629629629 0.10468749999999999 0.14814814814814814",
            ),
        ),
        (
            (1920, 1080),
            3,
            [-25.4, -3.0, 120.6, 88.8],
            Some(
                "3 0.031510416666666666 0.0412037037037037 0.06302083333333333 0.0824074074074074",
            ),
        ),
        (
            (1920, 1080),
            1,
            [1800.5, 1000.25, 2500.0, 1300.0],
            Some(
                "1 0.9690104166666667 0.9629629629629629 0.061979166666666696 0.07407407407407418",
            ),
        ),
        (
            (1365, 767),
            9999,
            [-10.0, -10.0, 5000.0, 5000.0],
            Some("9999 0.5 0.5 1 1"),
        ),
        (
            (640, 480),
            2,
            [10.2, 10.2, 11.1, 11.1],
            Some("2 0.01640625 0.021875 0.0015625000000000014 0.002083333333333333"),
        ),
        ((640, 480), 2, [10.2, 10.2, 10.6, 30.0], None),
        ((640, 480), 2, [-30.0, 10.0, -5.0, 30.0], None),
        ((128, 128), 2, [127.5, 10.0, 128.0, 20.0], None),
    ] {
        let label = LabelBox::from_pixels(class, left, top, right, bottom, image);
        let line = label.map(|label| {
            assert_eq!(label.extra, None);
            let labels = BoxLabels {
                boxes: vec![label],
                kept: vec![],
            };
            labels.to_text().unwrap()
        });
        assert_eq!(line.as_deref(), expected, "{left} {top} {right} {bottom}");
    }
}

#[test]
fn overlap_of_two_boxes() {
    for (first, second, expected) in [
        (
            [0.5, 0.5, 0.2, 0.2],
            [0.5, 0.5, 0.2, 0.2],
            0.9999999999999987,
        ),
        (
            [0.25, 0.5, 0.5, 1.0],
            [0.5, 0.5, 0.5, 1.0],
            0.3333333333333333,
        ),
        ([0.25, 0.25, 0.5, 0.5], [0.75, 0.25, 0.5, 0.5], 0.0),
        ([0.25, 0.25, 0.1, 0.1], [0.75, 0.75, 0.1, 0.1], 0.0),
        ([0.5, 0.5, 0.3125, 0.5], [0.5, 0.5, 0.25, 0.5], 0.8),
        (
            [0.3, 0.3, 0.2, 0.2],
            [0.31, 0.31, 0.2, 0.2],
            0.8223234624145789,
        ),
    ] {
        let (one, two) = (label(0, first, None), label(1, second, None));
        assert_eq!(one.iou(&two), expected, "{first:?} {second:?}");
        assert_eq!(two.iou(&one), expected, "{second:?} {first:?}");
    }
}
