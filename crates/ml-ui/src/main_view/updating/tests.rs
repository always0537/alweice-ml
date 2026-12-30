use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{MouseButton, TestAppContext};

use super::download::Amount;
use super::*;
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
    assert_eq!(screen.updates.checks.load(Ordering::Relaxed), 1);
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
