use std::fs;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{SharedString, TestAppContext};

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];
const C: [f64; 4] = [10.0, 40.0, 30.0, 60.0];

#[derive(Debug, PartialEq)]
enum Shown {
    Nothing,
    GrayDot,
    Boxes(usize),
}

impl Screen<'_> {
    /// Checks that the count in the corner is the number of boxes.
    #[track_caller]
    fn thumbnail(&mut self, index: usize) -> Shown {
        assert!(self.shows(("thumbnail-picture", index)), "{index}");
        let boxes = (0..9)
            .filter(|number| {
                let id = SharedString::from(format!("thumbnail-box-{index}-{number}"));
                self.shows(id)
            })
            .count();
        let badge = self.frame(|window, _| {
            let badge = window.try_find(("thumbnail-badge", index))?;
            Some(badge.label()?.to_string())
        });
        assert_eq!(badge, (boxes > 0).then(|| boxes.to_string()), "{index}");
        match (boxes, self.shows(("thumbnail-empty", index))) {
            (0, true) => Shown::GrayDot,
            (0, false) => Shown::Nothing,
            (_, false) => Shown::Boxes(boxes),
            (_, true) => panic!("{index} has boxes and a gray dot"),
        }
    }
}

#[gpui_kit::test]
fn thumbnails_show_the_boxes(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [
        ("0.txt", &*text(&[(0, A), (9999, B), (40, C)])),
        ("1.txt", &text(&[(9999, B)])),
        ("3.txt", "0101"),
        ("5.txt", "polygon 1 2 3 4 5 6 7"),
    ];
    for name in ["a", ".deleted"] {
        let folder = place.image_folder(name, 6, &files);
        fs::write(folder.join("4.txt"), [0xff, 0xfe, 0x30]).unwrap();
    }
    let root = place.path("a");
    let mut screen = Screen::open(&place, &root, cx);
    let check = |screen: &mut Screen| {
        for (index, expected) in [
            Shown::Boxes(2),
            Shown::GrayDot,
            Shown::GrayDot,
            Shown::Nothing,
            Shown::Nothing,
            Shown::Nothing,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(screen.thumbnail(index), expected, "{index}");
        }
    };
    check(&mut screen);
    screen.open_folder(&place.path(".deleted"));
    screen.click("mode-confirm");
    check(&mut screen);
    screen.close();
}

#[gpui_kit::test]
fn a_new_box_appears_on_the_thumbnail(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 2, &[("0.txt", &text(&[(0, A)]))]);
    let mut screen = Screen::open(&place, &folder, cx);
    assert_eq!(screen.thumbnail(0), Shown::Boxes(1));
    screen.drag((50.0, 40.0), (70.0, 60.0));
    assert_eq!(screen.thumbnail(0), Shown::Boxes(2));
    assert_eq!(screen.thumbnail(1), Shown::GrayDot);

    screen.close();
}
