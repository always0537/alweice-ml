use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestEventExt, TestQueryExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, ElementId, MouseButton, TestAppContext, VisualTestContext, Window, px,
    size,
};
use image::{Rgb, RgbImage};
use ml_ui::{Check, Files, Problem, Release, Start, Updates, Version};
use serde_json::Value;
use tempfile::TempDir;

pub const PLATES: (&str, &str) = ("plate.names", "single text GENDER Male Female");
pub const CHARACTERS: (&str, &str) = ("class.name", "car\nA\n");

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

    pub fn state_file(&self) -> PathBuf {
        self.folder.path().join("state.json")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.folder.path().join("settings.json")
    }

    fn files(&self) -> Files {
        Files {
            state: self.state_file(),
            settings: self.settings_file(),
            licenses: self.folder.path().join("licenses.txt"),
        }
    }

    /// The mode ids in the state file.
    pub fn saved_modes(&self) -> Vec<String> {
        let text = fs::read_to_string(self.state_file()).unwrap();
        let state: Value = serde_json::from_str(&text).unwrap();
        let modes = state["modes"].as_object().unwrap();
        modes
            .values()
            .map(|id| id.as_str().unwrap().to_string())
            .collect()
    }

    /// A folder with the images `0.bmp` and `1.bmp`, and the given files.
    pub fn image_folder(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = self.folder.path().join(name);
        fs::create_dir(&root).unwrap();
        for image in ["0.bmp", "1.bmp"] {
            RgbImage::from_pixel(40, 20, Rgb([200, 100, 50]))
                .save(root.join(image))
                .unwrap();
        }
        for (file, text) in files {
            fs::write(root.join(file), text).unwrap();
        }
        root
    }
}

/// These tests are not about updates.
struct NoUpdates;

impl Updates for NoUpdates {
    fn current(&self) -> &Version {
        const { &Version::new(1, 2, 3) }
    }

    fn check(&self) -> Result<Check, Problem> {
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

pub struct Screen<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
}

impl<'a> Screen<'a> {
    pub fn start(place: &Place, cx: &'a mut TestAppContext) -> Self {
        // The thread that writes files wakes the window, at the latest when it ends.
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let files = place.files();
        let updates = Arc::new(NoUpdates);
        let window = cx.open_window(size(px(1200.0), px(800.0)), |window, cx| {
            let view = ml_app::main_view(files, updates, window, cx);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        Self {
            cx,
            window: window.into(),
        }
    }

    fn frame<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap()
    }

    pub fn press(&mut self, key: &str) {
        self.frame(|window, cx| window.press(key, cx));
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.frame(|window, cx| window.click(id, cx));
        self.cx.run_until_parked();
    }

    /// Clicks an item of the open list. The button that opens it can have the same
    /// text and is above it.
    pub fn pick(&mut self, title: &str) {
        self.frame(|window, cx| {
            let at = window.find_all_by_label(title).last().unwrap().bounds();
            window.pointer_move(at.center(), None, cx);
            window.pointer_down(at.center(), MouseButton::Left, cx);
            window.pointer_up(at.center(), MouseButton::Left, cx);
        });
        self.cx.run_until_parked();
    }

    pub fn open(&mut self, folder: &Path) {
        self.click("toolbar-open");
        let folder = folder.to_path_buf();
        self.cx
            .simulate_path_prompt_response(|_| Some(vec![folder]));
        self.cx.run_until_parked();
    }

    /// Opens a folder that has no mode yet.
    pub fn open_in(&mut self, folder: &Path, mode: &'static str) {
        self.open(folder);
        self.click(mode);
        self.click("mode-confirm");
    }

    /// Drags the mouse from corner to corner.
    pub fn draw_over_the_picture(&mut self) {
        self.frame(|window, cx| {
            let picture = window.find("canvas-picture").bounds();
            window.drag(picture.origin, picture.bottom_right(), cx);
        });
        self.cx.run_until_parked();
    }

    pub fn shows(&mut self, id: impl Into<ElementId>) -> bool {
        self.frame(|window, _| window.try_find(id).is_some())
    }

    pub fn is_disabled(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).disabled()) == Some(true)
    }

    pub fn is_chosen(&mut self, id: &'static str) -> bool {
        self.frame(|window, _| window.find(id).checked()) == Some(true)
    }

    #[track_caller]
    pub fn assert_label(&mut self, id: impl Into<ElementId>, expected: &str) {
        let id = id.into();
        let name = format!("{id:?}");
        let label = self.frame(|window, _| Some(window.try_find(id)?.label()?.to_string()));
        assert_eq!(label.as_deref(), Some(expected), "{name}");
    }

    /// The label and the description of every element that has one.
    pub fn texts(&mut self) -> Vec<String> {
        self.frame(|window, _| {
            window
                .elements()
                .iter()
                .flat_map(|element| [element.label(), element.description()])
                .flatten()
                .map(str::to_string)
                .collect()
        })
    }

    /// Closes a notice like the user does it.
    pub fn close_notice(&mut self, id: &'static str) {
        self.let_animations_end();
        self.frame(|window, cx| {
            let center = window.find(id).bounds().center();
            window.pointer_down(center, MouseButton::Middle, cx);
            window.pointer_up(center, MouseButton::Middle, cx);
        });
        self.let_animations_end();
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
