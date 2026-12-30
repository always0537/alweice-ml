//! Newer versions of the app.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::TestAppContext;
use ml_ui::{Check, Language, Problem};

use crate::common::{Place, Screen, lines, own_label, text};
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

impl<'a> Screen<'a> {
    /// The app has found a newer version.
    fn start_with_newer(
        updates: &Arc<FakeUpdates>,
        place: &Place,
        cx: &'a mut TestAppContext,
    ) -> Self {
        updates.set_answer(Ok(newer()));
        let mut screen = Self::start_with(updates.clone(), place, cx);
        screen.wait(6_000);
        screen.assert_label(NOTICE, FOUND);
        screen
    }
}

#[gpui_kit::test]
fn labeling_goes_on_during_the_download(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let updates = Arc::new(FakeUpdates::default());
    updates.on_download(|progress| {
        progress(1, 2);
        Err(Problem::NoSpace)
    });
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);

    screen.click_without_waiting("update-now");
    screen.assert_label(NOTICE, "正在下載 1.3.0：0%");
    assert!(screen.shows("settings-badge"));
    screen.press_without_waiting("x");
    screen.press_without_waiting("right");
    screen.assert_label("toolbar-position", "2 / 3");
    let edited = format!("{}\nedited", own_label(0));
    assert_eq!(screen.labels()[0], lines(&edited));
    assert_eq!(updates.downloads(), 0, "the download ended too early");

    screen.cx.run_until_parked();
    screen.assert_label(NOTICE, "沒有更新：磁碟空間不夠");
    screen.close();
    assert_eq!(text(folder.join("000.txt")), Some(edited));
}

#[gpui_kit::test]
fn a_download_can_be_cancelled(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 2);
    let updates = Arc::new(FakeUpdates::default());
    updates.on_download(|_| Err(Problem::Offline("no route".to_string())));
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);

    screen.click_without_waiting("update-now");
    screen.click_without_waiting("update-cancel");
    screen.assert_label(NOTICE, FOUND);
    screen.cx.run_until_parked();
    screen.assert_label(NOTICE, FOUND);

    for downloads in [1, 2] {
        screen.click("update-now");
        assert_eq!(updates.downloads(), downloads);
        screen.assert_label(NOTICE, "沒有更新：下載中斷：no route");
        assert!(screen.shows("settings-badge"));
    }
    screen.press("right");
    screen.assert_label("toolbar-position", "2 / 2");

    screen.click_without_waiting("update-now");
    screen.close();
    assert_eq!(updates.downloads(), 2);
}

#[gpui_kit::test]
fn the_settings_can_update_too(cx: &mut TestAppContext) {
    let place = Place::new();
    let updates = Arc::new(FakeUpdates::default());
    updates.on_download(|_| Err(Problem::NotFound));
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open_about();
    screen.click_without_waiting("about-update-now");
    assert!(!screen.shows("settings"));
    screen.click_without_waiting("toolbar-settings");
    screen.click_without_waiting("settings-about");
    screen.assert_label(ABOUT, "正在下載 1.3.0：0%");
    screen.click_without_waiting("about-update-cancel");
    screen.assert_label(ABOUT, FOUND);

    // Another command has this key, so the change cannot be saved either.
    screen.click("settings-shortcuts");
    screen.click(("shortcut", 1_usize));
    screen.press("left");
    assert!(screen.is_disabled("settings-save"));
    screen.click("settings-about");
    assert!(screen.is_disabled("about-update-now"));
    screen.assert_label("about-update-keys", "快捷鍵的改動還沒儲存");
    screen.click("settings-shortcuts");
    screen.click("shortcuts-reset");
    screen.click("settings-about");
    assert!(!screen.shows("about-update-keys"));
    screen.click("about-update-now");
    assert!(!screen.shows("settings"));
    screen.open_about();
    screen.assert_label(ABOUT, "沒有更新：找不到這個版本的安裝檔");
    screen.assert_label("about-update-now", "重試");
    screen.close();
}
