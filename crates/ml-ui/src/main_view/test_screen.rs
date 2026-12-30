//! The main window for the tests of its parts, which can look inside.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyView, AnyWindowHandle, App, Context, Entity, Keystroke, Render, TestAppContext, Window, div,
    px, size,
};
use image::RgbImage;
use ml_files::{AppState, ImageFile, folder_key, save_state};
use ml_session::{Fit, Mode, ModeId};
use ml_update::{Check, Problem, Release, Version};
use tempfile::TempDir;

use super::{Files, MainView};
use crate::keys::Command;
use crate::mode_view::{Desk, Mark, ModeView, Work};
use crate::tool::Tool;
use crate::updates::{Start, Updates};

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

/// The app is always the newest one.
#[derive(Default)]
pub struct NoUpdates {
    /// How many checks have begun.
    pub checks: AtomicUsize,
}

impl Updates for NoUpdates {
    fn current(&self) -> &Version {
        const { &Version::new(1, 2, 3) }
    }

    fn check(&self) -> Result<Check, Problem> {
        self.checks.fetch_add(1, Ordering::Relaxed);
        Ok(Check::UpToDate)
    }

    fn download(
        &self,
        _: &Release,
        _: &AtomicBool,
        _: &dyn Fn(u64, u64),
    ) -> Result<Start, Problem> {
        panic!("this test does not download anything");
    }

    fn is_alone(&self) -> bool {
        true
    }
}

/// The main window with the folders `a` and `b`, of which `a` is open. Each has the
/// images `0.bmp`, `1.bmp` and `2.bmp`.
pub struct Screen<'a> {
    pub cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    pub view: Entity<MainView>,
    pub updates: Arc<NoUpdates>,
    folder: TempDir,
}

impl<'a> Screen<'a> {
    pub fn start(cx: &'a mut TestAppContext) -> Self {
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
        let updates = Arc::new(NoUpdates::default());
        let made = RefCell::new(None);
        let window = cx.open_window(size(px(1200.0), px(800.0)), |window, cx| {
            let modes: Vec<Arc<dyn ModeView>> = vec![Arc::new(PlainMode)];
            let view = cx.new(|cx| MainView::new(modes, files, updates.clone(), window, cx));
            made.replace(Some(view.clone()));
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        Self {
            cx,
            window: window.into(),
            view: made.into_inner().unwrap(),
            updates,
            folder,
        }
    }

    pub fn root(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap()
    }

    pub fn update(&mut self, act: impl FnOnce(&mut MainView, &mut Window, &mut Context<MainView>)) {
        let view = self.view.clone();
        self.frame(|window, cx| view.update(cx, |view, cx| act(view, window, cx)));
        self.cx.run_until_parked();
    }

    pub fn press(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, id: &'static str) {
        self.frame(|window, cx| window.click(id, cx));
        self.cx.run_until_parked();
    }

    pub fn shows(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    pub fn label(&mut self, id: &'static str) -> String {
        self.frame(|window, _| window.find(id).label().unwrap().to_string())
    }

    pub fn is_disabled(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).disabled()) == Some(true)
    }

    /// The images of a folder and the ones in its `.deleted`.
    pub fn images(&self, name: &str) -> [Vec<String>; 2] {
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
