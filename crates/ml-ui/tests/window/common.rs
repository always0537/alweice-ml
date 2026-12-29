use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, ElementId, Pixels, TestAppContext, TestSupportExt,
    VisualTestContext, Window, div, px, size,
};
use image::{ImageFormat, Rgb, RgbImage};
use ml_files::{AppState, folder_key, load_state, save_state};
use ml_session::{Fit, Mode, ModeId};
use ml_ui::{MainView, ModeView};
use tempfile::TempDir;

pub const NEEDS_FILE: ModeId = "needs-file";
pub const ALWAYS: ModeId = "always";
/// The file a folder needs for the first mode.
pub const MODE_FILE: &str = "mode.txt";

struct FakeMode {
    id: ModeId,
    name: &'static str,
    needs: Option<&'static str>,
}

impl Mode for FakeMode {
    fn id(&self) -> ModeId {
        self.id
    }

    fn name(&self) -> &str {
        self.name
    }

    fn description(&self) -> &str {
        "a mode for tests"
    }

    fn fit(&self, root_file: &dyn Fn(&str) -> Option<String>) -> Fit {
        match self.needs {
            None => Fit::Fits("fits every folder".to_string()),
            Some(file) if root_file(file).is_some() => Fit::Fits(format!("has {file}")),
            Some(file) => Fit::Missing(format!("no {file}")),
        }
    }

    /// The labels of a fake mode start with its id.
    fn label_fits(&self, text: &str) -> bool {
        text.starts_with(self.id)
    }
}

impl ModeView for FakeMode {
    fn right_panel(&self, _: &mut Window, _: &mut App) -> AnyElement {
        div()
            .id("fake-panel")
            .aria_label(self.id)
            .child(self.id)
            .test_support()
            .into_any_element()
    }
}

/// The first mode needs `MODE_FILE`; the second fits every folder.
fn modes() -> Vec<Arc<dyn ModeView>> {
    vec![
        Arc::new(FakeMode {
            id: NEEDS_FILE,
            name: "Needs a file",
            needs: Some(MODE_FILE),
        }),
        Arc::new(FakeMode {
            id: ALWAYS,
            name: "Always",
            needs: None,
        }),
    ]
}

/// A temporary folder with room for a state file and folders of images.
pub struct Place {
    folder: TempDir,
}

impl Place {
    pub fn new() -> Self {
        Self {
            folder: TempDir::new().unwrap(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub fn state_file(&self) -> PathBuf {
        self.path("state.json")
    }

    pub fn state(&self) -> AppState {
        load_state(&self.state_file()).unwrap()
    }

    /// Images of 40 × 20, named `000.bmp`, `001.bmp` and so on.
    pub fn image_folder(&self, name: &str, count: usize) -> PathBuf {
        let root = self.path(name);
        fs::create_dir(&root).unwrap();
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::from_pixel(40, 20, Rgb([200, 100, 50]))
            .write_to(&mut bytes, ImageFormat::Bmp)
            .unwrap();
        for index in 0..count {
            fs::write(root.join(format!("{index:03}.bmp")), bytes.get_ref()).unwrap();
        }
        root
    }

    /// A folder that opens without asking for the mode.
    pub fn known_folder(&self, name: &str, count: usize) -> PathBuf {
        let root = self.image_folder(name, count);
        self.remember_mode(&root, ALWAYS);
        root
    }

    pub fn remember_mode(&self, root: &Path, mode: ModeId) {
        let mut state = self.state();
        state.modes.insert(folder_key(root), mode.to_string());
        save_state(&self.state_file(), &state).unwrap();
    }
}

pub struct Screen<'a> {
    pub cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
}

impl<'a> Screen<'a> {
    pub fn start(place: &Place, cx: &'a mut TestAppContext) -> Self {
        let screen = Self::start_without_waiting(place, cx);
        screen.cx.run_until_parked();
        screen
    }

    pub fn start_without_waiting(place: &Place, cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let state_file = place.state_file();
        let window = cx.open_window(size(px(1200.0), px(800.0)), |window, cx| {
            let view = cx.new(|cx| MainView::new(modes(), state_file, window, cx));
            Root::new(view, window, cx)
        });
        Self {
            cx,
            window: window.into(),
        }
    }

    pub fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap()
    }

    pub fn press(&mut self, key: &str) {
        self.press_without_waiting(key);
        self.cx.run_until_parked();
    }

    pub fn press_without_waiting(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.click_without_waiting(id);
        self.cx.run_until_parked();
    }

    pub fn click_without_waiting(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.click(id, cx));
    }

    /// Chooses the folder in the system dialog, without waiting for the scan.
    pub fn choose(&mut self, folder: &Path) {
        self.press("ctrl-o");
        let folder = folder.to_path_buf();
        self.cx
            .simulate_path_prompt_response(|_| Some(vec![folder]));
        while !self.shows("scan") {
            assert!(self.cx.executor().tick(), "the scan did not start");
        }
    }

    pub fn open(&mut self, folder: &Path) {
        self.choose(folder);
        self.cx.run_until_parked();
    }

    pub fn shows(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    pub fn label(&mut self, id: impl Into<ElementId>) -> Option<String> {
        self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()))
    }

    #[track_caller]
    pub fn assert_label(&mut self, id: impl Into<ElementId>, expected: &str) {
        assert_eq!(self.label(id).as_deref(), Some(expected));
    }

    pub fn bounds(&mut self, id: impl Into<ElementId>) -> Bounds<Pixels> {
        self.frame(|window, _| window.find(id).bounds())
    }

    /// Lets closed notices and dialogs disappear.
    pub fn let_animations_end(&mut self) {
        for _ in 0..4 {
            self.frame(|_, _| ());
            self.cx.executor().advance_clock(Duration::from_secs(1));
            self.cx.run_until_parked();
        }
    }

    /// The way the user closes it. Everything is written after that.
    pub fn close(self) {
        let mut window = VisualTestContext::from_window(self.window, self.cx);
        assert!(window.simulate_close(), "the window refused to close");
    }
}
