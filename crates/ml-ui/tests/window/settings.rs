use std::collections::BTreeMap;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::{load_settings, save_language};

use crate::common::{Place, Screen, hold};

const PREVIOUS: usize = 0;
const NEXT: usize = 1;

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
