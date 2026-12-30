//! The dialog with the settings of the app.

use std::collections::BTreeMap;
use std::fs;

use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{ElementId, MouseButton, TestAppContext, point, px};
use ml_files::{load_settings, save_language};

use crate::common::{Place, STAYED, Screen, hold, places};
use crate::fake_updates::CURRENT;

const TABS: [&str; 3] = ["settings-general", "settings-shortcuts", "settings-about"];

// The places of the commands in the list.
const PREVIOUS: usize = 0;
const NEXT: usize = 1;
const CLEAR: usize = 6;

fn key(command: usize) -> (&'static str, usize) {
    ("shortcut", command)
}

fn problem(command: usize) -> (&'static str, usize) {
    ("shortcut-problem", command)
}

const WAITING: &str = "按一個鍵…";

impl Screen<'_> {
    fn open_settings(&mut self) {
        self.click("toolbar-settings");
        assert!(self.shows("settings"));
    }

    fn open_shortcuts(&mut self) {
        self.open_settings();
        self.click("settings-shortcuts");
    }

    fn choose_key(&mut self, command: usize, name: &str) {
        self.click(key(command));
        self.assert_label(key(command), WAITING);
        self.press(name);
    }

    fn is_on(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).checked()) == Some(true)
    }
}

#[gpui_kit::test]
fn the_settings_keep_keys_from_the_image(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let mut screen = Screen::start(&place, cx);
    // Also without a folder.
    screen.open_settings();
    screen.click("settings-close");
    assert!(!screen.shows("settings"));

    screen.open(&folder);
    screen.open_settings();
    for tab in TABS {
        assert!(screen.shows(tab), "{tab}");
    }
    screen.log.take_keys();
    for key in ["right", "delete", "u"] {
        screen.press(key);
    }
    assert!(screen.log.take_keys().is_empty());
    screen.assert_label("canvas-picture", "000.bmp");
    assert_eq!(places(&folder, "000.bmp"), STAYED);

    screen.press("escape");
    assert!(!screen.shows("settings"));
    screen.press("right");
    screen.assert_label("canvas-picture", "001.bmp");
    screen.close();
}

#[gpui_kit::test]
fn the_language_changes_at_once(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    screen.open_settings();
    assert!(screen.is_on("language-zh-TW"));
    screen.assert_label("settings-general", "一般");
    screen.assert_label("settings-close", "關閉");
    screen.click("language-en");
    assert!(screen.is_on("language-en"));
    screen.assert_label("settings-general", "General");
    screen.assert_label("settings-close", "Close");
    screen.assert_label("toolbar-settings", "Settings");
    assert!(!screen.shows("language-problem"));
    screen.close();

    let mut screen = Screen::start(&place, cx);
    screen.assert_label("toolbar-settings", "Settings");
    let held = hold(&place.settings_file());
    screen.open_settings();
    screen.click("language-zh-TW");
    screen.assert_label("toolbar-settings", "設定");
    let problem = screen.label("language-problem").unwrap();
    let reason = problem.strip_prefix("語言已經切換，但沒有存起來，下次啟動會變回去：");
    assert!(reason.is_some_and(|reason| !reason.is_empty()), "{problem}");
    let saved = load_settings(&place.settings_file()).unwrap();
    assert_eq!(saved.language.as_deref(), Some("en"));

    drop(held);
    screen.click("language-en");
    assert!(!screen.shows("language-problem"));
    screen.close();
}

#[gpui_kit::test]
fn about_shows_the_version(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    screen.open_settings();
    screen.click("settings-about");
    assert!(screen.is_on("settings-about"));
    screen.assert_label("about-name", "Alweice-ML");
    screen.assert_label("about-version", &format!("版本 {CURRENT}"));
    screen.assert_label("about-license", "授權：MIT");
    screen.click("about-github");
    assert_eq!(
        screen.cx.opened_url().as_deref(),
        Some("https://github.com/always0537/alweice-ml")
    );
    screen.close();
}

#[gpui_kit::test]
fn about_opens_the_licenses_that_were_installed(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    screen.open_settings();
    screen.click("settings-about");
    assert!(!screen.shows("about-licenses"));
    screen.click("settings-close");

    fs::write(place.licenses_file(), "MIT").unwrap();
    screen.open_settings();
    screen.click("settings-about");
    screen.click("about-licenses");
    assert_eq!(screen.cx.opened_path(), Some(place.licenses_file()));
    screen.close();
}

#[gpui_kit::test]
fn shortcuts_are_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    save_language(&place.settings_file(), "zh-TW").unwrap();
    let shortcuts = || load_settings(&place.settings_file()).unwrap().shortcuts;
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);

    screen.open_shortcuts();
    screen.assert_label(key(NEXT), "→");
    assert!(screen.is_disabled("settings-save"));
    screen.choose_key(NEXT, "d");
    screen.assert_label(key(NEXT), "D");
    screen.click("settings-about");
    screen.click("settings-shortcuts");
    screen.assert_label(key(NEXT), "D");
    screen.click("settings-close");
    screen.press("d");
    screen.assert_label("canvas-picture", "000.bmp");

    screen.open_shortcuts();
    screen.assert_label(key(NEXT), "→");
    screen.choose_key(NEXT, "d");
    screen.click("settings-save");
    assert!(!screen.shows("settings"));
    screen.assert_label("toolbar-next", "下一張 (D)");
    screen.press("d");
    screen.assert_label("canvas-picture", "001.bmp");
    screen.close();
    let expected = BTreeMap::from([("next".to_string(), "d".to_string())]);
    assert_eq!(shortcuts(), expected);

    let mut screen = Screen::start(&place, cx);
    screen.press("d");
    screen.assert_label("canvas-picture", "002.bmp");
    screen.open_shortcuts();
    screen.click(("shortcut-reset", NEXT));
    screen.assert_label(key(NEXT), "→");
    assert!(screen.is_disabled(("shortcut-reset", NEXT)));
    // Another command gets the key that this one has by default.
    screen.choose_key(PREVIOUS, "right");
    screen.assert_label(problem(NEXT), "跟「上一張」衝突");
    screen.click("shortcuts-reset");
    screen.assert_label(key(PREVIOUS), "←");
    assert!(!screen.shows(problem(NEXT)));
    assert_eq!(shortcuts(), expected);
    screen.press("enter");
    assert!(!screen.shows("settings"));
    screen.press("left");
    screen.assert_label("canvas-picture", "001.bmp");
    screen.close();
    let settings = load_settings(&place.settings_file()).unwrap();
    assert_eq!(settings.shortcuts, BTreeMap::new());
    assert_eq!(settings.language.as_deref(), Some("zh-TW"));
}

#[gpui_kit::test]
fn refused_keys_say_why(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    screen.open_shortcuts();
    screen.click(key(NEXT));
    for (name, reason) in [
        ("escape", "Esc 固定是「取消」，不能改用"),
        ("enter", "Enter 固定是「確定」，不能改用"),
        ("delete", "Delete 固定是「刪除」，不能改用"),
        ("ctrl-k", "只能用一個鍵，不能加 Ctrl 或 Alt"),
        ("g", "G 固定是「十字準線」，不能改用"),
    ] {
        screen.press(name);
        // A key that is held down must not do anything else either.
        screen.press(name);
        assert!(screen.shows("settings"), "{name}");
        screen.assert_label(key(NEXT), WAITING);
        screen.assert_label(problem(NEXT), reason);
    }
    screen.press("d");
    screen.assert_label(key(NEXT), "D");
    assert!(!screen.shows(problem(NEXT)));
    screen.close();
}

#[gpui_kit::test]
fn waiting_for_a_key_can_be_called_off(cx: &mut TestAppContext) {
    let place = Place::new();
    let mut screen = Screen::start(&place, cx);
    screen.open_shortcuts();
    // Only an active window tells when the focus moves.
    screen.frame(|window, _| window.activate_window());
    screen.cx.run_until_parked();
    type Way = fn(&mut Screen);
    let ways: [(&str, Way); 3] = [
        ("again", |screen| screen.click(key(NEXT))),
        ("another key", |screen| screen.click(key(CLEAR))),
        ("the dialog", |screen| {
            let at = screen.bounds("settings").bottom_left() + point(px(2.0), px(-2.0));
            screen.frame(|window, cx| {
                window.pointer_down(at, MouseButton::Left, cx);
                window.pointer_up(at, MouseButton::Left, cx);
            });
            screen.cx.run_until_parked();
        }),
    ];
    for (name, way) in ways {
        screen.click(key(NEXT));
        screen.press("g");
        way(&mut screen);
        assert_eq!(screen.label(key(NEXT)).as_deref(), Some("→"), "{name}");
        assert!(!screen.shows(problem(NEXT)), "{name}");
        screen.press("d");
        assert_eq!(screen.label(key(NEXT)).as_deref(), Some("→"), "{name}");
    }
    let resets: [(usize, &str, ElementId); 2] = [
        (NEXT, "→", ("shortcut-reset", NEXT).into()),
        (CLEAR, "U", "shortcuts-reset".into()),
    ];
    for (command, default, button) in resets {
        screen.choose_key(command, "d");
        screen.click(key(command));
        screen.click(button);
        screen.assert_label(key(command), default);
        screen.press("d");
        screen.assert_label(key(command), default);
    }
    // Now this closes the dialog.
    screen.press("escape");
    assert!(!screen.shows("settings"));
    screen.close();
}

#[gpui_kit::test]
fn a_failed_save_keeps_the_dialog(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    save_language(&place.settings_file(), "zh-TW").unwrap();
    let mut screen = Screen::start(&place, cx);
    screen.open(&folder);
    screen.open_shortcuts();
    screen.choose_key(NEXT, "d");
    let held = hold(&place.settings_file());
    screen.click("settings-save");
    let problem = screen.label("settings-problem").unwrap();
    let reason = problem.strip_prefix("沒有存起來：");
    assert!(reason.is_some_and(|reason| !reason.is_empty()), "{problem}");
    screen.assert_label(key(NEXT), "D");
    screen.click("settings-close");
    screen.press("d");
    screen.assert_label("canvas-picture", "000.bmp");
    screen.press("right");
    screen.assert_label("canvas-picture", "001.bmp");
    drop(held);
    screen.close();
}
