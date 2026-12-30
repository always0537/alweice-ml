//! The total in the toolbar and the numbers behind it.

use std::path::Path;
use std::time::Duration;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::add_elapsed;

use crate::common::{Place, Screen, text};
use crate::filtering::{MANY, many_images};

const TOTAL: &str = "labels-total";
const DIALOG: &str = "statistics";
const READING: &str = "statistics-reading";
const UNCOUNTED: &str = "statistics-uncounted";
const PIE: (&str, usize) = ("statistics-pie", 0);

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];
const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");

impl Screen<'_> {
    /// Opens the folder again and stops when only the first labels are read.
    fn open_half_read(&mut self, folder: &Path) {
        self.open_without_waiting(folder);
        self.tick_until(|screen| screen.shows("scan"));
        self.tick_until(|screen| !screen.shows("scan") && screen.shows(TOTAL));
        self.tick_until(|screen| {
            screen.frame(|window, _| window.find(TOTAL).label() != Some("0 個物件…"))
        });
    }

    fn assert_row(&mut self, row: usize, expected: &str) {
        self.assert_label(("statistics-row", row), expected);
    }
}

#[gpui_kit::test]
fn the_total_follows_the_labels(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = many_images(&place, "a");
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_half_read(&folder);
    screen.assert_label(TOTAL, "64 個物件…");
    screen.cx.run_until_parked();
    screen.assert_label(TOTAL, "100 個物件");

    screen.drag((50.0, 10.0), (70.0, 30.0));
    screen.assert_label(TOTAL, "101 個物件");
    screen.press("ctrl-z");
    screen.assert_label(TOTAL, "100 個物件");
    screen.press("delete");
    screen.assert_label(TOTAL, "99 個物件");
    screen.click("toolbar-restore");
    screen.assert_label(TOTAL, "100 個物件");
    screen.close();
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

#[gpui_kit::test]
fn the_statistics_go_on_while_open(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = many_images(&place, "a");
    let mut screen = Screen::open(&place, &folder, cx);
    // Otherwise the dialog could look in the same moment in which the time is counted.
    screen
        .cx
        .executor()
        .advance_clock(Duration::from_millis(500));

    screen.open_half_read(&folder);
    screen.frame(|window, cx| window.click(TOTAL, cx));
    screen.assert_label(READING, "正在讀取標註 64 / 100，下面的數字還會變");
    screen.assert_label("statistics-total", "物件總計 64");
    screen.cx.run_until_parked();
    assert!(!screen.shows(READING));
    screen.assert_label("statistics-total", &format!("物件總計 {MANY}"));
    screen.assert_row(0, "car 50 50.0%");

    let pass = |screen: &mut Screen| {
        screen.cx.executor().advance_clock(Duration::from_secs(1));
        screen.cx.run_until_parked();
    };
    // Starts the clock.
    pass(&mut screen);
    screen.hover("statistics-time");
    for seconds in 1..=3 {
        pass(&mut screen);
        screen.assert_drawn("statistics-time", &format!("總耗時 00:00:0{seconds}"));
    }
    screen.close();
}
