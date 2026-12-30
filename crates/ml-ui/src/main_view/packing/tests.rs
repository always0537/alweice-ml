use std::cell::RefCell;

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyView, AnyWindowHandle, App, Entity, Keystroke, Render, TestAppContext, px, size,
};
use image::RgbImage;
use ml_files::{AppState, ImageFile, save_state};
use ml_session::{Fit, Mode, ModeId};
use tempfile::TempDir;

use super::*;
use crate::keys::Command;
use crate::main_view::Files;
use crate::mode_view::{Desk, Mark, ModeView, Work};
use crate::tool::Tool;

const MODE: ModeId = "plain";

/// Does nothing: these tests are about the main window.
struct PlainMode;

impl Mode for PlainMode {
    fn id(&self) -> ModeId {
        MODE
    }

    fn name(&self) -> &str {
        "Plain"
    }

    fn description(&self) -> &str {
        "a mode for tests"
    }

    fn fit(&self, _: &dyn Fn(&str) -> Option<String>) -> Fit {
        Fit::Fits("fits every folder".to_string())
    }

    fn label_fits(&self, _: &str) -> bool {
        true
    }
}

impl ModeView for PlainMode {
    fn commands(&self) -> &'static [Command] {
        &Command::ALL
    }

    fn fixed_keys(&self) -> &'static [&'static str] {
        &[]
    }

    fn start(&self, _: Desk, _: &mut Window, cx: &mut App) -> Rc<dyn Work> {
        Rc::new(PlainWork(cx.new(|_| NoPanel).into()))
    }
}

struct NoPanel;

impl Render for NoPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct PlainWork(AnyView);

impl Work for PlainWork {
    fn show(&self, _: usize, _: &mut Window, _: &mut App) {}

    fn see(&self, _: &[usize], _: &mut App) {}

    fn removed(&self, _: usize, _: &mut App) {}

    fn returned(&self, _: usize, _: &mut App) {}

    fn added(&self, _: Arc<[ImageFile]>, _: &mut App) {}

    fn right_panel(&self) -> AnyView {
        self.0.clone()
    }

    fn toolbar(&self) -> Option<AnyView> {
        None
    }

    fn tool(&self) -> Option<Rc<dyn Tool>> {
        None
    }

    fn mark(&self, _: usize, _: &App) -> Mark {
        Mark::default()
    }

    fn key(&self, _: &Keystroke, _: &mut Window, _: &mut App) -> bool {
        false
    }
}

/// The main window with the folders `a` and `b`, of which `a` is open. Each has the
/// images `0.bmp`, `1.bmp` and `2.bmp`.
struct Screen<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    view: Entity<MainView>,
    folder: TempDir,
}

impl<'a> Screen<'a> {
    fn start(cx: &'a mut TestAppContext) -> Self {
        let folder = TempDir::new().unwrap();
        let roots = ["a", "b"].map(|name| folder.path().join(name));
        for root in &roots {
            fs::create_dir(root).unwrap();
            for index in 0..3 {
                let file = root.join(format!("{index}.bmp"));
                RgbImage::new(40, 20).save(file).unwrap();
            }
        }
        let files = Files {
            state: folder.path().join("state.json"),
            settings: folder.path().join("settings.json"),
        };
        let state = AppState {
            last_folder: Some(roots[0].clone()),
            modes: roots
                .iter()
                .map(|root| (folder_key(root), MODE.to_string()))
                .collect(),
        };
        save_state(&files.state, &state).unwrap();

        // The thread that writes files wakes the window.
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let made = RefCell::new(None);
        let window = cx.open_window(size(px(1200.0), px(800.0)), |window, cx| {
            let view = cx.new(|cx| MainView::new(vec![Arc::new(PlainMode)], files, window, cx));
            made.replace(Some(view.clone()));
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        Self {
            cx,
            window: window.into(),
            view: made.into_inner().unwrap(),
            folder,
        }
    }

    fn root(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap()
    }

    fn update(&mut self, act: impl FnOnce(&mut MainView, &mut Window, &mut Context<MainView>)) {
        let view = self.view.clone();
        self.frame(|window, cx| view.update(cx, |view, cx| act(view, window, cx)));
        self.cx.run_until_parked();
    }

    fn press(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
        self.cx.run_until_parked();
    }

    fn click(&mut self, id: &'static str) {
        self.frame(|window, cx| window.click(id, cx));
        self.cx.run_until_parked();
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    fn label(&mut self, id: &'static str) -> String {
        self.frame(|window, _| window.find(id).label().unwrap().to_string())
    }

    fn is_disabled(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).disabled()) == Some(true)
    }

    /// As if `a` was being packed, for as long as the test wants.
    fn hold_packing(&mut self) {
        let (root, to) = (self.root("a"), self.root("a.zip"));
        self.update(|view, _, cx| {
            view.packing = Some(Packing::new(root, to));
            view.set_progress((5, 12), cx);
        });
    }

    fn end_packing(&mut self) {
        self.update(|view, window, cx| view.end_packing(PackEnd::Done(12), window, cx));
    }

    /// The images of a folder and the ones in its `.deleted`.
    fn images(&self, name: &str) -> [Vec<String>; 2] {
        let root = self.root(name);
        [root.join(".deleted"), root].map(|folder| {
            let files = fs::read_dir(folder).into_iter().flatten();
            let mut names: Vec<_> = files
                .map(|file| file.unwrap().file_name().into_string().unwrap())
                .filter(|name| name.ends_with(".bmp"))
                .collect();
            names.sort();
            names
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
