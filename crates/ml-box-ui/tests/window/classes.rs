use std::fs;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext};
use ml_files::{ClassSettings, read_class_settings};
use ml_label::REDACT;

use crate::common::{Place, Screen, text};

const A: [f64; 4] = [10.0, 10.0, 30.0, 30.0];
const B: [f64; 4] = [50.0, 10.0, 70.0, 30.0];

#[gpui_kit::test]
fn a_shortcut_changes_the_class(cx: &mut TestAppContext) {
    let place = Place::new();
    let labels = format!("{} 0.9", text(&[(0, A)]));
    let files = [
        ("0.txt", &*labels),
        ("class.name", "car\nbus\n"),
        (".labeler.conf", r#"{"classShortcuts": {"1": "b"}}"#),
    ];
    let folder = place.image_folder("a", 1, &files);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.click_at(20.0, 20.0);
    screen.press("b");
    screen.assert_saved("0.txt", Some(&text(&[(1, A)])));
    screen.press("ctrl-z");
    screen.assert_saved("0.txt", Some(&labels));

    // Nothing is selected any more, so it is for the next box.
    screen.press("b");
    screen.assert_saved("0.txt", Some(&labels));
    screen.drag((50.0, 10.0), (70.0, 30.0));
    let both = format!("{labels}\n{}", text(&[(1, B)]));
    screen.assert_saved("0.txt", Some(&both));
    screen.close();
}

const CONF: &str = ".labeler.conf";
const NAMES: (&str, &str) = ("class.name", "car\nbus\nvan\n");
/// On nothing.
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

fn problem(class: u32) -> ElementId {
    ("class-shortcut-problem", class).into()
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

    /// Which of these classes are turned on in the dialog.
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
    // Not the box with the shortcut, but the dialog gets it.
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
fn a_taken_key_is_no_shortcut(cx: &mut TestAppContext) {
    let place = Place::new();
    let conf = r#"{"classShortcuts": {"1": "u"}}"#;
    let labels = text(&[(0, A)]);
    let folder = place.image_folder("a", 1, &[("0.txt", &labels), NAMES, (CONF, conf)]);
    place.choose_keys(r#"{"next": "d"}"#);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_settings();
    // It is in the file already.
    screen.assert_label(shortcut(1), "u");
    screen.assert_label(
        problem(1),
        "這個按鍵已經是「清除標註」，這個類別的快捷鍵沒有作用",
    );
    assert!(!screen.shows(problem(0)));

    screen.set_shortcut(0, "g");
    screen.assert_label(shortcut(0), "—");
    screen.assert_label(problem(0), "這個按鍵固定是「十字準線」");
    screen.press("d");
    screen.assert_label(problem(0), "這個按鍵已經是「下一張」");
    screen.press("e");
    screen.assert_label(shortcut(0), "e");
    screen.assert_label(problem(0), "「範圍刪除」會沒有作用");
    screen.press("a");
    screen.assert_label(shortcut(0), "a");
    assert!(!screen.shows(problem(0)));

    screen.set_shortcut(REDACT, "a");
    screen.assert_label(shortcut(0), "—");
    screen.assert_label(shortcut(REDACT), "a");
    screen.set_shortcut(2, "b");
    screen.press("backspace");
    screen.assert_label(shortcut(2), "—");
    screen.click("class-settings-save");

    // It still clears.
    screen.press("u");
    screen.assert_saved("0.txt", None);
    screen.close();
    let expected = settings(&[], &[(1, 'u'), (REDACT, 'a')]);
    assert_eq!(read_class_settings(&folder).unwrap(), expected);
}

#[gpui_kit::test]
fn the_drawing_class_does_not_stay_disabled(cx: &mut TestAppContext) {
    let place = Place::new();
    let conf = r#"{"classShortcuts": {"0": "a"}}"#;
    let folder = place.image_folder("a", 1, &[NAMES, (CONF, conf)]);
    let mut screen = Screen::open(&place, &folder, cx);

    screen.open_settings();
    screen.click(enabled(0));
    // The redaction cannot be turned off.
    screen.click(enabled(REDACT));
    assert_eq!(
        screen.enabled(&[0, 1, 2, REDACT]),
        [false, true, true, true]
    );
    screen.click("class-settings-save");
    screen.assert_label("labels-class", "bus");
    screen.press("a");
    screen.assert_label("labels-class", "car");

    // The settings are read again.
    screen.open_folder(&folder);
    screen.assert_label("labels-class", "bus");
    screen.press("a");
    screen.assert_label("labels-class", "car");
    screen.close();
}

#[gpui_kit::test]
fn settings_do_not_leak_into_another_folder(cx: &mut TestAppContext) {
    let place = Place::new();
    let conf = r#"{"disabledClasses": ["bus"], "classShortcuts": {"2": "a"}}"#;
    let first = place.image_folder("a", 1, &[NAMES, (CONF, conf)]);
    let second = place.image_folder("b", 1, &[NAMES]);
    let mut screen = Screen::open(&place, &first, cx);
    screen.press("a");
    screen.assert_label("labels-class", "van");

    screen.open_folder(&second);
    screen.click("mode-confirm");
    screen.assert_label("labels-class", "car");
    screen.press("a");
    screen.assert_label("labels-class", "car");
    screen.open_settings();
    assert_eq!(screen.enabled(&[0, 1, 2]), [true; 3]);
    screen.assert_label(shortcut(2), "—");
    screen.press("escape");
    screen.close();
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
