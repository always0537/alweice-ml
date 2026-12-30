use std::cell::RefCell;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use super::*;
use crate::main_view::test_screen::Screen;

impl Screen<'_> {
    /// As if `a` was being packed, for as long as the test wants.
    pub fn hold_packing(&mut self) {
        let (root, to) = (self.root("a"), self.root("a.zip"));
        self.update(|view, _, cx| {
            view.packing = Some(Packing::new(root, to));
            view.set_progress((5, 12), cx);
        });
    }

    fn end_packing(&mut self) {
        self.end_packing_with(PackEnd::Done(12));
    }

    pub fn end_packing_with(&mut self, end: PackEnd) {
        self.update(|view, window, cx| view.end_packing(end, window, cx));
    }

    /// Whether the packing was told to stop.
    pub fn is_packing_cancelled(&mut self) -> bool {
        let view = self.view.clone();
        view.read_with(self.cx, |view, _| {
            view.packing.as_ref().is_some_and(Packing::is_cancelled)
        })
    }
}

const NOT_NOW: &str = "打包中不能刪除或還原圖片";

#[gpui_kit::test]
fn no_files_move_while_packing(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    // Packing cannot start during a move.
    screen.frame(|window, cx| window.press("delete", cx));
    assert!(screen.shows("moving"));
    screen.frame(|window, cx| window.click("toolbar-pack", cx));
    screen.cx.run_until_parked();
    assert!(!screen.cx.did_prompt_for_new_path());
    let images = screen.images("a");
    assert_eq!(images, [vec!["0.bmp"], vec!["1.bmp", "2.bmp"]]);

    screen.hold_packing();
    for key in ["delete", "backspace"] {
        screen.press(key);
    }
    for id in ["toolbar-delete", "toolbar-restore"] {
        assert!(screen.is_disabled(id), "{id}");
        assert_eq!(screen.label(id), NOT_NOW);
        screen.click(id);
    }
    assert!(!screen.shows("delete-image"));
    screen.update(|view, window, cx| view.restore_last(window, cx));
    screen.click("toolbar-trash");
    assert_eq!(screen.label("canvas-picture"), "0.bmp");
    assert!(screen.is_disabled("canvas-restore"));
    let reason = screen.frame(|window, _| {
        let button = window.find("canvas-restore");
        button.description().map(ToString::to_string)
    });
    assert_eq!(reason.as_deref(), Some(NOT_NOW));
    screen.click("canvas-restore");
    screen.update(|view, window, cx| view.restore_current(window, cx));
    screen.click("toolbar-trash");
    assert_eq!(screen.label("canvas-picture"), "1.bmp");
    assert_eq!(screen.images("a"), images);

    screen.end_packing();
    // The notice is above the button to restore a shown image.
    screen.update(|_, window, cx| notice::clear_pack(window, cx));
    for (id, text) in [
        ("toolbar-delete", "刪除目前圖片 (Delete)"),
        ("toolbar-restore", "還原上一次刪除"),
    ] {
        assert!(!screen.is_disabled(id), "{id}");
        assert_eq!(screen.label(id), text);
    }
    screen.press("delete");
    screen.click("toolbar-restore");
    screen.click("toolbar-trash");
    screen.click("canvas-restore");
    assert_eq!(
        screen.images("a"),
        [vec![], vec!["0.bmp", "1.bmp", "2.bmp"]]
    );
}

#[gpui_kit::test]
fn another_folder_does_not_stop_the_packing(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.hold_packing();
    let images = screen.images("b");
    let other = screen.root("b");
    screen.update(|view, window, cx| view.open_folder(other.clone(), window, cx));
    screen.update(|view, _, _| assert_eq!(view.root(), Some(other.as_path())));
    assert_eq!(screen.label("canvas-picture"), "0.bmp");

    assert_eq!(screen.label("pack-progress"), "打包中 5 / 12");
    assert!(!screen.shows("toolbar-pack"));
    assert!(screen.is_disabled("toolbar-delete"));
    screen.press("delete");
    assert_eq!(screen.images("b"), images);

    screen.end_packing();
    assert_eq!(screen.label("notice-pack"), "已打包 12 個檔案");
    assert!(!screen.shows("pack-progress"));
    assert!(screen.shows("toolbar-pack"));
    screen.press("delete");
    assert_ne!(screen.images("b"), images);
}

/// Opening a folder can ask for its mode at any time.
#[gpui_kit::test]
fn only_the_question_about_closing_goes_away(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    let unknown = screen.root("c");
    fs::create_dir(&unknown).unwrap();
    fs::copy(screen.root("a").join("0.bmp"), unknown.join("0.bmp")).unwrap();
    screen.hold_packing();
    screen.update(|view, window, cx| {
        assert!(!view.may_close(window, cx));
        view.open_folder(unknown, window, cx);
    });
    assert!(screen.shows("pack-close"));
    assert!(screen.shows("mode-picker"));

    screen.end_packing();
    assert!(!screen.shows("pack-close"));
    assert!(screen.shows("mode-picker"));
}

#[gpui_kit::test]
fn quitting_cancels_the_packing(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    screen.hold_packing();
    let packing = |view: &MainView| view.packing.as_ref().map(|packing| packing.cancel.clone());
    let cancel = screen.view.read_with(screen.cx, |view, _| packing(view));
    screen.cx.quit();
    assert!(cancel.unwrap().load(Ordering::Relaxed));
}

#[gpui_kit::test]
fn the_progress_arrives(cx: &mut TestAppContext) {
    let mut screen = Screen::start(cx);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let _watcher = screen.cx.update(|cx| {
        let seen = seen.clone();
        cx.observe(&screen.view, move |view, cx| {
            let step = view.read(cx).packing.as_ref().map(|it| &it.step);
            seen.borrow_mut().extend(step.map(progress_text));
        })
    });
    let (root, to) = (screen.root("a"), screen.root("a.zip"));
    screen.update(|view, window, cx| view.start_packing(root, to, window, cx));

    let mut seen = seen.take();
    seen.dedup();
    assert_eq!(seen[..2], ["正在存檔…", "打包中…"]);
    assert_eq!(seen.last().unwrap(), "打包中 3 / 3");
}

#[test]
fn the_progress_is_a_text() {
    for (step, expected) in [
        (Step::Saving, "正在存檔…"),
        (Step::Packing(None), "打包中…"),
        (Step::Packing(Some((0, 12))), "打包中 0 / 12"),
        (Step::Packing(Some((5, 12))), "打包中 5 / 12"),
    ] {
        assert_eq!(progress_text(&step), expected);
    }
}

#[test]
fn a_name_without_the_extension_gets_it() {
    for (chosen, expected) in [
        ("a.zip", "a.zip"),
        ("a.ZIP", "a.ZIP"),
        ("a", "a.zip"),
        ("2026.12", "2026.12.zip"),
        ("a.zip.bak", "a.zip.bak.zip"),
        ("車輛", "車輛.zip"),
    ] {
        let folder = Path::new(r"D:\My.zip files");
        assert_eq!(
            with_extension(&folder.join(chosen)),
            folder.join(expected),
            "{chosen}"
        );
    }
}

#[test]
fn the_zip_is_named_after_the_folder() {
    for (root, expected) in [
        (r"D:\Data\plates", "plates.zip"),
        (r"D:\Data\2026.12", "2026.12.zip"),
        (r"D:\", "package.zip"),
    ] {
        assert_eq!(suggested_name(Path::new(root)), expected, "{root}");
    }
}

#[test]
fn only_files_for_the_zip_stop_the_packing() {
    let root = Path::new(r"D:\Data\Plates");
    for (file, expected) in [
        (r"D:\Data\Plates\001.txt", true),
        (r"d:\data\plates\cam1\001.txt", true),
        (r"D:\Data\Plates\cam1\.labeler.conf", true),
        (r"D:\Data\Plates\.labeler.conf", false),
        (r"d:\data\plates\.Labeler.conf", false),
        (r"D:\Data\Plates 2\001.txt", false),
        (r"D:\Data\001.txt", false),
    ] {
        let unsaved = unsaved_in(vec![file.into()], root);
        assert_eq!(!unsaved.is_empty(), expected, "{file}");
    }
}
