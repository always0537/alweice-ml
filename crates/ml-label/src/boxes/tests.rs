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
