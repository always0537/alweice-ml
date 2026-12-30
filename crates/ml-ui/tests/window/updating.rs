//! Newer versions of the app.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{MouseButton, TestAppContext};
use ml_files::{load_state, read_elapsed, read_last_index, save_state};
use ml_ui::{Check, Language, Problem};

use crate::common::{MOVED, Place, Screen, hold, lines, own_label, places, text};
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

const DOWNLOADED: &str = "已下載 1.3.0，關掉開著的視窗、等目前的工作做完就會安裝";

impl Screen<'_> {
    /// Other notices can cover the button in the one of the update.
    fn update_from_settings(&mut self) {
        self.open_about();
        self.click("about-update-now");
    }

    /// Stops while the window is covered, before anything is saved. Calls `look` after
    /// each step until then.
    fn wait_for_cover(&mut self, mut look: impl FnMut(&mut Self)) {
        for _ in 0..10_000 {
            if self.shows("updating") {
                return;
            }
            look(self);
            if !self.cx.executor().tick() {
                self.wait(10);
            }
        }
        panic!("the window was never covered");
    }

    /// Lets the update take the next steps: look whether the user is done, cover the
    /// window, save and start.
    fn wait_for_update(&mut self) {
        self.wait(300);
    }
}

/// Sends what `look` finds when the installer starts.
fn on_start<T: Send + 'static>(
    updates: &FakeUpdates,
    look: impl Fn() -> T + Send + Sync + 'static,
) -> Receiver<T> {
    let (sender, found) = channel();
    let sender = Mutex::new(sender);
    updates.on_start(move || {
        sender.lock().unwrap().send(look()).unwrap();
        Ok(())
    });
    found
}

#[gpui_kit::test]
fn everything_is_saved_before_the_installer_starts(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    place.fill_trash(&folder, &["000-old"]);
    let updates = Arc::new(FakeUpdates::default());
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    // It covers the button to restore an image.
    screen.close_notice(NOTICE);
    screen.open(&folder);
    let state_file = place.state_file();
    // Another window of the app opened its folder after this one.
    screen.wait_until(|_| load_state(&state_file).unwrap().last_folder.is_some());
    let mut state = place.state();
    state.last_folder = Some(place.path("other"));
    save_state(&state_file, &state).unwrap();
    let started = on_start(&updates, {
        let folder = folder.clone();
        move || {
            (
                text(folder.join("001.txt")),
                read_last_index(&folder),
                read_elapsed(&folder).unwrap(),
                load_state(&state_file).unwrap().last_folder,
            )
        }
    });
    let at = screen.bounds("canvas").center();
    for _ in 0..3 {
        screen.frame(|window, cx| window.pointer_move(at, None, cx));
        screen.wait(1_000);
    }
    screen.press("right");
    screen.press("x");
    // The restored image comes before the current one.
    screen.click("toolbar-trash");
    screen.click("canvas-restore");

    screen.update_from_settings();
    assert!(started.try_recv().is_err());
    screen.wait_for_update();
    let (label, index, elapsed, last_folder) = started.try_recv().unwrap();
    assert_eq!(label, Some(format!("{}\nedited", own_label(1))));
    assert_eq!(index, 2);
    assert!(elapsed >= 2_000, "{elapsed}");
    assert_eq!(last_folder, Some(folder));
    assert!(screen.is_gone());
}

#[gpui_kit::test]
fn nothing_works_while_everything_is_saved(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 3);
    let updates = Arc::new(FakeUpdates::default());
    let started = on_start(&updates, || ());
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);
    screen.press("delete");
    // The system dialog holds up the update.
    screen.press("ctrl-o");
    screen.click("update-now");
    screen.assert_label(NOTICE, DOWNLOADED);
    let center = screen.bounds("canvas-picture").center();
    screen.frame(|window, cx| window.pointer_down(center, MouseButton::Left, cx));
    let is_focused = |screen: &mut Screen| {
        screen.frame(|window, _| window.find("toolbar-restore").focused()) == Some(true)
    };
    for _ in 0..50 {
        if !is_focused(&mut screen) {
            screen.press("tab");
        }
    }
    assert!(is_focused(&mut screen));
    screen.frame(|window, cx| window.key_down("enter", false, cx));
    let cancels = screen.log.cancels();
    screen.log.take();
    screen.log.take_keys();

    screen.cx.simulate_path_prompt_response(|_| None);
    screen.wait_for_cover(|_| ());
    assert!(screen.log.cancels() > cancels);
    screen.frame(|window, cx| {
        window.key_up("enter", cx);
        window.pointer_up(center, MouseButton::Left, cx);
    });
    for key in ["right", "x", "ctrl-o", "delete"] {
        screen.press_without_waiting(key);
    }
    assert!(!screen.try_to_close());
    assert!(screen.shows("updating"), "the update ended too early");
    assert!(!screen.shows("moving"));
    screen.assert_label("toolbar-position", "1 / 2");
    assert!(screen.log.take_keys().is_empty());
    assert!(screen.log.take().is_empty());
    assert!(!screen.shows(NOTICE));
    assert!(!screen.cx.did_prompt_for_paths());
    screen.wait_for_update();
    assert!(started.try_recv().is_ok());
    assert!(screen.is_gone());
    assert_eq!(places(&folder, "000.bmp"), MOVED);
}

#[gpui_kit::test]
fn an_unsaved_label_stops_the_update(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 2);
    let held = hold(&folder.join("000.txt"));
    let updates = Arc::new(FakeUpdates::default());
    let started = on_start(&updates, || ());
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);
    screen.press("x");

    screen.update_from_settings();
    screen.wait_for_update();
    assert!(started.try_recv().is_err());
    screen.assert_label(NOTICE, "沒有更新：這些檔案沒有存成功：\n000.txt");
    assert!(!screen.shows("updating"));
    assert!(!screen.shows("unsaved"));
    screen.press("right");
    screen.press("x");
    assert_eq!(
        screen.labels()[1],
        lines(&format!("{}\nedited", own_label(1)))
    );

    drop(held);
    screen.update_from_settings();
    screen.wait_for_update();
    assert!(started.try_recv().is_ok());
    assert!(screen.is_gone());
    assert_eq!(updates.downloads(), 2);
    let edited = format!("{}\nedited", own_label(0));
    assert_eq!(text(folder.join("000.txt")), Some(edited));
}

#[gpui_kit::test]
fn an_installer_that_does_not_start(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.labeled_folder("a", 2);
    let updates = Arc::new(FakeUpdates::default());
    updates.on_start(|| Err(Problem::Invalid));
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);
    screen.click("update-now");
    screen.wait_for_update();
    screen.assert_label(NOTICE, "沒有更新：下載的檔案不完整或被改過，沒有安裝");
    assert!(!screen.shows("updating"));
    screen.press("x");
    let edited = format!("{}\nedited", own_label(0));
    assert_eq!(screen.labels()[0], lines(&edited));
    screen.close();
    assert_eq!(text(folder.join("000.txt")), Some(edited));
}

#[gpui_kit::test]
fn other_windows_have_to_close(cx: &mut TestAppContext) {
    let place = Place::new();
    let updates = Arc::new(FakeUpdates::default());
    let started = on_start(&updates, || ());
    let mut screen = Screen::start_with_newer(&updates, &place, cx);

    updates.set_others(true);
    for button in [None, Some("update-others-cancel")] {
        screen.click("update-now");
        let text = "請先關掉其他的 Alweice-ML 視窗，再按「重試」。";
        screen.assert_label("update-others", text);
        screen.click("update-others-retry");
        assert!(screen.shows("update-others"));
        match button {
            Some(button) => screen.click(button),
            None => screen.press("escape"),
        }
        assert!(!screen.shows("update-others"));
        screen.assert_label(NOTICE, FOUND);
    }
    assert_eq!(updates.downloads(), 0);

    screen.click("update-now");
    updates.set_others(false);
    screen.click_without_waiting("update-others-retry");
    assert!(!screen.shows("update-others"));
    screen.assert_label(NOTICE, "正在下載 1.3.0：0%");
    // Another one opens during the download.
    updates.set_others(true);
    screen.wait_for_update();
    assert_eq!(updates.downloads(), 1);
    assert!(screen.shows("update-others"));
    screen.assert_label(NOTICE, DOWNLOADED);
    screen.click("update-cancel");
    assert!(!screen.shows("update-others"));
    screen.assert_label(NOTICE, FOUND);

    updates.set_others(false);
    screen.click_without_waiting("update-now");
    updates.set_others(true);
    screen.wait_for_update();
    assert!(screen.shows("update-others"));
    updates.set_others(false);
    screen.click("update-others-retry");
    screen.wait_for_update();
    assert!(started.try_recv().is_ok());
    assert!(screen.is_gone());
}

#[gpui_kit::test]
fn the_update_waits_for_the_user(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let other = place.known_folder("b", 1);
    let updates = Arc::new(FakeUpdates::default());
    let started = on_start(&updates, || ());
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);

    // Both ways to stop work while it waits.
    screen.click("toolbar-settings");
    screen.click("update-now");
    screen.wait_for_update();
    screen.assert_label(NOTICE, DOWNLOADED);
    assert!(screen.shows("settings"));
    screen.click("update-cancel");
    screen.press("escape");
    screen.wait_for_update();
    screen.assert_label(NOTICE, FOUND);

    // The system dialog, and then the scan.
    screen.press("ctrl-o");
    screen.click("update-now");
    screen.wait_for_update();
    screen.assert_label(NOTICE, DOWNLOADED);
    screen
        .cx
        .simulate_path_prompt_response(|_| Some(vec![other.clone()]));
    let mut was_scanning = false;
    screen.wait_for_cover(|screen| was_scanning |= screen.shows("scan"));
    assert!(was_scanning);
    assert!(started.try_recv().is_err());
    screen.assert_label("toolbar-position", "1 / 1");
    screen.wait_for_update();
    assert!(started.try_recv().is_ok());
    assert!(screen.is_gone());
    assert_eq!(place.state().last_folder, Some(other));
}

#[gpui_kit::test]
fn the_update_waits_for_a_move(cx: &mut TestAppContext) {
    let place = Place::new();
    let folder = place.known_folder("a", 3);
    let updates = Arc::new(FakeUpdates::default());
    let started = on_start(&updates, {
        let folder = folder.clone();
        move || places(&folder, "000.bmp")
    });
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.open(&folder);
    screen.click_without_waiting("update-now");
    screen.press_without_waiting("delete");
    let mut was_moving = false;
    screen.wait_for_cover(|screen| was_moving |= screen.shows("moving"));
    assert!(was_moving);
    assert!(!screen.shows("moving"));
    screen.wait_for_update();
    assert_eq!(started.try_recv(), Ok(MOVED));
    assert!(screen.is_gone());
}

#[gpui_kit::test]
fn closing_while_the_update_waits(cx: &mut TestAppContext) {
    let place = Place::new();
    let updates = Arc::new(FakeUpdates::default());
    let started = on_start(&updates, || ());
    let mut screen = Screen::start_with_newer(&updates, &place, cx);
    screen.click("toolbar-settings");
    screen.click("update-now");
    screen.assert_label(NOTICE, DOWNLOADED);
    assert!(screen.try_to_close());
    screen.wait_for_update();
    assert!(started.try_recv().is_err());
}
