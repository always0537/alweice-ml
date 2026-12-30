//! The dialog with the settings of the app.

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use ml_files::load_settings;

use crate::common::{Place, STAYED, Screen, hold, places};

const TABS: [&str; 2] = ["settings-general", "settings-about"];

impl Screen<'_> {
    fn open_settings(&mut self) {
        self.click("toolbar-settings");
        assert!(self.shows("settings"));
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
    screen.assert_label(
        "about-version",
        &format!("版本 {}", env!("CARGO_PKG_VERSION")),
    );
    screen.assert_label("about-license", "授權：MIT");
    screen.click("about-github");
    assert_eq!(
        screen.cx.opened_url().as_deref(),
        Some("https://github.com/always0537/alweice-ml")
    );
    screen.close();
}
