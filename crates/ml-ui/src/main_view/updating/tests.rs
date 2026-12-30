use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{MouseButton, TestAppContext};

use ml_files::PackEnd;

use super::download::Amount;
use super::*;
use crate::main_view::notice;
use crate::main_view::test_screen::Screen;

/// A test of the whole window cannot stop between the start and the end of this check.
#[gpui_kit::test]
fn asking_waits_for_the_check_that_runs(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.click("toolbar-settings");
    screen.click("settings-about");
    let view = screen.view.clone();
    screen.frame(|window, cx| {
        view.update(cx, |view, cx| view.check_for_updates(false, window, cx));
    });
    assert!(!screen.shows("about-update"));
    screen.frame(|window, cx| window.click("about-check", cx));
    assert_eq!(screen.label("about-update"), "檢查中…");
    assert!(!screen.shows("about-check"));

    screen.cx.run_until_parked();
    assert_eq!(screen.label("about-update"), "目前為最新版本");
    assert_eq!(screen.updates.checks(), 1);
}

impl Screen<'_> {
    /// As if a download was going on, for as long as the test wants.
    fn hold_download(&mut self) -> Arc<AtomicBool> {
        let cancel = Arc::new(AtomicBool::new(false));
        let download = Download::held(cancel.clone());
        let release = Release {
            version: Version::new(1, 3, 0),
        };
        self.update(|view, window, cx| {
            view.set_updating(State::Downloading(release, download), window, cx);
        });
        cancel
    }
}

#[gpui_kit::test]
fn the_progress_is_the_same_everywhere(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.click("toolbar-settings");
    screen.click("settings-about");
    screen.hold_download();
    for (done, total, text) in [
        (0, 400, "正在下載 1.3.0：0%"),
        (183, 400, "正在下載 1.3.0：45%"),
        (400, 400, "正在下載 1.3.0：100%"),
        (3 << 19, 0, "正在下載 1.3.0：1.5 MB"),
    ] {
        screen.update(|view, _, cx| view.set_amount(Amount::new(done, total), cx));
        for id in ["notice-update", "about-update"] {
            assert_eq!(screen.label(id), text, "{id}");
        }
    }
}

#[gpui_kit::test]
fn the_notice_of_a_download_cannot_be_closed(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.hold_download();
    screen.frame(|window, cx| {
        let center = window.find("notice-update").bounds().center();
        window.pointer_down(center, MouseButton::Middle, cx);
        window.pointer_up(center, MouseButton::Middle, cx);
    });
    for _ in 0..4 {
        screen.frame(|_, _| ());
        screen.cx.executor().advance_clock(Duration::from_secs(1));
    }
    assert!(screen.shows("notice-update"));
}

/// A download that waits for the network only looks at this.
#[gpui_kit::test]
fn a_download_is_told_to_stop(cx: &mut TestAppContext) {
    type Way = fn(&mut Screen);
    let ways: [(&str, Way); 3] = [
        ("cancel", |screen| screen.click("update-cancel")),
        ("close", |screen| {
            screen.update(|view, window, cx| assert!(view.may_close(window, cx)));
        }),
        ("quit", |screen| screen.cx.quit()),
    ];
    let mut screen = Screen::start(cx);
    for (name, way) in ways {
        let cancel = screen.hold_download();
        assert!(!cancel.load(Ordering::Relaxed), "{name}");
        way(&mut screen);
        assert!(cancel.load(Ordering::Relaxed), "{name}");
    }
}

const FOUND: &str = "有新版本 1.3.0";
const DOWNLOADED: &str = "已下載 1.3.0，關掉開著的視窗、等目前的工作做完就會安裝";

impl Screen<'_> {
    /// A newer version was found, and its installer can be started.
    fn find_update(&mut self) {
        self.updates.on_start(|| Ok(()));
        let release = Release {
            version: Version::new(1, 3, 0),
        };
        self.update(|view, window, cx| view.set_updating(State::New(release), window, cx));
        assert_eq!(self.label("notice-update"), FOUND);
    }

    /// Downloads it while the system dialog keeps it from being installed.
    fn download_and_wait(&mut self) {
        self.update(|view, _, _| view.system_dialog_open = true);
        self.click("update-now");
        assert_eq!(self.label("notice-update"), DOWNLOADED);
    }

    fn let_it_look(&mut self) {
        self.update(|view, _, _| view.system_dialog_open = false);
        self.wait();
    }

    /// Longer than between two looks, and than the screen needs to be drawn.
    fn wait(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(300));
        self.cx.run_until_parked();
    }

    /// Its notice would cover the one of the update.
    fn finish_packing(&mut self) {
        self.end_packing_with(PackEnd::Done(12));
        self.update(|_, window, cx| notice::clear_pack(window, cx));
        self.wait();
    }

    fn is_gone(&self) -> bool {
        self.cx.windows().is_empty()
    }
}

/// While a zip is being made, for as long as each step needs.
#[gpui_kit::test]
fn packing_is_asked_about(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.find_update();

    // Before the download.
    screen.hold_packing();
    screen.click("update-now");
    let warning = "更新要先取消打包，不會留下沒做完的檔案。";
    assert_eq!(screen.label("update-packing"), warning);
    // It is being asked already.
    screen.click("update-now");
    screen.press("escape");
    assert!(!screen.shows("update-packing"));
    assert!(!screen.is_packing_cancelled());
    assert_eq!(screen.label("notice-update"), FOUND);
    screen.click("update-now");
    screen.click("update-packing-continue");
    assert!(!screen.is_packing_cancelled());
    assert_eq!(screen.updates.downloads(), 0);

    // The packing ends before the answer, so nothing is in the way any more.
    screen.click("update-now");
    screen.update(|view, _, _| view.system_dialog_open = true);
    screen.finish_packing();
    assert!(!screen.shows("update-packing"));
    assert_eq!(screen.updates.downloads(), 1);

    // After the download.
    screen.hold_packing();
    screen.let_it_look();
    assert!(screen.shows("update-packing"));
    screen.click("update-packing-continue");
    assert_eq!(screen.label("notice-update"), FOUND);
    assert!(!screen.is_packing_cancelled());
    screen.finish_packing();

    // The button of the notice also calls off the question.
    screen.download_and_wait();
    screen.hold_packing();
    screen.let_it_look();
    screen.click("update-cancel");
    assert!(!screen.shows("update-packing"));
    assert!(!screen.is_packing_cancelled());
    assert_eq!(screen.label("notice-update"), FOUND);
    screen.click("update-now");
    assert!(screen.shows("update-packing"));
    screen.press("escape");
    screen.finish_packing();

    screen.download_and_wait();
    screen.hold_packing();
    screen.let_it_look();
    screen.click("update-packing-cancel");
    assert!(!screen.shows("update-packing"));
    assert!(screen.is_packing_cancelled());
    screen.wait();
    assert!(!screen.shows("updating"), "the packing has not stopped yet");
    screen.end_packing_with(PackEnd::Cancelled);
    screen.wait();
    assert!(screen.is_gone());
}

#[gpui_kit::test]
fn cancelling_the_packing_comes_before_the_download(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.find_update();
    screen.hold_packing();
    screen.click("update-now");
    screen.click("update-packing-cancel");
    assert!(screen.is_packing_cancelled());
    assert_eq!(screen.updates.downloads(), 0);
    screen.end_packing_with(PackEnd::Cancelled);
    assert_eq!(screen.updates.downloads(), 1);
    screen.wait();
    assert!(screen.is_gone());
}

#[gpui_kit::test]
fn closing_goes_before_updating(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen
        .updates
        .on_start(|| panic!("the update was cancelled"));
    screen.update(|view, window, cx| {
        let version = Version::new(1, 3, 0);
        view.set_updating(State::New(Release { version }), window, cx);
    });
    let may_close = |screen: &mut Screen| {
        screen.update(|view, window, cx| assert!(!view.may_close(window, cx)));
    };
    screen.hold_packing();
    // One question replaces the other.
    screen.click("update-now");
    may_close(&mut screen);
    assert!(!screen.shows("update-packing"));
    assert!(screen.shows("pack-close"));
    screen.click("update-now");
    assert!(!screen.shows("update-packing"));
    screen.press("escape");

    screen.click("update-now");
    screen.click("update-packing-cancel");
    may_close(&mut screen);
    assert!(!screen.shows("pack-close"));
    screen.end_packing_with(PackEnd::Cancelled);
    assert!(screen.is_gone());
    assert_eq!(screen.updates.downloads(), 0);
}
