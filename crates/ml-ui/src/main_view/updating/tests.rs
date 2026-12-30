use std::sync::atomic::Ordering;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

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
