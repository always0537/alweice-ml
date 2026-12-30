//! Newer versions of the app.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::TestAppContext;
use ml_ui::{Check, Language, Problem};

use crate::common::{Place, Screen};
use crate::fake_updates::{FakeUpdates, newer};

const NOTICE: &str = "notice-update";
const ABOUT: &str = "about-update";
const FOUND: &str = "有新版本 1.3.0";

impl Screen<'_> {
    fn wait(&mut self, milliseconds: u64) {
        let time = Duration::from_millis(milliseconds);
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }

    fn open_about(&mut self) {
        self.click("toolbar-settings");
        self.click("settings-about");
        assert!(self.shows("about-version"));
    }
}

#[gpui_kit::test]
fn looks_once_after_the_start(cx: &mut TestAppContext) {
    let place = Place::new();
    let quiet = [
        Ok(Check::UpToDate),
        Err(Problem::NoKey),
        Err(Problem::Offline("no route".to_string())),
        Err(Problem::NotFound),
        Err(Problem::Invalid),
        Err(Problem::NoSpace),
        Err(Problem::Io("no access".to_string())),
        Err(Problem::Cancelled),
    ];
    for answer in quiet {
        let updates = Arc::new(FakeUpdates::with_answer(answer.clone()));
        let mut screen = Screen::start_with(updates.clone(), &place, cx);
        screen.wait(6_000);
        assert_eq!(updates.checks(), 1, "{answer:?}");
        assert!(!screen.shows(NOTICE), "{answer:?}");
        assert!(!screen.shows("settings-badge"), "{answer:?}");
        screen.assert_label("toolbar-settings", "設定");
        screen.open_about();
        assert!(!screen.shows(ABOUT), "{answer:?}");
        assert!(screen.shows("about-check"), "{answer:?}");
        screen.close();
    }

    let updates = Arc::new(FakeUpdates::with_answer(Ok(newer())));
    let mut screen = Screen::start_with(updates.clone(), &place, cx);
    screen.wait(4_900);
    assert_eq!(updates.checks(), 0);
    screen.wait(200);
    assert_eq!(updates.checks(), 1);
    screen.assert_label(NOTICE, FOUND);
    screen.set_language(Language::English);
    screen.assert_label(NOTICE, "Version 1.3.0 is available");
    screen.set_language(Language::Chinese);

    screen.close_notice(NOTICE);
    screen.set_language(Language::English);
    screen.set_language(Language::Chinese);
    screen.wait(60_000);
    assert!(!screen.shows(NOTICE));
    assert_eq!(updates.checks(), 1);
    assert!(screen.shows("settings-badge"));
    screen.assert_label("toolbar-settings", "設定（有新版本 1.3.0）");
    screen.open_about();
    screen.assert_label(ABOUT, FOUND);
    screen.close();
}

#[gpui_kit::test]
fn about_tells_the_result_of_a_check(cx: &mut TestAppContext) {
    let place = Place::new();
    let updates = Arc::new(FakeUpdates::default());
    let mut screen = Screen::start_with(updates.clone(), &place, cx);
    screen.open_about();
    for (answer, text) in [
        (Ok(Check::UpToDate), "目前為最新版本"),
        (
            Err(Problem::Offline("no route".to_string())),
            "無法檢查更新：連不上更新的網站：no route",
        ),
    ] {
        updates.set_answer(answer);
        screen.click_without_waiting("about-check");
        screen.assert_label(ABOUT, "檢查中…");
        assert!(!screen.shows("about-check"));
        screen.cx.run_until_parked();
        screen.assert_label(ABOUT, text);
        assert!(!screen.shows(NOTICE));
    }
    // The user was faster than the check after the start.
    screen.wait(10_000);
    assert_eq!(updates.checks(), 2);

    updates.set_answer(Ok(newer()));
    screen.click("about-check");
    screen.assert_label(ABOUT, FOUND);
    assert!(!screen.shows("about-check"));
    screen.assert_label(NOTICE, FOUND);
    screen.close();
}
