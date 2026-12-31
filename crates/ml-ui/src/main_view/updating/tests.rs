use gpui_kit::TestAppContext;

use ml_files::PackEnd;

use super::download::Amount;
use super::*;
use crate::main_view::notice;
use crate::main_view::test_screen::Screen;

#[test]
fn the_progress_is_a_text() {
    for (done, total, text) in [
        (0, 400, "0%"),
        (183, 400, "45%"),
        (400, 400, "100%"),
        (3 << 19, 0, "1.5 MB"),
    ] {
        assert_eq!(Amount::new(done, total).text(), text);
    }
}

const FOUND: &str = "有新版本 1.3.0";
const DOWNLOADED: &str = "已下載 1.3.0，關掉開著的視窗、等目前的工作做完就會安裝";

impl Screen<'_> {
    fn find_update(&mut self) {
        self.updates.on_start(|| Ok(()));
        let release = Release {
            version: Version::new(1, 3, 0),
        };
        self.update(|view, window, cx| view.set_updating(State::New(release), window, cx));
        assert_eq!(self.label("notice-update"), FOUND);
    }

    fn download_and_wait(&mut self) {
        self.update(|view, _, _| view.system_dialog_open = true);
        self.click("update-now");
        assert_eq!(self.label("notice-update"), DOWNLOADED);
    }

    fn let_it_look(&mut self) {
        self.update(|view, _, _| view.system_dialog_open = false);
        self.wait();
    }

    fn wait(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(300));
        self.cx.run_until_parked();
    }

    fn finish_packing(&mut self) {
        self.end_packing_with(PackEnd::Done(12));
        self.update(|_, window, cx| notice::clear_pack(window, cx));
        self.wait();
    }

    fn is_gone(&self) -> bool {
        self.cx.windows().is_empty()
    }
}

#[gpui_kit::test]
fn packing_is_asked_about(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.find_update();

    screen.hold_packing();
    screen.click("update-now");
    let warning = "更新要先取消打包，不會留下沒做完的檔案。";
    assert_eq!(screen.label("update-packing"), warning);
    screen.click("update-now");
    screen.press("escape");
    assert!(!screen.shows("update-packing"));
    assert!(!screen.is_packing_cancelled());
    assert_eq!(screen.label("notice-update"), FOUND);
    screen.click("update-now");
    screen.click("update-packing-continue");
    assert!(!screen.is_packing_cancelled());
    assert_eq!(screen.updates.downloads(), 0);

    screen.click("update-now");
    screen.update(|view, _, _| view.system_dialog_open = true);
    screen.finish_packing();
    assert!(!screen.shows("update-packing"));
    assert_eq!(screen.updates.downloads(), 1);

    screen.hold_packing();
    screen.let_it_look();
    assert!(screen.shows("update-packing"));
    screen.click("update-packing-continue");
    assert_eq!(screen.label("notice-update"), FOUND);
    assert!(!screen.is_packing_cancelled());
    screen.finish_packing();

    screen.download_and_wait();
    screen.hold_packing();
    screen.let_it_look();
    screen.click("update-cancel");
    assert!(!screen.shows("update-packing"));
    assert!(!screen.is_packing_cancelled());
    assert_eq!(screen.label("notice-update"), FOUND);
    screen.click("update-now");
    assert!(screen.shows("update-packing"));
    screen.click("update-packing-cancel");
    assert!(screen.is_packing_cancelled());
    assert_eq!(screen.updates.downloads(), 2);
    screen.update(|view, _, _| view.system_dialog_open = true);
    screen.end_packing_with(PackEnd::Cancelled);
    assert_eq!(screen.updates.downloads(), 3);
    assert_eq!(screen.label("notice-update"), DOWNLOADED);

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
fn closing_goes_before_updating(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen
        .updates
        .on_start(|| panic!("the update was cancelled"));
    screen.update(|view, window, cx| {
        let version = Version::new(1, 3, 0);
        view.set_updating(State::New(Release { version }), window, cx);
    });
    screen.download_and_wait();
    screen.update(|view, window, cx| assert!(view.may_close(window, cx)));
    screen.let_it_look();
    assert_eq!(screen.label("notice-update"), FOUND);

    let may_close = |screen: &mut Screen| {
        screen.update(|view, window, cx| assert!(!view.may_close(window, cx)));
    };
    screen.hold_packing();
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
    assert_eq!(screen.updates.downloads(), 1);
}
