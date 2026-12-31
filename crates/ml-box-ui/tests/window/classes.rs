use std::fs;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext};
use ml_files::{ClassSettings, read_class_settings};

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];

const CONF: &str = ".labeler.conf";
const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");
const NOTHING: (f64, f64) = (45.0, 60.0);

fn option(class: u32) -> ElementId {
    ("class-option", class).into()
}

fn enabled(class: u32) -> ElementId {
    ("class-enabled", class).into()
}

fn shortcut(class: u32) -> ElementId {
    ("class-shortcut", class).into()
}

fn settings(disabled: &[&str], shortcuts: &[(u32, char)]) -> ClassSettings {
    ClassSettings {
        disabled: disabled.iter().map(|name| name.to_string()).collect(),
        shortcuts: shortcuts.iter().copied().collect(),
    }
}

impl Screen<'_> {
    fn open_settings(&mut self) {
        self.click("labels-class-settings");
        assert!(self.shows("class-settings"));
    }

    fn set_shortcut(&mut self, class: u32, key: &str) {
        self.click(shortcut(class));
        self.press(key);
    }

    fn enabled(&mut self, classes: &[u32]) -> Vec<bool> {
        self.frame(|window, _| {
            let checked = |class: &u32| window.find(enabled(*class)).checked() == Some(true);
            classes.iter().map(checked).collect()
        })
    }
}

#[gpui_kit::test]
fn class_settings_are_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = text(&[(0, A)]);
    let conf = r#"{"lastIndex": 0, "other": [1], "disabledClasses": ["gone"]}"#;
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES, (CONF, conf)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_settings();
    screen.click(enabled(1));
    screen.set_shortcut(2, "shift-r");
    screen.assert_label(shortcut(2), "r");
    screen.assert_label(shortcut(0), "—");
    screen.press("enter");
    assert!(!screen.shows("class-settings"));

    screen.right_click_at(NOTHING.0, NOTHING.1);
    assert!(screen.shows(option(0)));
    assert!(!screen.shows(option(1)));
    screen.press("escape");
    screen.click_at(20.0, 20.0);
    screen.press("r");
    screen.assert_saved("0.txt", Some(&text(&[(2, A)])));
    screen.close();

    let expected = settings(&["gone", "bus"], &[(2, 'r')]);
    assert_eq!(read_class_settings(&folder).unwrap(), expected);
    let conf = fs::read_to_string(folder.join(CONF)).unwrap();
    let conf: String = conf.split_whitespace().collect();
    assert!(conf.contains(r#""lastIndex":0"#), "{conf}");
    assert!(conf.contains(r#""other":[1]"#), "{conf}");
}

#[gpui_kit::test]
fn class_settings_can_be_cancelled(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[NAMES]);
    let mut screen = Screen::open(&place, &folder, cx);

    type Way = fn(&mut Screen);
    let ways: [(&str, Way); 2] = [
        ("cancel", |screen| screen.click("class-settings-cancel")),
        ("escape", |screen| screen.press("escape")),
    ];
    for (name, way) in ways {
        screen.open_settings();
        screen.click("class-settings-none");
        assert_eq!(screen.enabled(&[0, 1, 2]), [false; 3], "{name}");
        screen.set_shortcut(0, "a");
        way(&mut screen);
        assert!(!screen.shows("class-settings"), "{name}");

        screen.open_settings();
        assert_eq!(screen.enabled(&[0, 1, 2]), [true; 3], "{name}");
        screen.assert_label(shortcut(0), "—");
        screen.press("escape");
    }
    screen.assert_label("labels-class", "car");
    screen.close();
    let saved = read_class_settings(&folder).unwrap();
    assert_eq!(saved, ClassSettings::default());
}

#[gpui_kit::test]
fn unreadable_settings_cannot_be_changed(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.image_folder("a", 1, &[NAMES]);
    fs::write(folder.join(CONF), [0x7b, 0xff, 0x7d]).unwrap();
    let mut screen = Screen::open(&place, &folder, cx);

    screen.assert_label(
        "labels-class-settings",
        "無法讀取類別設定，請重新開啟資料夾",
    );
    assert!(!screen.is_enabled("labels-class-settings"));
    screen.click("labels-class-settings");
    assert!(!screen.shows("class-settings"));
    screen.close();
}
