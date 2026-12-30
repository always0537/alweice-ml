//! Choosing the classes of the images to list.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use gpui_kit::test::{ElementSnapshot, TestEventExt, TestQueryExt, TestWindowExt};
use gpui_kit::{ElementId, MouseButton, TestAppContext, Window};
use ml_ui::Language;

use crate::common::{Place, Screen, text};

const FILTER: &str = "labels-filter";
const READING: &str = "labels-filter-reading";
const TITLE: &str = "thumbnails-title";

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
/// On the tag of `A`, and on nothing.
const TAG: (f64, f64) = (11.0, 11.0);
const NOTHING: (f64, f64) = (45.0, 60.0);

const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");
/// More labels than are read at once.
pub const MANY: usize = 100;

impl Screen<'_> {
    /// Clicks an item of the open list.
    pub fn pick(&mut self, title: &str) {
        self.pick_without_waiting(title);
        self.cx.run_until_parked();
    }

    fn pick_without_waiting(&mut self, title: &str) {
        self.frame(|window, cx| {
            let at = item(window, title).unwrap().bounds();
            window.pointer_move(at.center(), None, cx);
            window.pointer_down(at.center(), MouseButton::Left, cx);
            window.pointer_up(at.center(), MouseButton::Left, cx);
        });
    }

    /// Whether the list is open and has this item.
    pub fn has_item(&mut self, title: &str) -> bool {
        self.frame(|window, _| item(window, title).is_some())
    }

    /// The numbers of the first images in the list of thumbnails.
    fn listed(&mut self) -> Vec<usize> {
        self.frame(|window, _| {
            (0..MANY)
                .filter(|index| window.try_find(("thumbnail", *index)).is_some())
                .collect()
        })
    }

    /// Opens the folder again and chooses a class before all labels are read.
    fn filter_early(&mut self, folder: &Path, class: &str) {
        self.open_without_waiting(folder);
        self.tick_until(|screen| screen.shows("scan"));
        self.tick_until(|screen| !screen.shows("scan"));
        self.frame(|window, cx| window.click(FILTER, cx));
        self.tick_until(|screen| screen.has_item(class));
        self.pick_without_waiting(class);
        assert!(self.shows(READING), "all labels were read before");
    }
}

/// An item of the open list. Other elements can have the same text.
fn item(window: &Window, title: &str) -> Option<ElementSnapshot> {
    let is_popup =
        |id: &ElementId| matches!(id, ElementId::NamedInteger(name, _) if name == "combobox-popup");
    window
        .find_all_by_label(title)
        .into_iter()
        .find(|element| element.path().iter().any(is_popup))
}

/// Images of a car at even numbers and of a bus at odd ones.
pub fn many_images(place: &Place, name: &str) -> PathBuf {
    let labels = [text(&[(0, A)]), text(&[(1, A)])];
    let names: Vec<_> = (0..MANY).map(|index| format!("{index}.txt")).collect();
    let mut files: Vec<_> = (0..MANY)
        .map(|index| (&*names[index], &*labels[index % 2]))
        .collect();
    files.push(NAMES);
    place.image_folder(name, MANY, &files)
}

/// Other programs can only read the file as long as the result exists.
fn hold(file: &Path) -> File {
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(file)
        .unwrap()
}

#[gpui_kit::test]
fn images_are_filtered_by_class(cx: &mut TestAppContext) {
    let place = Place::new();
    let (car, bus) = (text(&[(0, A)]), text(&[(1, A)]));
    let files = [("0.txt", &*car), ("1.txt", &bus), ("3.txt", &car), NAMES];
    let folder = place.image_folder("a", 4, &files);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.assert_label(FILTER, "全部");
    assert!(!screen.is_on(FILTER));

    screen.click(FILTER);
    screen.pick("car");
    screen.assert_label(FILTER, "car");
    assert!(screen.is_on(FILTER));
    assert_eq!(screen.listed(), [0, 3]);
    screen.pick("無標註");
    screen.assert_label(FILTER, "已選 2 項");
    assert_eq!(screen.listed(), [0, 2, 3]);
    assert!(!screen.shows(READING));

    screen.press("delete");
    assert!(!folder.join(".deleted").exists());
    assert!(screen.has_item("bus"), "the list is closed");

    let leave: [fn(&mut Screen); 2] = [
        |screen| screen.press("escape"),
        |screen| screen.click_at(NOTHING.0, NOTHING.1),
    ];
    for leave in leave {
        leave(&mut screen);
        assert!(!screen.has_item("bus"), "the list is open");
        screen.assert_label("canvas-picture", "0.bmp");
        screen.press("right");
        screen.assert_label("canvas-picture", "2.bmp");
        let before = screen.is_on("labels-crosshair");
        screen.press("g");
        assert_eq!(screen.is_on("labels-crosshair"), !before);
        // There is no filter panel to open.
        let canvas = screen.bounds("canvas");
        screen.press("f");
        assert_eq!(screen.bounds("canvas"), canvas);
        screen.press("left");
        screen.click(FILTER);
    }

    screen.pick("全部");
    screen.assert_label(FILTER, "全部");
    assert!(!screen.is_on(FILTER));
    assert_eq!(screen.listed(), [0, 1, 2, 3]);
    screen.close();
}

#[gpui_kit::test]
fn an_edit_does_not_change_the_list(cx: &mut TestAppContext) {
    let place = Place::new();
    let car = text(&[(0, A)]);
    let files = [("0.txt", &*car), ("1.txt", &car), NAMES];
    let folder = place.image_folder("a", 3, &files);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.click(FILTER);
    screen.pick("car");
    screen.press("escape");

    screen.right_click_at(TAG.0, TAG.1);
    screen.click(("class-option", 1_u32));
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));
    assert_eq!(screen.listed(), [0, 1]);
    screen.assert_label("canvas-picture", "0.bmp");

    screen.click(FILTER);
    screen.pick("van");
    assert_eq!(screen.listed(), [1]);
    screen.assert_label("canvas-picture", "1.bmp");
    screen.close();
}

#[gpui_kit::test]
fn the_filter_lists_every_class(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(1, A)]);
    let disabled = (".labeler.conf", r#"{"disabledClasses": ["bus"]}"#);
    let folder = place.image_folder("a", 2, &[("1.txt", &labels), NAMES, disabled]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.click(FILTER);
    for title in ["全部", "無標註", "car", "bus", "van"] {
        assert!(screen.has_item(title), "{title}");
    }
    assert!(!screen.has_item("REDACT"));
    screen.pick("bus");
    screen.press("escape");
    assert_eq!(screen.listed(), [1]);

    screen.right_click_at(NOTHING.0, NOTHING.1);
    screen.type_text("tram");
    screen.click("class-option-add");
    screen.assert_label(FILTER, "bus");
    assert_eq!(screen.listed(), [1]);
    screen.click(FILTER);
    screen.pick("tram");
    screen.assert_label(FILTER, "已選 2 項");
    screen.press("escape");

    let folder = place.image_folder("b", 2, &[("1.txt", &labels)]);
    screen.open_folder(&folder);
    screen.click("mode-confirm");
    screen.assert_label(FILTER, "全部");
    screen.click(FILTER);
    assert!(screen.has_item("全部"));
    assert!(!screen.has_item("bus"));
    screen.pick("無標註");
    assert_eq!(screen.listed(), [0]);
    screen.close();
}

#[gpui_kit::test]
fn the_filter_waits_for_the_labels(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = many_images(&place, "a");
    let mut screen = Screen::open(&place, &folder, cx);

    screen.filter_early(&folder, "car");
    screen.tick_until(|screen| {
        let text = "正在讀取標註 64 / 100";
        screen.frame(|window, _| window.find(READING).label() == Some(text))
    });
    screen.assert_label(FILTER, "car");
    screen.assert_label(TITLE, "圖片列表");
    assert_eq!(screen.listed()[..3], [0, 1, 2]);

    screen.cx.run_until_parked();
    assert!(!screen.shows(READING));
    screen.assert_label("thumbnails-count", "50 張 / 100 張");
    assert_eq!(screen.listed()[..3], [0, 2, 4]);
    screen.close();
}

#[gpui_kit::test]
fn the_filter_survives_deleting(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = many_images(&place, "a");
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click(FILTER);
    screen.pick("car");
    screen.press("escape");
    screen.press("delete");
    screen.assert_label(FILTER, "car");
    screen.assert_label("thumbnails-count", "49 張 / 99 張");
    assert_eq!(screen.listed()[..2], [2, 4]);
    screen.click("toolbar-restore");
    screen.assert_label("thumbnails-count", "50 張 / 100 張");
    assert_eq!(screen.listed()[..2], [0, 2]);

    screen.click("toolbar-trash");
    assert!(!screen.shows(FILTER));
    screen.click("toolbar-trash");
    screen.assert_label(FILTER, "car");
    screen.assert_label("thumbnails-count", "50 張 / 100 張");

    // The first image is one with a car. It cannot be moved, and the next time it can.
    for (is_held, count, first) in [(true, "50 張 / 100 張", 0), (false, "49 張 / 99 張", 2)] {
        let held = is_held.then(|| hold(&folder.join("0.bmp")));
        screen.filter_early(&folder, "car");
        screen.frame(|window, cx| window.press("escape", cx));
        screen.tick_until(|screen| screen.shows("canvas-picture"));
        assert!(screen.shows(READING), "all labels were read before");
        screen.press_without_waiting("delete");
        assert!(screen.shows("moving"));
        screen.cx.run_until_parked();
        drop(held);

        assert_eq!(folder.join("0.bmp").exists(), is_held);
        screen.assert_label(FILTER, "car");
        assert!(!screen.shows(READING));
        screen.assert_label("thumbnails-count", count);
        assert_eq!(screen.listed()[0], first);
    }
    screen.close();
}

#[gpui_kit::test]
fn the_filter_changes_its_language(cx: &mut TestAppContext) {
    let place = Place::new();
    let (car, bus) = (text(&[(0, A)]), text(&[(1, A)]));
    let folder = place.image_folder("a", 3, &[("0.txt", &*car), ("1.txt", &bus), NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);
    screen.click(FILTER);

    // First only the images without labels, and then also those with a car.
    for (title, chinese, english, listed) in [
        ("無標註", "無標註", "No labels", &[2][..]),
        ("car", "已選 2 項", "2 selected", &[0, 2]),
    ] {
        screen.pick(title);
        let lists = screen.lists();
        for (language, text, items, others) in [
            (
                Language::English,
                english,
                ["All", "No labels"],
                ["全部", "無標註"],
            ),
            (
                Language::Chinese,
                chinese,
                ["全部", "無標註"],
                ["All", "No labels"],
            ),
        ] {
            screen.set_language(language);
            screen.assert_label(FILTER, text);
            assert!(screen.is_on(FILTER), "{text}");
            assert!(items.iter().all(|item| screen.has_item(item)), "{text}");
            assert!(!others.iter().any(|item| screen.has_item(item)), "{text}");
            assert_eq!(screen.listed(), listed, "{text}");
        }
        assert_eq!(screen.lists(), lists);
    }
    screen.close();
}
