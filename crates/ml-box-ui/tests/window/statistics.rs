use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::add_elapsed;

use crate::common::{Place, Screen, text};

const TOTAL: &str = "labels-total";
const DIALOG: &str = "statistics";
const READING: &str = "statistics-reading";
const UNCOUNTED: &str = "statistics-uncounted";
const PIE: (&str, usize) = ("statistics-pie", 0);

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];
const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");

impl Screen<'_> {
    fn assert_row(&mut self, row: usize, expected: &str) {
        self.assert_label(("statistics-row", row), expected);
    }
}

#[gpui_kit::test]
fn the_statistics_show_the_whole_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let files = [
        ("0.txt", &*text(&[(0, A), (0, B), (1, A)])),
        ("1.txt", &format!("{}\nnot a box", text(&[(1, A)]))),
        ("2.txt", &text(&[(7, A)])),
        ("3.txt", "not a box"),
        NAMES,
    ];
    let folder = place.image_folder("a", 5, &files);
    add_elapsed(&folder, 2 * 3_600_000).unwrap();
    let mut screen = Screen::open(&place, &folder, cx);
    screen.click("labels-filter");
    screen.pick("car");
    screen.press("escape");
    screen.assert_label("thumbnails-count", "1 張 / 5 張");

    screen.click(TOTAL);
    for (id, text) in [
        ("statistics-images", "圖片總數 5"),
        ("statistics-total", "物件總計 5"),
        ("statistics-time", "總耗時 02:00:00"),
        ("statistics-rate", "平均 / 小時 3"),
        (
            UNCOUNTED,
            "2 張圖有內容沒有算進去：不是這個模式的格式、讀不到，或有不能顯示的行。",
        ),
    ] {
        screen.assert_label(id, text);
    }
    assert!(!screen.shows(READING));
    screen.assert_label(PIE, "car 40.0%、bus 40.0%、Class 7 20.0%");
    screen.assert_row(0, "car 2 40.0%");
    screen.assert_row(1, "bus 2 40.0%");
    screen.assert_row(2, "Class 7 1 20.0%");

    let leave: [fn(&mut Screen); 2] = [
        |screen| screen.press_without_waiting("escape"),
        |screen| screen.frame(|window, cx| window.click("statistics-close", cx)),
    ];
    for leave in leave {
        assert!(screen.shows(DIALOG));
        leave(&mut screen);
        let before = screen.is_on("labels-crosshair");
        screen.press("g");
        assert_eq!(screen.is_on("labels-crosshair"), !before);
        assert!(!screen.shows(DIALOG));
        screen.click(TOTAL);
    }
    screen.press("escape");

    let one_class = text(&[(0, A), (0, B)]);
    let folder = place.image_folder("b", 1, &[("0.txt", &one_class), NAMES]);
    screen.open_folder(&folder);
    screen.click("mode-confirm");
    screen.click(TOTAL);
    screen.assert_label(PIE, "car 100.0%");
    assert!(!screen.shows(UNCOUNTED));
    screen.press("escape");

    let folder = place.image_folder("c", 1, &[]);
    screen.open_folder(&folder);
    screen.click("mode-confirm");
    screen.click(TOTAL);
    screen.assert_label("statistics-empty", "尚未偵測到任何標註物件");
    assert!(!screen.shows(PIE));
    screen.close();
}
