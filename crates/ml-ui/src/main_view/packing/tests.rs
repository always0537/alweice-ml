use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use super::*;
use crate::main_view::test_screen::Screen;

impl Screen<'_> {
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
